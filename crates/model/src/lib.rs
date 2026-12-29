//! What a Kracked Bengkel board holds: cards, notes and task lists. Plain Rust without a screen,
//! so all of it can be tested in seconds.
//!
//! * [`Desk`] is everything on one board.
//! * [`Board`] is a desk being worked on: every change can be undone.
//! * [`Keeper`] saves it on the device, and brings two windows with the same board together.

#![forbid(unsafe_code)]

mod board;
mod file;
mod keep;
mod merge;

use std::fmt;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub use board::{Board, Topic};
pub use file::{FORMAT, Unreadable, read, write};
pub use keep::{Keeper, Opened, SHELF, Shelf, Trouble};
pub use merge::{Clash, merge};

/// A name for one thing that no other device will ever pick too, so that boards can be merged.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id(u64);

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

impl Serialize for Id {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Id {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let words = String::deserialize(d)?;
        u64::from_str_radix(&words, 16).map(Id).map_err(serde::de::Error::custom)
    }
}

/// Hands out new [`Id`]s (SplitMix64). The seed has to be random: ask the browser for one.
#[derive(Clone, Debug)]
pub struct Ids(u64);

impl Ids {
    pub fn new(seed: u64) -> Self {
        Ids(seed)
    }

    pub fn next(&mut self) -> Id {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        Id(z ^ (z >> 31))
    }
}

/// Everything on one board, from the bottom of the pile to the top. Things that did not change
/// are shared between copies, so keeping many copies (for undo) costs little.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Desk {
    pub items: Vec<Rc<Item>>,
}

impl Desk {
    /// Where something new of this size goes: around `near` when nothing is there, else the closest
    /// free place beside, above or below something, lined up with it.
    pub fn free_place(&self, [w, h]: [f32; 2], near: [f32; 2]) -> [f32; 2] {
        const GAP: f32 = 28.0;
        let middle = [near[0] - w / 2.0, near[1] - h / 2.0];
        let beside = self.items.iter().flat_map(|i| {
            let [ix, iy, iw, ih] = i.rect();
            [[ix + iw + GAP, iy], [ix - GAP - w, iy], [ix, iy + ih + GAP], [ix, iy - GAP - h]]
        });
        // A little less than the gap, so that rounding doesn't make a place too narrow.
        let apart = GAP - 1.0;
        let free = |[x, y]: &[f32; 2]| {
            self.items.iter().all(|i| {
                let [ix, iy, iw, ih] = i.rect();
                *x >= ix + iw + apart || ix >= x + w + apart || *y >= iy + ih + apart || iy >= y + h + apart
            })
        };
        let far = |[x, y]: &[f32; 2]| (x - middle[0]).hypot(y - middle[1]);
        std::iter::once(middle).chain(beside).filter(free)
            .min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(middle)
    }

    pub fn get(&self, id: Id) -> Option<&Rc<Item>> {
        self.items.iter().find(|i| i.id == id)
    }

    /// The smallest rectangle around everything.
    pub fn bounds(&self) -> Option<[f32; 4]> {
        let first = self.items.first()?.rect();
        let [x0, y0, x1, y1] = self.items.iter().map(|i| i.rect()).fold(
            [first[0], first[1], first[0], first[1]],
            |[x0, y0, x1, y1], [x, y, w, h]| [x0.min(x), y0.min(y), x1.max(x + w), y1.max(y + h)],
        );
        Some([x0, y0, x1 - x0, y1 - y0])
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub id: Id,
    /// Its top left corner, in board points.
    pub at: [f32; 2],
    pub size: [f32; 2],
    #[serde(flatten)]
    pub what: What,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum What {
    Card {
        title: String,
        text: String,
        /// Empty for none.
        #[serde(default)]
        label: String,
    },
    Note {
        title: String,
        text: String,
    },
    List {
        title: String,
        tasks: Vec<Task>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Task {
    pub id: Id,
    pub text: String,
    #[serde(default)]
    pub done: bool,
}

/// Lets a screen tell whether a thing changed since it was last drawn.
impl Hash for Item {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.id.hash(h);
        self.at.map(f32::to_bits).hash(h);
        self.size.map(f32::to_bits).hash(h);
        self.what.hash(h);
    }
}

impl Item {
    pub fn card(id: Id, at: [f32; 2]) -> Item {
        let what = What::Card { title: String::new(), text: String::new(), label: String::new() };
        Item { id, at, size: [240.0, 136.0], what }
    }

    pub fn note(id: Id, at: [f32; 2]) -> Item {
        let what = What::Note { title: String::new(), text: String::new() };
        Item { id, at, size: [340.0, 336.0], what }
    }

    pub fn list(id: Id, at: [f32; 2]) -> Item {
        let what = What::List { title: String::new(), tasks: Vec::new() };
        Item { id, at, size: [340.0, 336.0], what }
    }

    pub fn rect(&self) -> [f32; 4] {
        [self.at[0], self.at[1], self.size[0], self.size[1]]
    }

    pub fn title(&self) -> &str {
        match &self.what {
            What::Card { title, .. } | What::Note { title, .. } | What::List { title, .. } => title,
        }
    }

    pub fn set_title(&mut self, words: &str) {
        match &mut self.what {
            What::Card { title, .. } | What::Note { title, .. } | What::List { title, .. } => {
                *title = words.into();
            }
        }
    }

    /// The long text of a card or a note.
    pub fn text(&self) -> Option<&str> {
        match &self.what {
            What::Card { text, .. } | What::Note { text, .. } => Some(text),
            What::List { .. } => None,
        }
    }

    pub fn set_text(&mut self, words: &str) {
        if let What::Card { text, .. } | What::Note { text, .. } = &mut self.what {
            *text = words.into();
        }
    }

    pub fn tasks(&self) -> &[Task] {
        match &self.what {
            What::List { tasks, .. } => tasks,
            _ => &[],
        }
    }

    pub fn tasks_mut(&mut self) -> Option<&mut Vec<Task>> {
        match &mut self.what {
            What::List { tasks, .. } => Some(tasks),
            _ => None,
        }
    }

    /// Nothing was ever written in it.
    pub fn is_empty(&self) -> bool {
        self.title().trim().is_empty()
            && self.text().is_none_or(|t| t.trim().is_empty())
            && self.tasks().is_empty()
    }

    /// Whole points, no smaller than can be read and no further away than can be reached.
    pub fn tidy(&mut self) {
        const FAR: f32 = 1_000_000.0;
        let least = match self.what {
            What::Card { .. } => [200.0, 120.0],
            _ => [260.0, 200.0],
        };
        for i in 0..2 {
            let or = |v: f32, d: f32| if v.is_finite() { v } else { d };
            self.at[i] = or(self.at[i], 0.0).clamp(-FAR, FAR).round();
            self.size[i] = or(self.size[i], least[i]).clamp(least[i], 1200.0).round();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_things_go_to_the_nearest_free_place() {
        let mut desk = Desk::default();
        let mut ids = Ids::new(3);
        // The first one goes exactly where someone is looking.
        assert_eq!(desk.free_place([200.0, 100.0], [500.0, 300.0]), [400.0, 250.0]);
        for n in 0..60 {
            let mut item = if n % 3 == 0 { Item::note(ids.next(), [0.0; 2]) } else { Item::card(ids.next(), [0.0; 2]) };
            item.at = desk.free_place(item.size, [500.0, 300.0]);
            desk.items.push(Rc::new(item));
        }
        for (n, a) in desk.items.iter().enumerate() {
            for b in &desk.items[n + 1..] {
                let ([ax, ay, aw, ah], [bx, by, bw, bh]) = (a.rect(), b.rect());
                assert!(ax + aw < bx || bx + bw < ax || ay + ah < by || by + bh < ay, "{:?} {:?}", a.rect(), b.rect());
            }
        }
        // They stay close together instead of forming one long line.
        let [_, _, w, h] = desk.bounds().unwrap();
        assert!(w < 4500.0 && h < 4500.0, "{w} {h}");
    }

    #[test]
    fn ids_do_not_repeat_and_can_be_saved() {
        let mut ids = Ids::new(7);
        let many: std::collections::HashSet<Id> = (0..10_000).map(|_| ids.next()).collect();
        assert_eq!(many.len(), 10_000);
        let id = ids.next();
        let words = serde_json::to_string(&id).unwrap();
        assert_eq!(words.len(), 18);
        assert_eq!(serde_json::from_str::<Id>(&words).unwrap(), id);
    }

    #[test]
    fn things_stay_reachable_and_readable() {
        let mut i = Item::note(Ids::new(1).next(), [f32::NAN, 9e30]);
        i.size = [1.0, f32::INFINITY];
        i.tidy();
        assert_eq!((i.at, i.size), ([0.0, 1_000_000.0], [260.0, 200.0]));
    }

    #[test]
    fn bounds_hold_everything() {
        let mut ids = Ids::new(1);
        assert_eq!(Desk::default().bounds(), None);
        let items = vec![
            Rc::new(Item::card(ids.next(), [-100.0, 50.0])),
            Rc::new(Item::note(ids.next(), [300.0, -20.0])),
        ];
        assert_eq!(Desk { items }.bounds(), Some([-100.0, -20.0, 740.0, 336.0]));
    }
}
