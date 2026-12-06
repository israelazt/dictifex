//! What the interface asks to have drawn, in physical pixels from the top left of the window (V2).
//! It offers only what the design uses: straight rectangles, texts, icons and a disc. No rounded
//! corners and no transparency: every colour is opaque.

/// A rectangle in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    pub const fn right(self) -> i32 {
        self.x + self.w
    }

    pub const fn bottom(self) -> i32 {
        self.y + self.h
    }

    pub const fn contains(self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    /// Shrunk by `d` on every side.
    pub const fn inset(self, d: i32) -> Self {
        Self::new(self.x + d, self.y + d, self.w - 2 * d, self.h - 2 * d)
    }

    /// The same rectangle moved by `dy`.
    pub const fn down(self, dy: i32) -> Self {
        Self::new(self.x, self.y + dy, self.w, self.h)
    }
}

/// An opaque colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// `self` mixed with `other`: `amount` of `self` (0.0 to 1.0) and the rest of `other`. It is how
    /// a "75 % opacity" is painted without any transparency (V17).
    pub fn mix(self, other: Self, amount: f32) -> Self {
        let a = amount.clamp(0.0, 1.0);
        let m = |x: u8, y: u8| (f32::from(x) * a + f32::from(y) * (1.0 - a)).round() as u8;
        Self(m(self.0, other.0), m(self.1, other.1), m(self.2, other.2))
    }
}

/// The weights of the letters the program carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Weight {
    Medium,
    SemiBold,
    Bold,
    ExtraBold,
}

/// The size and weight of a text, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Font {
    pub size_px: u32,
    pub weight: Weight,
}

/// Where a text sits horizontally in its area; vertically it is always centred.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Draw {
    Fill {
        area: Rect,
        color: Rgb,
    },
    /// Wraps at the width of `area` and is cut at its edge.
    Text {
        area: Rect,
        align: Align,
        text: String,
        font: Font,
        color: Rgb,
    },
    /// A character of the icon font, centred in `area`.
    Icon {
        area: Rect,
        glyph: char,
        size_px: u32,
        color: Rgb,
    },
    /// A circle that fits in `area` (the fill of the record icon).
    Disc {
        area: Rect,
        color: Rgb,
    },
}

/// In the order they are painted.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DrawList(pub Vec<Draw>);

impl DrawList {
    pub fn fill(&mut self, area: Rect, color: Rgb) {
        if area.w > 0 && area.h > 0 {
            self.0.push(Draw::Fill { area, color });
        }
    }

    pub fn text(&mut self, area: Rect, align: Align, text: &str, font: Font, color: Rgb) {
        if !text.is_empty() {
            self.0.push(Draw::Text {
                area,
                align,
                text: text.to_string(),
                font,
                color,
            });
        }
    }

    pub fn icon(&mut self, area: Rect, glyph: char, size_px: u32, color: Rgb) {
        self.0.push(Draw::Icon {
            area,
            glyph,
            size_px,
            color,
        });
    }

    pub fn disc(&mut self, area: Rect, color: Rgb) {
        self.0.push(Draw::Disc { area, color });
    }
}

/// How wide a text is, which only the system's fonts know.
pub trait Measure {
    fn width(&self, text: &str, font: Font) -> i32;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixing_gives_the_colour_in_between_and_the_ends() {
        let (a, b) = (Rgb(200, 100, 0), Rgb(0, 0, 100));
        assert_eq!(a.mix(b, 1.0), a);
        assert_eq!(a.mix(b, 0.0), b);
        assert_eq!(a.mix(b, 0.75), Rgb(150, 75, 25));
    }

    #[test]
    fn a_rectangle_knows_what_is_inside() {
        let r = Rect::new(10, 20, 30, 40);
        assert!(r.contains(10, 20) && r.contains(39, 59));
        assert!(!r.contains(40, 20) && !r.contains(10, 60));
        assert_eq!(r.inset(5), Rect::new(15, 25, 20, 30));
    }

    #[test]
    fn empty_rectangles_and_texts_are_not_drawn() {
        let mut list = DrawList::default();
        list.fill(Rect::new(0, 0, 0, 5), Rgb(0, 0, 0));
        list.text(
            Rect::new(0, 0, 5, 5),
            Align::Left,
            "",
            Font {
                size_px: 10,
                weight: Weight::Medium,
            },
            Rgb(0, 0, 0),
        );
        assert!(list.0.is_empty());
    }
}
