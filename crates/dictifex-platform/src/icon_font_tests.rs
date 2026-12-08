//! Every icon the interface draws, its own and the kit's, is in the cut Lucide font.

const FONT: &[u8] = include_bytes!("../assets/fonts/lucide.ttf");
const OWN: &str = include_str!("../../dictifex-ui/src/icons.rs");

fn u16_at(at: usize) -> u16 {
    u16::from_be_bytes([FONT[at], FONT[at + 1]])
}

fn u32_at(at: usize) -> u32 {
    u32::from(u16_at(at)) << 16 | u32::from(u16_at(at + 2))
}

/// Whether the `cmap` of the font gives a glyph to `code` (formats 4 and 12).
fn has_glyph(code: u32) -> bool {
    let tables = usize::from(u16_at(4));
    let cmap = (0..tables)
        .map(|i| 12 + 16 * i)
        .find(|&at| &FONT[at..at + 4] == b"cmap")
        .map(|at| u32_at(at + 8) as usize)
        .expect("a cmap table");
    (0..usize::from(u16_at(cmap + 2)))
        .map(|i| cmap + u32_at(cmap + 8 + 8 * i) as usize)
        .any(|sub| match u16_at(sub) {
            4 => {
                let double = usize::from(u16_at(sub + 6));
                (0..double / 2).any(|i| {
                    let end = u32::from(u16_at(sub + 14 + 2 * i));
                    let start = u32::from(u16_at(sub + 16 + double + 2 * i));
                    (start..=end).contains(&code) && code != 0xFFFF
                })
            }
            12 => (0..u32_at(sub + 12) as usize).any(|i| {
                let group = sub + 16 + 12 * i;
                (u32_at(group)..=u32_at(group + 4)).contains(&code)
            }),
            _ => false,
        })
}

/// The code points written as `'\u{eXXX}'` in the icons of the interface.
fn own_icons() -> Vec<u32> {
    OWN.split(r"'\u{")
        .skip(1)
        .filter_map(|rest| rest.split('}').next())
        .filter_map(|hex| u32::from_str_radix(hex, 16).ok())
        .collect()
}

#[test]
fn every_icon_drawn_is_in_the_cut_font() {
    let own = own_icons();
    let declared = OWN.matches("pub const ").count();
    assert!(
        declared > 0 && own.len() == declared,
        "the icons of the interface were not read"
    );
    let kit = fx_assets::KIT_ICONS.iter().map(|&(_, c)| u32::from(c));
    let missing: Vec<String> = own
        .into_iter()
        .chain(kit)
        .filter(|&code| !has_glyph(code))
        .map(|code| format!("{code:x}"))
        .collect();
    assert!(missing.is_empty(), "cut the font again: {missing:?}");
    assert!(!has_glyph(u32::from('A')), "the check says yes to anything");
}
