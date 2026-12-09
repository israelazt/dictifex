//! The shape of the window: tall and narrow, as when it takes half of the screen next to
//! another program, has its own arrangement.

/// Whether a window of this size is arranged as half a screen: nearly as tall as wide, or more.
pub fn is_half(size: (i32, i32)) -> bool {
    let (w, h) = size;
    w > 0 && i64::from(h) * 10 >= i64::from(w) * 9
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_a_screen_is_half_and_a_whole_one_is_not() {
        assert!(is_half((960, 1030)));
        assert!(is_half((1280, 1390)));
        assert!(!is_half((1440, 810)));
        assert!(!is_half((1920, 1030)));
        assert!(!is_half((0, 0)));
    }
}
