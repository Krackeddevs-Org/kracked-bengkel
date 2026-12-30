//! Choosing how the app looks. The choice stays in this browser, for everyone who uses it, and is no
//! part of anyone's board: a copy of the board doesn't have it, and Undo leaves it alone.

use bengkel_kit::{icons, theme::*};
use bengkel_model::Shelf;
use rune::{Align, Color, Cursor, El, Icon, Live, col, el, icon, row, text};

use crate::device::{self, Device};
use crate::state::State;

/// Where the choice is kept. `web/index.html` reads it too, so the loading screen already matches.
pub const LOOK: &str = "kracked-bengkel.look";

/// Puts on the look chosen here before, or the first one.
pub fn wear() {
    let kept = Device::of("").get(LOOK).ok().flatten();
    put_on(kept.map_or_else(Look::default, |name| Look::named(&name)));
}

fn put_on(look: Look) {
    set_look(look);
    device::around(look.name());
}

/// A browser that keeps nothing still shows the look, until the app closes.
fn choose(look: Look) {
    put_on(look);
    let _ = Device::of("").set(LOOK, look.name());
}

/// What is drawn on the board's ground.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pattern {
    /// What belongs to the look.
    #[default]
    Own,
    Grid,
    Dots,
    Lines,
    Plain,
}

impl Pattern {
    pub const ALL: [Pattern; 5] = [Pattern::Own, Pattern::Grid, Pattern::Dots, Pattern::Lines, Pattern::Plain];

    /// What people see, and what is kept in the browser: never change these.
    pub fn name(self) -> &'static str {
        match self {
            Pattern::Own => "Its own",
            Pattern::Grid => "Grid",
            Pattern::Dots => "Dots",
            Pattern::Lines => "Lines",
            Pattern::Plain => "Plain",
        }
    }

    fn icon(self) -> &'static Icon {
        match self {
            Pattern::Own => &icons::OWN,
            Pattern::Grid => &icons::GRID,
            Pattern::Dots => &icons::DOTS,
            Pattern::Lines => &icons::ROWS,
            Pattern::Plain => &icons::PLAIN,
        }
    }
}

pub const PATTERN_KEPT: &str = "kracked-bengkel.pattern";

thread_local! {
    /// The chosen pattern's place in [`Pattern::ALL`], as the grounds in `ground.rs` read it.
    pub static PATTERN: Live<f32> = Live::new(0.0);
}

pub fn pattern() -> Pattern {
    Pattern::ALL[PATTERN.with(Live::get) as usize]
}

/// Takes up the pattern chosen here before, or the look's own.
pub fn take_pattern() {
    let kept = Device::of("").get(PATTERN_KEPT).ok().flatten().unwrap_or_default();
    lay(Pattern::ALL.into_iter().find(|p| p.name() == kept).unwrap_or_default());
}

fn lay(pattern: Pattern) {
    PATTERN.with(|p| p.set(pattern as usize as f32));
}

fn choose_pattern(pattern: Pattern) {
    lay(pattern);
    let _ = Device::of("").set(PATTERN_KEPT, pattern.name());
}

/// One of several choices beside each other, with a picture above its name.
fn tile(key: &str, name: &'static str, on: bool, w: f32, picture: El) -> El {
    col().key(format!("{key}-{name}")).role("radio").label(name).checked(on).focusable(true).w(w)
        .gap(6.0).items_center().radius(12.0).cursor(Cursor::Pointer).motion(SNAPPY).press_scale(0.97).press_on_return()
        // The ring stands off, so that it shows around every look.
        .child(el().padding(3.0).radius(12.0).border(2.0, if on { green() } else { Color::TRANSPARENT }).child(picture))
        .child(text(name).font(SMALL).color(if on { ink() } else { ink_2() }).align(Align::Center).h(18.0))
}

/// Every look, as a small board in it.
pub fn tiles() -> El {
    let all = Look::ALL.map(|l| tile("look", l.name(), look() == l, 79.0, sample(l)).on_press(move |_: &mut State| choose(l)));
    row().key("looks").role("radiogroup").label("Look").w_full().flex_wrap().gaps(12.0, 0.0).children(all)
}

pub fn patterns() -> El {
    let all = Pattern::ALL.map(|p| {
        let on = pattern() == p;
        let picture = el().size(46.0, 40.0).radius(9.0).center().fill(panel_2()).border(1.0, line_2()).a11y_hidden().inert()
            .child(icon(p.icon(), 22.0).color(if on { green() } else { ink_2() }));
        tile("pattern", p.name(), on, 63.0, picture).on_press(move |_: &mut State| choose_pattern(p))
    });
    row().key("patterns").role("radiogroup").label("Pattern on the ground").w_full().flex_wrap().gaps(12.0, 0.0).children(all)
}

/// A board in that look, very small.
fn sample(l: Look) -> El {
    wearing(l, || {
        let ground = el().size(67.0, 48.0).radius(9.0).border(1.0, line_2()).a11y_hidden().inert();
        let two = |above, below| ground.clone().fill(below).gradient(above, below);
        let (ground, first, second) = match l {
            Look::Bench => (two(Color::srgb(0x1A6B4B), Color::srgb(0x125A3F)), Color::srgb(0xFFFDF7), Color::srgb(0xFFE27A)),
            Look::Lamp => (two(Color::srgb(0x5A4A2C), bg()), raised(), green()),
            Look::Glass => (two(Color::srgb(0x3A2F86), Color::srgb(0x0C5F47)), Color::WHITE.alpha(0.30), green()),
            Look::Paper => (two(Color::srgb(0xF4F0E7), Color::srgb(0xE6E0D3)), Color::WHITE, green()),
            Look::Blueprint => (two(Color::srgb(0x1A568F), Color::srgb(0x0C3A67)), panel(), green()),
            Look::Kopitiam => (two(Color::srgb(0x8A4732), Color::srgb(0x5E2D20)), Color::srgb(0xFFF6E0), Color::srgb(0xF7C75A)),
            Look::Kracked => (two(Color::srgb(0x12201A), Color::srgb(0x050705)), raised(), green()),
        };
        let edge = if l == Look::Blueprint { Color::srgb(0xDCEEFF).alpha(0.75) } else { Color::TRANSPARENT };
        let card = |x, y, w, h, color| el().absolute(x, y).size(w, h).radius(if l.is_paper() { 2.0 } else { 3.0 }).fill(color);
        ground.child(card(9.0, 10.0, 26.0, 26.0, first).border(1.0, edge)).child(card(41.0, 15.0, 17.0, 14.0, second))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choice_is_kept_and_nonsense_is_the_first_look() {
        rune::web::storage::enable_memory_store(true);
        Device::of("").remove(LOOK);
        wear();
        assert_eq!(look(), Look::Bench);
        for l in [Look::Glass, Look::Lamp, Look::Bench] {
            choose(l);
            set_look(Look::Bench);
            wear();
            assert_eq!(look(), l);
        }
        Device::of("").set(LOOK, "Plain").unwrap();
        set_look(Look::Glass);
        wear();
        assert_eq!(look(), Look::Bench);
        Device::of("").remove(LOOK);
    }

    #[test]
    fn the_pattern_is_kept_and_nonsense_is_the_looks_own() {
        rune::web::storage::enable_memory_store(true);
        Device::of("").remove(PATTERN_KEPT);
        take_pattern();
        assert_eq!(pattern(), Pattern::Own);
        for p in Pattern::ALL.into_iter().rev() {
            choose_pattern(p);
            lay(Pattern::Own);
            take_pattern();
            assert_eq!(pattern(), p);
        }
        Device::of("").set(PATTERN_KEPT, "Stripes").unwrap();
        lay(Pattern::Dots);
        take_pattern();
        assert_eq!(pattern(), Pattern::Own);
        Device::of("").remove(PATTERN_KEPT);
    }

    #[test]
    fn a_sample_leaves_the_look_alone() {
        set_look(Look::Lamp);
        let before = panel();
        for l in Look::ALL {
            sample(l);
        }
        assert_eq!((look(), panel()), (Look::Lamp, before));
        set_look(Look::Bench);
    }

    /// The loading screen is plain CSS and knows the looks by name.
    #[test]
    fn the_loading_screen_knows_every_look() {
        let page = include_str!("../web/index.html");
        assert!(page.contains(&format!("'{LOOK}'")));
        for l in Look::ALL.into_iter().filter(|l| *l != Look::default()) {
            assert!(page.contains(&format!("[data-look=\"{}\"]", l.name())), "{} has no colours there", l.name());
        }
    }
}
