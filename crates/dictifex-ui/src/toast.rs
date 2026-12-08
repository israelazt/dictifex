//! The short notice (V15): centred, 6rem from the top, `texto` background and `panel` letters.

use dictifex_domain::draw::{Align, Rect};
use dictifex_domain::model::Model;

use crate::frame::Painter;
use crate::tokens;

pub(crate) fn draw(p: &mut Painter<'_>, model: &Model) {
    let Some(toast) = &model.toast else { return };
    let pal = p.pal();
    let (pad_x, pad_y) = (p.rem(2.0), p.rem(1.0));
    let w = p.width(&toast.text, tokens::TOAST) + 2 * pad_x;
    let h = p
        .rem(4.0)
        .max(p.px(f32::from(tokens::TOAST.size_px)) + 2 * pad_y);
    let x = (p.cx.size.0 - w) / 2;
    let area = Rect::new(x, p.rem(tokens::TOAST_TOP), w, h);
    p.fill(area, pal.text);
    p.text(area, Align::Center, &toast.text, tokens::TOAST, pal.panel);
    // It takes no clicks and no focus: the places under it stay as they were.
}
