//! KrackedDevs' colours, sizes and type, copied from its v3 design (`--bg`, `--panel`, `--green`…).

use std::cell::Cell;

use rune::{Color, Family, Spring, TextStyle};

/// How the whole app looks. People choose; every colour below has one value for each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Look {
    /// Paper on a green cutting mat, with dark tools around it.
    #[default]
    Bench,
    /// A workshop at night: a pegboard, and a lamp that follows the hand.
    Lamp,
    /// Deep colour behind smoked glass.
    Glass,
    /// A bright desk: white paper, and ink from a fountain pen.
    Paper,
    /// White lines on blue, with a yellow pencil.
    Blueprint,
    /// An old coffee shop: a floor of clay tiles, cream paper, and dark wood around it.
    Kopitiam,
    /// KrackedDevs' own black and green, with cracks in the ground.
    Kracked,
}

impl Look {
    pub const ALL: [Look; 7] =
        [Look::Bench, Look::Paper, Look::Kopitiam, Look::Blueprint, Look::Lamp, Look::Glass, Look::Kracked];

    /// What people see, and what is kept in the browser: never change these.
    pub fn name(self) -> &'static str {
        match self {
            Look::Bench => "Workbench",
            Look::Lamp => "Lamp",
            Look::Glass => "Glass",
            Look::Paper => "Paper",
            Look::Blueprint => "Blueprint",
            Look::Kopitiam => "Kopitiam",
            Look::Kracked => "Kracked",
        }
    }

    /// What lies on the board is bright paper, coloured by its label.
    pub fn is_paper(self) -> bool {
        matches!(self, Look::Bench | Look::Paper | Look::Kopitiam)
    }

    /// The first one, for a name nobody knows.
    pub fn named(name: &str) -> Look {
        Look::ALL.into_iter().find(|l| l.name() == name).unwrap_or_default()
    }
}

thread_local! {
    static LOOK: Cell<Look> = const { Cell::new(Look::Bench) };
    static TOOLS: Cell<bool> = const { Cell::new(false) };
}

pub fn look() -> Look {
    LOOK.get()
}

pub fn set_look(look: Look) {
    LOOK.set(look);
}

/// Builds the bars around the board. On the workbench they are dark tools and in the coffee shop dark wood; everywhere
/// else they are made of what lies on the board.
pub fn dark<T>(build: impl FnOnce() -> T) -> T {
    let before = TOOLS.replace(true);
    let built = build();
    TOOLS.set(before);
    built
}

/// Builds something as it is in another look, such as a sample of it.
pub fn wearing<T>(look: Look, build: impl FnOnce() -> T) -> T {
    let (before, tools) = (LOOK.replace(look), TOOLS.replace(false));
    let built = build();
    LOOK.set(before);
    TOOLS.set(tools);
    built
}

fn column() -> usize {
    match LOOK.get() {
        Look::Bench if TOOLS.get() => 1,
        Look::Bench => 0,
        Look::Lamp => 2,
        Look::Glass => 3,
        Look::Paper => 4,
        Look::Blueprint => 5,
        Look::Kopitiam if TOOLS.get() => 7,
        Look::Kopitiam => 6,
        Look::Kracked => 8,
    }
}

macro_rules! colors {
    ($($name:ident = $($value:literal)*;)*) => {
        $(pub fn $name() -> Color { Color::srgba([$($value),*][column()]) })*
    };
}

// Bench, its tools, Lamp, Glass, Paper, Blueprint, Kopitiam, its tools, Kracked.
colors! {
    bg           = 0xFFFFFFFF 0x080A08FF 0x0A0D0BFF 0x07131CFF 0xFFFFFFFF 0x082340FF 0xFFFFFFFF 0x1A0F0AFF 0x060806FF;
    panel        = 0xFDFBF3FF 0x121612FF 0x171D18FF 0x0B1A26C2 0xFFFFFFFF 0x0C2E53FF 0xFFFAEEFF 0x2A1A12FF 0x0D120EFF;
    panel_2      = 0xF7F3E6FF 0x181C18FF 0x1C231DFF 0x0D1E2BC2 0xF6F4EEFF 0x103760FF 0xFAF1DDFF 0x35221AFF 0x121813FF;
    raised       = 0xECE7D6FF 0x20261FFF 0x28322AFF 0x1A3140EB 0xEAE7DEFF 0x194775FF 0xF0E3C8FF 0x432D22FF 0x1B251EFF;
    line         = 0x1A221A1F 0xE9EEE61A 0xF4EEDC1C 0xDDF3FF1F 0x1B1F2A1A 0xDCEEFF2B 0x2A171021 0xFBF1DF1C 0x5CF08A1F;
    line_2       = 0x1A221A38 0xE9EEE633 0xF4EEDC30 0xDDF3FF38 0x1B1F2A30 0xDCEEFF52 0x2A17103D 0xFBF1DF36 0x5CF08A42;
    ink          = 0x141A15FF 0xEAF0E7FF 0xF3F1E8FF 0xF1F8FBFF 0x1B1F2AFF 0xF2F8FFFF 0x2A1710FF 0xFBF1DFFF 0xEAFBEEFF;
    ink_2        = 0x39423AFF 0xC3C9BFFF 0xCDCDC0FF 0xC9DAE2FF 0x414655FF 0xCBDEF2FF 0x503A2EFF 0xDCCBB4FF 0xBDD0C2FF;
    muted        = 0x525B52FF 0x9AA295FF 0xBABDADFF 0xB6CAD4FF 0x565C6EFF 0xB0C9E3FF 0x5F483BFF 0xBFAA94FF 0x94AA9BFF;
    // What matters most: the main button, a tick, what is picked.
    green        = 0x08632FFF 0x5CF08AFF 0x5CF08AFF 0x6BF5B0FF 0x2343A8FF 0xFFD76AFF 0x0A5A50FF 0xF7C75AFF 0x5CF08AFF;
    green_bright = 0x064F26FF 0x8DFFA9FF 0x8DFFA9FF 0xA6FFD3FF 0x17318AFF 0xFFE79EFF 0x07463EFF 0xFFDA86FF 0xA1FFBDFF;
    on_green     = 0xFFFFFFFF 0x07140BFF 0x07140BFF 0x04170FFF 0xFFFFFFFF 0x1C1400FF 0xFFFFFFFF 0x2A1700FF 0x041007FF;
    // Green in every look, for what is going on.
    leaf         = 0x08632FFF 0x5CF08AFF 0x5CF08AFF 0x6BF5B0FF 0x0B6536FF 0x8FF0B4FF 0x2C5A12FF 0xB7E07AFF 0x5CF08AFF;
    amber        = 0x6F4300FF 0xE8B765FF 0xFFC56BFF 0xFFCB7DFF 0x764700FF 0xFFC48DFF 0x733E00FF 0xFFC98AFF 0xF5C56BFF;
    red          = 0x941C14FF 0xFF8A8AFF 0xFF9E95FF 0xFFA6A6FF 0xA3221AFF 0xFFB5ADFF 0x93201AFF 0xFF9F92FF 0xFF9089FF;
    blue         = 0x0A4A8CFF 0x8FD6FFFF 0x8FD6FFFF 0x9ADFFFFF 0x0B5F82FF 0x9AE0FFFF 0x1B4F86FF 0xA5D4FFFF 0x8AD4FFFF;
    violet       = 0x5B34AEFF 0xC9B2FFFF 0xC9B2FFFF 0xD3C2FFFF 0x5B34AEFF 0xD2C4FFFF 0x5A3596FF 0xD9C4FFFF 0xCBB4FFFF;
    pink         = 0x97215EFF 0xFFA9D6FF 0xFFA9D6FF 0xFFB6DDFF 0x97215EFF 0xFFBCE0FF 0x8F2256FF 0xFFB6D6FF 0xFFA9D6FF;
    shade        = 0x04160E8C 0x000000B3 0x000000D9 0x00060CB3 0x2B2A3A47 0x00102699 0x2204008F 0x000000A6 0x000000D9;
}

/// The same colour on top of the page's ground, for what has to hide everything beneath it.
pub fn solid(c: Color) -> Color {
    let under = if look() == Look::Glass { Color::srgb(0x07131C) } else { bg() };
    under.mix(Color { a: 1.0, ..c }, c.a)
}

pub const RADIUS: f32 = 14.0;

/// The name inside the variable font file; the weight still comes from each style.
const HEAD: Family = Family::Named("Space Grotesk Light");

pub const PAGE_TITLE: TextStyle = TextStyle::new(32.0, 600.0).family(HEAD).lh(40.0);
pub const TABLE_TITLE: TextStyle = TextStyle::new(22.0, 600.0).family(HEAD);
pub const BRAND: TextStyle = TextStyle::new(15.0, 600.0).family(HEAD);
pub const TITLE: TextStyle = TextStyle::new(18.0, 600.0).family(HEAD);
/// The one number a widget is about.
pub const FIGURE: TextStyle = TextStyle::new(34.0, 600.0).family(HEAD).lh(40.0).features("'tnum' 1");
/// For a figure with one digit more than [`FIGURE`] has room for.
pub const LONG_FIGURE: TextStyle = TextStyle::new(27.0, 600.0).family(HEAD).lh(40.0).features("'tnum' 1");
pub const BIG_FIGURE: TextStyle = TextStyle::new(46.0, 600.0).family(HEAD).lh(52.0).features("'tnum' 1");
pub const CARD_TITLE: TextStyle = TextStyle::new(15.0, 600.0).family(HEAD);
/// Large enough to read while typing on a phone.
pub const FIELD: TextStyle = TextStyle::new(16.0, 400.0);
pub const WORDS: TextStyle = TextStyle::new(14.0, 400.0);
pub const BODY: TextStyle = TextStyle::new(13.0, 400.0);
pub const SMALL: TextStyle = TextStyle::new(12.0, 500.0);
pub const NUMBER: TextStyle = TextStyle::new(13.0, 500.0).features("'tnum' 1");

pub const SNAPPY: Spring = Spring::new(0.22, 0.12);
pub const SMOOTH: Spring = Spring::new(0.32, 0.0);
