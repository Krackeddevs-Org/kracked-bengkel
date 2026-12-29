//! KrackedDevs' colours, sizes and type, copied from its v3 design (`--bg`, `--panel`, `--green`…).

use rune::{Color, Family, Spring, TextStyle};

macro_rules! colors {
    ($($name:ident = $rgba:literal;)*) => {
        $(pub fn $name() -> Color { Color::srgba($rgba) })*
    };
}

colors! {
    bg = 0x080A08FF;
    dot = 0xE9EEE630;
    panel = 0x121612FF;
    panel_2 = 0x181C18FF;
    raised = 0x20261FFF;
    line = 0xE9EEE61A;
    line_2 = 0xE9EEE633;
    ink = 0xEAF0E7FF;
    ink_2 = 0xC3C9BFFF;
    muted = 0x9AA295FF;
    green = 0x5CF08AFF;
    green_bright = 0x8DFFA9FF;
    on_green = 0x07140BFF;
    amber = 0xE8B765FF;
    red = 0xFF8A8AFF;
    blue = 0x8FD6FFFF;
    shade = 0x000000B3;
}

pub const RADIUS: f32 = 14.0;

/// The name inside the variable font file; the weight still comes from each style.
const HEAD: Family = Family::Named("Space Grotesk Light");

pub const BRAND: TextStyle = TextStyle::new(15.0, 600.0).family(HEAD);
pub const TITLE: TextStyle = TextStyle::new(18.0, 600.0).family(HEAD);
pub const CARD_TITLE: TextStyle = TextStyle::new(15.0, 600.0).family(HEAD);
/// Large enough to read while typing on a phone.
pub const FIELD: TextStyle = TextStyle::new(16.0, 400.0);
pub const WORDS: TextStyle = TextStyle::new(14.0, 400.0);
pub const BODY: TextStyle = TextStyle::new(13.0, 400.0);
pub const SMALL: TextStyle = TextStyle::new(12.0, 500.0);
pub const NUMBER: TextStyle = TextStyle::new(13.0, 500.0).features("'tnum' 1");

pub const SNAPPY: Spring = Spring::new(0.22, 0.12);
pub const SMOOTH: Spring = Spring::new(0.32, 0.0);
