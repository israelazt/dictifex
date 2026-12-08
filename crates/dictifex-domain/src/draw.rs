//! The draw contract is the one of Fexarium Kit (`fx-draw`).

pub use fx_draw::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixing_gives_the_colour_in_between_and_the_ends() {
        let (a, b) = (Rgba::hex(0xC86400), Rgba::hex(0x000064));
        assert_eq!(a.mix(b, 1.0), a);
        assert_eq!(a.mix(b, 0.0), b);
        assert_eq!(a.mix(b, 0.75), Rgba::hex(0x964B19));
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
        list.fill(Rect::new(0, 0, 0, 5), Rgba::hex(0));
        let run = TextRun::new(Font::ui(10, Weight::Medium), Rgba::hex(0));
        list.text(Rect::new(0, 0, 5, 5), "", run);
        assert_eq!(list.items().count(), 0);
    }
}
