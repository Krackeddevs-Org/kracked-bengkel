//! What a Kracked Bengkel holds: a board with cards, notes, task lists and widgets, pages, and databases.
//! Plain Rust without a screen, so all of it can be tested in seconds.
//!
//! * [`Desk`] is everything someone has: what lies on the board, their [`Page`]s and their [`Table`]s.
//! * [`words`] reads the Markdown in a page, and the links from one page to another.
//! * [`Run`], [`Habit`] and the rest of the widgets are what does one job on the board.
//! * [`Pack`] is a set of things to start from.
//! * [`Board`] is a desk being worked on: every change can be undone.
//! * [`Keeper`] saves it on the device, and brings two windows with the same board together.

#![forbid(unsafe_code)]

mod board;
mod dates;
mod drawn;
mod file;
mod files;
mod graph;
mod keep;
mod merge;
mod old;
mod packs;
mod page;
mod table;
mod widget;
pub mod words;

use std::fmt;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub use board::{Board, Topic};
pub use drawn::{Bend, Big, End, Form, Ink, Tips, around, away, steady, way};
pub use dates::{Day, MONTHS, WEEKDAYS, days_in, month_away};
pub use file::{FORMAT, Unreadable, read, write};
pub use files::{Brought, FileId, LARGEST, ROOM, Why, spoken_size};
pub use graph::{Graph, Node, Spot};
pub use keep::{Keeper, Opened, SHELF, Shelf, Trouble};
pub use merge::{Clash, merge};
pub use old::{is_old, read_old};
pub use packs::{PACKS, Pack};
pub use page::{Page, plain};
pub use table::{Field, Filter, Kind, Layout, NAME, Op, Preset, Record, Sort, Table, View, YES};
pub use widget::{Amount, Done, Habit, LONGEST, Run, Web, is_own};

/// A name for one thing that no other device will ever pick too, so that boards can be merged.
/// The default is for what is on no board yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id(u64);

impl Id {
    /// As it is written in a file or an address.
    pub fn read(words: &str) -> Option<Id> {
        u64::from_str_radix(words, 16).ok().map(Id)
    }
}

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

/// Everything someone has. Things that did not change are shared between copies, so keeping many
/// copies (for undo) costs little.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Desk {
    /// What lies on the board, from the bottom of the pile to the top.
    pub items: Vec<Rc<Item>>,
    pub pages: Vec<Rc<Page>>,
    pub tables: Vec<Rc<Table>>,
}

impl Desk {
    /// Where something new of this size goes: around `near` when nothing is there, else the closest
    /// free place beside, above or below something, lined up with it.
    pub fn free_place(&self, [w, h]: [f32; 2], near: [f32; 2]) -> [f32; 2] {
        const GAP: f32 = 28.0;
        let middle = [near[0] - w / 2.0, near[1] - h / 2.0];
        let solid = || self.items.iter().filter(|i| i.what.takes_room());
        let beside = solid().flat_map(|i| {
            let [ix, iy, iw, ih] = i.rect();
            [[ix + iw + GAP, iy], [ix - GAP - w, iy], [ix, iy + ih + GAP], [ix, iy - GAP - h]]
        });
        // A little less than the gap, so that rounding doesn't make a place too narrow.
        let apart = GAP - 1.0;
        let free = |[x, y]: &[f32; 2]| {
            solid().all(|i| {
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

    /// Where several new things go: in rows, close together, on a free spot near `near`.
    pub fn free_places(&self, sizes: &[[f32; 2]], near: [f32; 2]) -> Vec<[f32; 2]> {
        const GAP: f32 = 28.0;
        // About as wide as a screen is for its height.
        let room: f32 = sizes.iter().map(|[w, h]| (w + GAP) * (h + GAP)).sum();
        let wide = sizes.iter().map(|s| s[0]).fold((room * 1.6).sqrt(), f32::max);
        let (mut places, [mut x, mut y, mut tall], mut all) = (Vec::with_capacity(sizes.len()), [0.0f32; 3], [0.0f32; 2]);
        for [w, h] in sizes {
            if x > 0.0 && x + w > wide {
                (x, y, tall) = (0.0, y + tall + GAP, 0.0);
            }
            places.push([x, y]);
            all = [all[0].max(x + w), all[1].max(y + h)];
            (x, tall) = (x + w + GAP, tall.max(*h));
        }
        let [left, top] = self.free_place(all, near);
        places.iter().map(|[x, y]| [(left + x).round(), (top + y).round()]).collect()
    }

    /// The smallest rectangle around everything.
    pub fn bounds(&self) -> Option<[f32; 4]> {
        let first = self.rect(self.items.first()?);
        let [x0, y0, x1, y1] = self.items.iter().map(|i| self.rect(i)).fold(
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
    /// Stays where it is, with what is written in it, until it is let go.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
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
    /// The first records of a database, as one of its views has them.
    Records {
        title: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        table: Option<Id>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        view: Option<Id>,
    },
    /// Time to work on one thing.
    Timer {
        title: String,
        /// 1 to [`LONGEST`].
        minutes: u32,
        #[serde(default, skip_serializing_if = "Run::is_still")]
        run: Run,
    },
    /// The days until one, or since.
    Countdown {
        title: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        day: Option<Day>,
    },
    /// A number on its way to another.
    Goal {
        title: String,
        now: Amount,
        target: Amount,
        /// What one press adds.
        step: Amount,
        /// What is counted: `RM`, `books`.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        unit: String,
    },
    /// What someone wants to do every day, and the days they did.
    Habits {
        title: String,
        habits: Vec<Habit>,
    },
    Links {
        title: String,
        links: Vec<Web>,
    },
    /// Words straight on the board.
    Words {
        text: String,
        #[serde(default)]
        big: Big,
        #[serde(default)]
        ink: Ink,
    },
    Shape {
        form: Form,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        text: String,
        #[serde(default)]
        ink: Ink,
    },
    Arrow {
        from: End,
        to: End,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        text: String,
        #[serde(default)]
        bend: Bend,
        #[serde(default)]
        tips: Tips,
        #[serde(default)]
        ink: Ink,
    },
    /// A part of the board with a name. What lies in it moves with it.
    Frame {
        title: String,
    },
    /// Drawn by hand.
    Stroke {
        /// In tenths of a point: where it begins, and then every step.
        line: Vec<i32>,
        /// The size it was drawn in.
        natural: [i32; 2],
        /// In points.
        wide: u8,
        /// Wide and see-through, instead of a pen.
        #[serde(default)]
        marker: bool,
        #[serde(default)]
        ink: Ink,
    },
    /// A picture or any other file. What is in it lies beside the board (`files.rs`).
    File {
        file: FileId,
        name: String,
        /// Without the dot: `pdf`.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        ending: String,
        bytes: u32,
        /// How many pixels a picture has. Every other file has none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        natural: Option<[i32; 2]>,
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
        self.locked.hash(h);
        self.what.hash(h);
    }
}

impl Item {
    pub fn card(id: Id, at: [f32; 2]) -> Item {
        let what = What::Card { title: String::new(), text: String::new(), label: String::new() };
        Item { id, at, size: [240.0, 136.0], locked: false, what }
    }

    pub fn note(id: Id, at: [f32; 2]) -> Item {
        let what = What::Note { title: String::new(), text: String::new() };
        Item { id, at, size: [340.0, 336.0], locked: false, what }
    }

    pub fn list(id: Id, at: [f32; 2]) -> Item {
        let what = What::List { title: String::new(), tasks: Vec::new() };
        Item { id, at, size: [340.0, 336.0], locked: false, what }
    }

    pub fn rect(&self) -> [f32; 4] {
        [self.at[0], self.at[1], self.size[0], self.size[1]]
    }

    pub fn title(&self) -> &str {
        match &self.what {
            What::Card { title, .. } | What::Note { title, .. } | What::List { title, .. }
            | What::Records { title, .. } | What::Timer { title, .. } | What::Countdown { title, .. }
            | What::Goal { title, .. } | What::Habits { title, .. } | What::Links { title, .. } | What::Frame { title } => title,
            What::Words { text, .. } | What::Shape { text, .. } | What::Arrow { text, .. } => text,
            What::File { name, .. } => name,
            What::Stroke { .. } => "",
        }
    }

    pub fn set_title(&mut self, words: &str) {
        match &mut self.what {
            What::Card { title, .. } | What::Note { title, .. } | What::List { title, .. }
            | What::Records { title, .. } | What::Timer { title, .. } | What::Countdown { title, .. }
            | What::Goal { title, .. } | What::Habits { title, .. } | What::Links { title, .. } | What::Frame { title } => *title = words.into(),
            What::File { name, .. } => *name = words.into(),
            What::Words { .. } | What::Shape { .. } | What::Arrow { .. } | What::Stroke { .. } => {}
        }
    }

    /// The long text of a card or a note, and all that is written in something drawn.
    pub fn text(&self) -> Option<&str> {
        match &self.what {
            What::Card { text, .. } | What::Note { text, .. }
            | What::Words { text, .. } | What::Shape { text, .. } | What::Arrow { text, .. } => Some(text),
            _ => None,
        }
    }

    pub fn set_text(&mut self, words: &str) {
        if let What::Card { text, .. } | What::Note { text, .. } | What::Words { text, .. } | What::Shape { text, .. }
        | What::Arrow { text, .. } = &mut self.what {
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

    /// Nothing was ever written in it. A timer and a goal work as they come.
    pub fn is_empty(&self) -> bool {
        self.title().trim().is_empty() && match &self.what {
            What::Card { text, .. } | What::Note { text, .. } => text.trim().is_empty(),
            What::List { .. } | What::Habits { .. } | What::Links { .. } => self.lines().is_empty(),
            What::Records { table, .. } => table.is_none(),
            What::Countdown { day, .. } => day.is_none(),
            What::Words { .. } => true,
            What::Timer { .. } | What::Goal { .. } | What::Shape { .. } | What::Arrow { .. } | What::Frame { .. } | What::Stroke { .. }
            | What::File { .. } => false,
        }
    }

    /// Whole points, no smaller than can be read and no further away than can be reached.
    pub fn tidy(&mut self) {
        const FAR: f32 = 1_000_000.0;
        let [least, most] = match self.what {
            What::Card { .. } => [[200.0, 120.0], [1200.0; 2]],
            What::File { natural: Some(_), .. } => [[16.0; 2], [6000.0; 2]],
            What::File { .. } => [[200.0, 84.0], [640.0, 84.0]],
            _ => self.what.limits().unwrap_or([self.what.least().unwrap_or([260.0, 200.0]), [1200.0; 2]]),
        };
        if let What::Timer { minutes, .. } = &mut self.what {
            *minutes = (*minutes).clamp(1, LONGEST);
        }
        match &mut self.what {
            // An arrow from a thing to itself would lead nowhere.
            What::Arrow { from, to, .. } if from.on.is_some() && from.on == to.on => to.on = None,
            What::Stroke { line, natural, wide, .. } => {
                line.truncate(line.len() / 2 * 2);
                *natural = natural.map(|v| v.max(1));
                *wide = (*wide).clamp(1, 80);
            }
            What::File { natural: Some(natural), .. } => *natural = natural.map(|v| v.clamp(1, 100_000)),
            _ => {}
        }
        for i in 0..2 {
            let or = |v: f32, d: f32| if v.is_finite() { v } else { d };
            self.at[i] = or(self.at[i], 0.0).clamp(-FAR, FAR).round();
            self.size[i] = or(self.size[i], least[i]).clamp(least[i], most[i]).round();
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
    fn several_new_things_lie_together_and_cover_nothing() {
        let mut ids = Ids::new(1);
        let items = vec![Rc::new(Item::card(ids.next(), [0.0, 0.0])), Rc::new(Item::note(ids.next(), [300.0, 0.0]))];
        let desk = Desk { items, ..Desk::default() };
        let sizes = [[480.0, 270.0], [280.0, 84.0], [200.0, 400.0], [480.0, 480.0], [300.0, 300.0]];
        let places = desk.free_places(&sizes, [200.0, 100.0]);
        let all: Vec<[f32; 4]> = places.iter().zip(sizes).map(|([x, y], [w, h])| [*x, *y, w, h]).chain(desk.items.iter().map(|i| i.rect())).collect();
        for (n, [ax, ay, aw, ah]) in all.iter().enumerate() {
            for [bx, by, bw, bh] in &all[n + 1..] {
                assert!(ax + aw + 26.0 < *bx || bx + bw + 26.0 < *ax || ay + ah + 26.0 < *by || by + bh + 26.0 < *ay, "{all:?}");
            }
        }
        let [left, right] = [places.iter().zip(sizes).map(|(p, _)| p[0]).fold(f32::MAX, f32::min), places.iter().zip(sizes).map(|(p, s)| p[0] + s[0]).fold(f32::MIN, f32::max)];
        assert!((600.0..1300.0).contains(&(right - left)), "{places:?}");
        assert_eq!(desk.free_places(&[], [0.0; 2]), Vec::<[f32; 2]>::new());
    }

    #[test]
    fn bounds_hold_everything() {
        let mut ids = Ids::new(1);
        assert_eq!(Desk::default().bounds(), None);
        let items = vec![
            Rc::new(Item::card(ids.next(), [-100.0, 50.0])),
            Rc::new(Item::note(ids.next(), [300.0, -20.0])),
        ];
        assert_eq!(Desk { items, ..Desk::default() }.bounds(), Some([-100.0, -20.0, 740.0, 336.0]));
    }
}
