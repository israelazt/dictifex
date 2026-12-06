//! The painter of Dictifex (V2): Direct2D draws the lists of `dictifex-domain::draw` and DirectWrite
//! sets the letters. The window paints on a window target; `snapshot` paints off screen and gives
//! the pixels, which is how the interface is compared with the design.
//!
//! The plan copies Imperifex's Direct3D 11 painter; its glyph atlas and its shaders are made for a
//! terminal grid, so this first version draws with Direct2D behind the same draw list. The list does
//! not change if the painter is swapped later.

mod fonts;
mod text;

use std::rc::Rc;

use dictifex_domain::draw::{Align, Draw, DrawList, Font, Rect, Rgb, Weight};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory, ID2D1HwndRenderTarget, ID2D1RenderTarget,
    ID2D1SolidColorBrush, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_HWND_RENDER_TARGET_PROPERTIES,
    D2D1_PRESENT_OPTIONS_NONE, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_DEFAULT,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::DirectWrite::{IDWriteTextFormat, DWRITE_MEASURING_MODE_NATURAL};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapCacheOnDemand, WICBitmapLockRead, WICRect,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows_numerics::Vector2;

pub use text::Fonts;

/// `EndDraw` says the target must be made again (the device was lost or reset).
const RECREATE_TARGET: i32 = 0x8899_000C_u32 as i32;

fn failed(call: &'static str) -> impl Fn(windows::core::Error) -> String {
    move |error| format!("{call}: {error}")
}

fn color(rgb: Rgb) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: f32::from(rgb.0) / 255.0,
        g: f32::from(rgb.1) / 255.0,
        b: f32::from(rgb.2) / 255.0,
        a: 1.0,
    }
}

fn factory() -> Result<ID2D1Factory, String> {
    // SAFETY: only the kind of factory is given.
    unsafe { D2D1CreateFactory::<ID2D1Factory>(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }
        .map_err(failed("D2D1CreateFactory"))
}

/// What the drawing functions share.
struct Pen<'a> {
    target: &'a ID2D1RenderTarget,
    brush: &'a ID2D1SolidColorBrush,
    fonts: &'a Fonts,
}

impl Pen<'_> {
    fn fill(&self, area: Rect, c: Rgb) {
        // SAFETY: plain calls on a live target and brush.
        unsafe {
            self.brush.SetColor(&color(c));
            self.target
                .FillRectangle(&rect(area.x, area.y, area.w, area.h), self.brush);
        }
    }

    fn text(&self, area: Rect, wide: &[u16], format: &IDWriteTextFormat, c: Rgb) {
        // SAFETY: plain calls on a live target and brush; the text lives through them.
        unsafe {
            self.brush.SetColor(&color(c));
            self.target.DrawText(
                wide,
                format,
                &rect(area.x, area.y, area.w, area.h),
                self.brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }

    fn disc(&self, area: Rect, c: Rgb) {
        let ellipse = D2D1_ELLIPSE {
            point: Vector2 {
                X: area.x as f32 + area.w as f32 / 2.0,
                Y: area.y as f32 + area.h as f32 / 2.0,
            },
            radiusX: area.w as f32 / 2.0,
            radiusY: area.h as f32 / 2.0,
        };
        // SAFETY: plain calls on a live target and brush.
        unsafe {
            self.brush.SetColor(&color(c));
            self.target.FillEllipse(&ellipse, self.brush);
        }
    }

    fn draw(&self, item: &Draw) {
        match item {
            Draw::Fill { area, color } => self.fill(*area, *color),
            Draw::Text {
                area,
                align,
                text,
                font,
                color,
            } => {
                if let Some(format) = self.fonts.format(*font, *align, false) {
                    let wide: Vec<u16> = text.encode_utf16().collect();
                    self.text(*area, &wide, &format, *color);
                }
            }
            Draw::Icon {
                area,
                glyph,
                size_px,
                color,
            } => {
                let font = Font {
                    size_px: *size_px,
                    weight: Weight::Medium,
                };
                if let Some(format) = self.fonts.format(font, Align::Center, true) {
                    let mut buffer = [0_u16; 2];
                    let wide: &[u16] = glyph.encode_utf16(&mut buffer);
                    self.text(*area, wide, &format, *color);
                }
            }
            Draw::Disc { area, color } => self.disc(*area, *color),
        }
    }
}

/// Paints a list on a target that is already between `BeginDraw` and `EndDraw`.
fn paint(target: &ID2D1RenderTarget, brush: &ID2D1SolidColorBrush, fonts: &Fonts, list: &DrawList) {
    // SAFETY: a plain call on a live target.
    unsafe { target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE) };
    let pen = Pen {
        target,
        brush,
        fonts,
    };
    for item in &list.0 {
        pen.draw(item);
    }
}

fn rect(x: i32, y: i32, w: i32, h: i32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: x as f32,
        top: y as f32,
        right: (x + w) as f32,
        bottom: (y + h) as f32,
    }
}

/// What the window paints on.
pub struct WindowRenderer {
    target: ID2D1HwndRenderTarget,
    brush: ID2D1SolidColorBrush,
    fonts: Rc<Fonts>,
}

impl WindowRenderer {
    /// For the window with this handle, of this size in physical pixels.
    pub fn new(hwnd: isize, width: u32, height: u32, fonts: Rc<Fonts>) -> Result<Self, String> {
        let factory = factory()?;
        let properties = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
            ..Default::default()
        };
        let window = D2D1_HWND_RENDER_TARGET_PROPERTIES {
            hwnd: HWND(hwnd as *mut _),
            pixelSize: D2D_SIZE_U {
                width: width.max(1),
                height: height.max(1),
            },
            presentOptions: D2D1_PRESENT_OPTIONS_NONE,
        };
        // SAFETY: a live factory and a window handle that outlives the target.
        let target = unsafe { factory.CreateHwndRenderTarget(&properties, &window) }
            .map_err(failed("CreateHwndRenderTarget"))?;
        // SAFETY: the coordinates are physical pixels, so one device pixel is one unit.
        unsafe { target.SetDpi(96.0, 96.0) };
        // SAFETY: a live target.
        let brush = unsafe { target.CreateSolidColorBrush(&color(Rgb(0, 0, 0)), None) }
            .map_err(failed("CreateSolidColorBrush"))?;
        Ok(Self {
            target,
            brush,
            fonts,
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), String> {
        let size = D2D_SIZE_U {
            width: width.max(1),
            height: height.max(1),
        };
        // SAFETY: a live target and a size.
        unsafe { self.target.Resize(&size) }.map_err(failed("Resize"))
    }

    /// Paints and shows one frame. `Err` with `recreate` text means the target must be made again.
    pub fn draw(&mut self, list: &DrawList) -> Result<(), String> {
        let rt: &ID2D1RenderTarget = &self.target;
        // SAFETY: between BeginDraw and EndDraw, on a live target.
        unsafe { rt.BeginDraw() };
        paint(rt, &self.brush, &self.fonts, list);
        // SAFETY: closes the BeginDraw above.
        match unsafe { rt.EndDraw(None, None) } {
            Ok(()) => Ok(()),
            Err(error) if error.code().0 == RECREATE_TARGET => Err("recreate".to_string()),
            Err(error) => Err(format!("EndDraw: {error}")),
        }
    }
}

/// The pixels of `list` painted off screen: `width` × `height`, RGBA, row by row from the top.
pub fn snapshot(
    list: &DrawList,
    width: u32,
    height: u32,
    fonts: &Fonts,
) -> Result<Vec<u8>, String> {
    let _com = crate::audio::ComThread::enter();
    let factory = factory()?;
    // SAFETY: the class of the system's imaging factory; COM is initialized above.
    let wic: IWICImagingFactory =
        unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
            .map_err(failed("WIC factory"))?;
    // SAFETY: a live factory and a plain format.
    let bitmap = unsafe {
        wic.CreateBitmap(
            width,
            height,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapCacheOnDemand,
        )
    }
    .map_err(failed("CreateBitmap"))?;
    let properties = D2D1_RENDER_TARGET_PROPERTIES {
        r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
        ..Default::default()
    };
    // SAFETY: a live factory and bitmap.
    let target = unsafe { factory.CreateWicBitmapRenderTarget(&bitmap, &properties) }
        .map_err(failed("CreateWicBitmapRenderTarget"))?;
    // SAFETY: a live target.
    let brush = unsafe { target.CreateSolidColorBrush(&color(Rgb(0, 0, 0)), None) }
        .map_err(failed("CreateSolidColorBrush"))?;
    // SAFETY: BeginDraw and EndDraw around the painting, on a live target.
    unsafe { target.BeginDraw() };
    paint(&target, &brush, fonts, list);
    // SAFETY: closes the BeginDraw above.
    unsafe { target.EndDraw(None, None) }.map_err(failed("EndDraw"))?;
    read_pixels(&bitmap, width, height)
}

fn read_pixels(
    bitmap: &windows::Win32::Graphics::Imaging::IWICBitmap,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    let area = WICRect {
        X: 0,
        Y: 0,
        Width: i32::try_from(width).map_err(|_| "too wide")?,
        Height: i32::try_from(height).map_err(|_| "too tall")?,
    };
    // SAFETY: the whole bitmap, read only; the lock is released when dropped.
    let lock = unsafe { bitmap.Lock(&area, WICBitmapLockRead.0 as u32) }.map_err(failed("Lock"))?;
    let (mut size, mut data) = (0_u32, std::ptr::null_mut());
    // SAFETY: the pointer and its length are valid while the lock is held.
    unsafe { lock.GetDataPointer(&mut size, &mut data) }.map_err(failed("GetDataPointer"))?;
    // SAFETY: the stride of the locked area.
    let stride = unsafe { lock.GetStride() }.map_err(failed("GetStride"))? as usize;
    // SAFETY: `size` bytes are readable at `data` until the lock is dropped.
    let bytes = unsafe { std::slice::from_raw_parts(data, size as usize) };
    let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
    for row in 0..height as usize {
        let line = &bytes[row * stride..row * stride + width as usize * 4];
        for pixel in line.as_chunks::<4>().0 {
            rgba.extend_from_slice(&[pixel[2], pixel[1], pixel[0], 255]);
        }
    }
    Ok(rgba)
}
