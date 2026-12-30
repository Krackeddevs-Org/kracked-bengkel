//! Widgets: things on the board that each do one job. A list out of a database, a focus timer, a countdown,
//! a goal, habits, and links.

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::{Day, Id, Item, Kind, Table, What, YES, words};

/// The longest a focus timer runs.
pub const LONGEST: u32 = 720;
const MINUTE: u64 = 60_000;

/// A number with at most two decimals. Kept in hundredths, so that adding never leaves crumbs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Amount(i64);

impl Amount {
    pub const ZERO: Amount = Amount(0);
    pub const ONE: Amount = Amount(100);
    const MOST: i64 = 99_999_999_999_999;

    pub fn whole(n: u32) -> Amount {
        Amount(i64::from(n) * 100)
    }

    /// `1250.5` and `1,250.50`, but not `12,5`: that is twelve and a half to some and a mistake to others.
    pub fn read(words: &str) -> Option<Amount> {
        let words = words.trim();
        let (whole, part) = words.split_once('.').unwrap_or((words, ""));
        let mut groups = whole.split(',');
        let first = groups.next()?;
        let grouped: Vec<&str> = groups.collect();
        let fits = grouped.iter().all(|g| g.len() == 3) && (grouped.is_empty() || (1..=3).contains(&first.len()));
        let digits = |w: &str| w.bytes().all(|b| b.is_ascii_digit());
        let whole = whole.replace(',', "");
        if !fits || part.len() > 2 || whole.len() + part.len() == 0 || whole.len() > 12 || !digits(&whole) || !digits(part) {
            return None;
        }
        let whole: i64 = if whole.is_empty() { 0 } else { whole.parse().ok()? };
        let part: i64 = format!("{part:0<2}").parse().ok()?;
        Some(Amount(whole * 100 + part))
    }

    /// Never below nothing, and never more than can be shown.
    pub fn plus(self, other: Amount) -> Amount {
        Amount((self.0 + other.0).min(Self::MOST))
    }

    pub fn minus(self, other: Amount) -> Amount {
        Amount((self.0 - other.0).max(0))
    }

    /// As people read it: `1,250.5`.
    pub fn grouped(self) -> String {
        let plain = self.to_string();
        let (whole, part) = plain.split_once('.').map_or((plain.as_str(), None), |(w, p)| (w, Some(p)));
        let mut out = String::new();
        for (i, digit) in whole.chars().enumerate() {
            if i > 0 && (whole.len() - i).is_multiple_of(3) {
                out.push(',');
            }
            out.push(digit);
        }
        if let Some(part) = part {
            out.push('.');
            out.push_str(part);
        }
        out
    }

    /// How much of `target` this is, from 0 up. Nothing to reach has no answer.
    pub fn part_of(self, target: Amount) -> Option<f32> {
        (target.0 > 0).then(|| (self.0 as f64 / target.0 as f64) as f32)
    }
}

/// `1250.5`: what a field shows, and what is saved.
impl fmt::Display for Amount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (whole, part) = (self.0 / 100, self.0 % 100);
        match part {
            0 => write!(f, "{whole}"),
            p if p % 10 == 0 => write!(f, "{whole}.{}", p / 10),
            p => write!(f, "{whole}.{p:02}"),
        }
    }
}

impl Serialize for Amount {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Amount {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let words = String::deserialize(d)?;
        Amount::read(&words).ok_or_else(|| serde::de::Error::custom("not a number"))
    }
}

/// How far a focus timer is. Moments are milliseconds since 1970, so a timer runs on while the app is
/// closed, and shows the same on another device.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Run {
    #[default]
    Still,
    /// It ends at this moment, or has.
    Until(u64),
    /// Paused, with this much left.
    Left(u64),
}

impl Run {
    pub fn is_still(&self) -> bool {
        *self == Run::Still
    }

    /// What is left of `minutes`, in milliseconds.
    pub fn left(self, minutes: u32, now: u64) -> u64 {
        match self {
            Run::Still => u64::from(minutes) * MINUTE,
            Run::Until(end) => end.saturating_sub(now),
            Run::Left(left) => left,
        }
    }

    pub fn is_going(self, now: u64) -> bool {
        matches!(self, Run::Until(end) if end > now)
    }

    pub fn is_over(self, now: u64) -> bool {
        matches!(self, Run::Until(end) if end <= now)
    }

    /// Goes on from where it was paused, or from the start.
    pub fn go(self, minutes: u32, now: u64) -> Run {
        let left = if self.is_over(now) { Run::Still.left(minutes, now) } else { self.left(minutes, now) };
        Run::Until(now + left)
    }

    pub fn pause(self, now: u64) -> Run {
        if self.is_going(now) { Run::Left(self.left(0, now)) } else { self }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Habit {
    pub id: Id,
    pub name: String,
    /// The days it was done.
    #[serde(default)]
    pub days: BTreeSet<Day>,
}

impl Habit {
    /// Days in a row up to today. Today may still be to come.
    pub fn in_a_row(&self, today: Day) -> u32 {
        let start = if self.days.contains(&today) { today } else { today.after(-1) };
        (0..).take_while(|back| self.days.contains(&start.after(-back))).count() as u32
    }
}

/// A place to go to: a page of the web, or `#page/…` and `#database/…` for something of one's own.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Web {
    pub id: Id,
    pub name: String,
    /// As it was typed.
    pub address: String,
}

impl Web {
    /// A page or a database here.
    pub fn is_own(&self) -> bool {
        is_own(&self.address)
    }

    /// What can be opened, if this can.
    pub fn target(&self) -> Option<String> {
        if self.is_own() { Some(self.address.clone()) } else { words::web(&self.address) }
    }

    /// The name of the site: `krackeddevs.com`.
    pub fn site(&self) -> String {
        let whole = words::web(&self.address).unwrap_or_default();
        let host = whole.split_once("://").map_or("", |(_, rest)| rest).split(['/', '?', '#']).next().unwrap_or_default();
        host.strip_prefix("www.").unwrap_or(host).to_lowercase()
    }

    /// Its name, or else the site's.
    pub fn shown(&self) -> String {
        let name = self.name.trim();
        if name.is_empty() { self.site() } else { name.into() }
    }
}

pub fn is_own(address: &str) -> bool {
    ["#page/", "#database/"].iter().any(|start| address.strip_prefix(start).and_then(Id::read).is_some())
}

/// What a tick in front of a record means: which field holds it, and what it holds then and otherwise.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Done {
    pub field: Id,
    pub value: String,
    pub before: String,
}

impl Table {
    /// The first checkbox, or else a choice that has a word for being done.
    pub fn done(&self) -> Option<Done> {
        const WORDS: [&str; 10] = [
            "done", "finished", "complete", "completed", "closed", "paid", "posted", "published", "sent", "selesai",
        ];
        if let Some(f) = self.fields.iter().find(|f| f.kind == Kind::Tick) {
            return Some(Done { field: f.id, value: YES.into(), before: String::new() });
        }
        self.fields.iter().filter(|f| f.kind == Kind::Choice).find_map(|f| {
            let value = f.options.iter().find(|o| WORDS.contains(&o.trim().to_lowercase().as_str()))?;
            let before = f.options.first().filter(|o| *o != value).cloned().unwrap_or_default();
            Some(Done { field: f.id, value: value.clone(), before })
        })
    }

    /// The date a list shows beside a record: what the view is in order of, or else the first there is.
    pub fn date_of(&self, view: &crate::View) -> Option<Id> {
        let is_date = |id: Id| self.field(id).is_some_and(|f| f.kind == Kind::Date);
        view.sort.iter().map(|s| s.field).find(|id| is_date(*id))
            .or_else(|| self.fields.iter().find(|f| f.kind == Kind::Date).map(|f| f.id))
    }
}

/// How large a widget is to begin with, and how small it can get.
fn sizes(what: &What) -> Option<[[f32; 2]; 2]> {
    Some(match what {
        What::Records { .. } => [[340.0, 336.0], [260.0, 200.0]],
        What::Timer { .. } => [[260.0, 252.0], [232.0, 236.0]],
        What::Countdown { .. } => [[260.0, 176.0], [200.0, 160.0]],
        What::Goal { .. } => [[340.0, 204.0], [260.0, 196.0]],
        What::Habits { .. } => [[340.0, 288.0], [340.0, 200.0]],
        What::Links { .. } => [[340.0, 296.0], [240.0, 160.0]],
        What::Card { .. } | What::Note { .. } | What::List { .. } | What::Words { .. } | What::Shape { .. } | What::Arrow { .. }
        | What::Frame { .. } | What::Stroke { .. } | What::File { .. } => return None,
    })
}

impl What {
    pub fn is_widget(&self) -> bool {
        sizes(self).is_some()
    }

    pub(crate) fn least(&self) -> Option<[f32; 2]> {
        sizes(self).map(|[_, least]| least)
    }
}

impl Item {
    pub fn widget(id: Id, at: [f32; 2], what: What) -> Item {
        let size = sizes(&what).map_or([340.0, 336.0], |[size, _]| size);
        Item { id, at, size, locked: false, what }
    }

    pub fn records(id: Id, at: [f32; 2]) -> Item {
        Item::widget(id, at, What::Records { title: String::new(), table: None, view: None })
    }

    pub fn timer(id: Id, at: [f32; 2]) -> Item {
        Item::widget(id, at, What::Timer { title: String::new(), minutes: 25, run: Run::Still })
    }

    pub fn countdown(id: Id, at: [f32; 2]) -> Item {
        Item::widget(id, at, What::Countdown { title: String::new(), day: None })
    }

    pub fn goal(id: Id, at: [f32; 2]) -> Item {
        let (title, unit) = (String::new(), String::new());
        Item::widget(id, at, What::Goal { title, unit, now: Amount::ZERO, target: Amount::whole(10), step: Amount::ONE })
    }

    pub fn habits(id: Id, at: [f32; 2]) -> Item {
        Item::widget(id, at, What::Habits { title: String::new(), habits: Vec::new() })
    }

    pub fn links(id: Id, at: [f32; 2]) -> Item {
        Item::widget(id, at, What::Links { title: String::new(), links: Vec::new() })
    }

    /// What is listed in it by name: tasks, habits or links.
    pub fn lines(&self) -> Vec<(Id, &str)> {
        match &self.what {
            What::List { tasks, .. } => tasks.iter().map(|t| (t.id, t.text.as_str())).collect(),
            What::Habits { habits, .. } => habits.iter().map(|h| (h.id, h.name.as_str())).collect(),
            What::Links { links, .. } => links.iter().map(|l| (l.id, l.name.as_str())).collect(),
            _ => Vec::new(),
        }
    }

    pub fn set_line(&mut self, id: Id, words: &str) {
        let name = match &mut self.what {
            What::List { tasks, .. } => tasks.iter_mut().find(|t| t.id == id).map(|t| &mut t.text),
            What::Habits { habits, .. } => habits.iter_mut().find(|h| h.id == id).map(|h| &mut h.name),
            What::Links { links, .. } => links.iter_mut().find(|l| l.id == id).map(|l| &mut l.name),
            _ => None,
        };
        if let Some(name) = name {
            *name = words.into();
        }
    }

    pub fn set_address(&mut self, id: Id, words: &str) {
        if let What::Links { links, .. } = &mut self.what {
            links.iter_mut().filter(|l| l.id == id).for_each(|l| l.address = words.into());
        }
    }

    /// One more: what is typed for a link is its address.
    pub fn add_line(&mut self, id: Id, words: &str) {
        match &mut self.what {
            What::List { tasks, .. } => tasks.push(crate::Task { id, text: words.into(), done: false }),
            What::Habits { habits, .. } => habits.push(Habit { id, name: words.into(), days: BTreeSet::new() }),
            What::Links { links, .. } => links.push(Web { id, name: String::new(), address: words.into() }),
            _ => {}
        }
    }

    pub fn remove_line(&mut self, id: Id) {
        match &mut self.what {
            What::List { tasks, .. } => tasks.retain(|t| t.id != id),
            What::Habits { habits, .. } => habits.retain(|h| h.id != id),
            What::Links { links, .. } => links.retain(|l| l.id != id),
            _ => {}
        }
    }

    /// Whether some of what is listed was left without words.
    pub fn has_blank_lines(&self) -> bool {
        match &self.what {
            What::List { tasks, .. } => tasks.iter().any(|t| t.text.trim().is_empty()),
            What::Habits { habits, .. } => habits.iter().any(Habit::is_blank),
            What::Links { links, .. } => links.iter().any(|l| l.address.trim().is_empty()),
            _ => false,
        }
    }

    pub fn drop_blank_lines(&mut self) {
        match &mut self.what {
            What::List { tasks, .. } => tasks.retain(|t| !t.text.trim().is_empty()),
            What::Habits { habits, .. } => habits.retain(|h| !h.is_blank()),
            What::Links { links, .. } => links.retain(|l| !l.address.trim().is_empty()),
            _ => {}
        }
    }

    pub(crate) fn line_ids(&mut self) -> Vec<&mut Id> {
        match &mut self.what {
            What::List { tasks, .. } => tasks.iter_mut().map(|t| &mut t.id).collect(),
            What::Habits { habits, .. } => habits.iter_mut().map(|h| &mut h.id).collect(),
            What::Links { links, .. } => links.iter_mut().map(|l| &mut l.id).collect(),
            _ => Vec::new(),
        }
    }
}

impl Habit {
    /// Days that were ticked are worth keeping, also when the name is gone.
    fn is_blank(&self) -> bool {
        self.name.trim().is_empty() && self.days.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Field, Ids, NAME, Preset, View};

    fn amount(words: &str) -> Amount {
        Amount::read(words).unwrap()
    }

    #[test]
    fn amounts_are_exact_and_read_as_people_write_them() {
        for (words, back, grouped) in [
            ("0", "0", "0"), ("12", "12", "12"), (" 1250.50 ", "1250.5", "1,250.5"), ("1,250.05", "1250.05", "1,250.05"),
            (".5", "0.5", "0.5"), ("7.", "7", "7"), ("999999999999.99", "999999999999.99", "999,999,999,999.99"), ("007", "7", "7"),
        ] {
            assert_eq!((amount(words).to_string().as_str(), amount(words).grouped().as_str()), (back, grouped), "{words}");
        }
        for bad in ["", ".", "12,5", "1.234", "-1", "1e3", "RM 5", "1,2345", "1234,567", "1.2.3", "٣", "9999999999999"] {
            assert_eq!(Amount::read(bad), None, "{bad}");
        }
        let mut sum = Amount::ZERO;
        (0..10).for_each(|_| sum = sum.plus(amount("0.1")));
        assert_eq!(sum, Amount::ONE);
        assert_eq!(Amount::ONE.minus(amount("3")), Amount::ZERO);
        assert_eq!(Amount(Amount::MOST).plus(Amount::ONE), Amount(Amount::MOST));
        assert_eq!((amount("5").part_of(amount("20")), Amount::ONE.part_of(Amount::ZERO)), (Some(0.25), None));
    }

    #[test]
    fn a_timer_runs_by_the_clock_and_can_be_paused() {
        let now = 1_798_500_000_000;
        let run = Run::Still.go(25, now);
        assert_eq!((run.left(25, now), run.is_going(now), run.is_over(now)), (25 * MINUTE, true, false));
        let run = run.pause(now + 10 * MINUTE);
        assert_eq!(run, Run::Left(15 * MINUTE));
        // An hour later it goes on from there.
        let later = now + 70 * MINUTE;
        let run = run.go(25, later);
        assert_eq!((run.left(25, later + MINUTE), run.is_over(later + 15 * MINUTE)), (14 * MINUTE, true));
        // Over is over: a pause leaves it, and starting begins anew.
        let end = later + 20 * MINUTE;
        assert_eq!((run.pause(end), run.left(25, end)), (run, 0));
        assert_eq!(run.go(25, end), Run::Until(end + 25 * MINUTE));
        assert_eq!(Run::Still.pause(now), Run::Still);
    }

    #[test]
    fn days_in_a_row_wait_for_today() {
        let day = |w: &str| Day::read(w).unwrap();
        let mut habit = Habit { id: Ids::new(1).next(), name: "Read".into(), days: BTreeSet::new() };
        let today = day("2027-01-02");
        assert_eq!(habit.in_a_row(today), 0);
        habit.days = ["2026-12-28", "2026-12-30", "2026-12-31", "2027-01-01"].map(day).into();
        assert_eq!(habit.in_a_row(today), 3);
        habit.days.insert(today);
        assert_eq!(habit.in_a_row(today), 4);
        assert_eq!(habit.in_a_row(day("2027-01-04")), 0);
    }

    #[test]
    fn links_open_the_web_and_what_is_here_and_nothing_else() {
        let web = |name: &str, address: &str| Web { id: Ids::new(1).next(), name: name.into(), address: address.into() };
        let link = web("", "www.KrackedDevs.com/labs?x=1");
        assert_eq!((link.shown().as_str(), link.target().unwrap().as_str()), ("krackeddevs.com", "https://www.KrackedDevs.com/labs?x=1"));
        assert_eq!(web(" Docs ", "https://docs.example.com:8080/a").shown(), "Docs");
        assert_eq!(web("", "https://docs.example.com:8080/a").site(), "docs.example.com:8080");
        let own = web("Notes", "#page/000000000000000a");
        assert_eq!((own.is_own(), own.target().as_deref()), (true, Some("#page/000000000000000a")));
        for bad in ["javascript:alert(1)", "#page/", "#board", "data:text/html,x", "two words.com", "page"] {
            assert_eq!(web("", bad).target(), None, "{bad}");
        }
    }

    #[test]
    fn a_tick_means_the_checkbox_or_the_word_for_done() {
        let mut ids = Ids::new(4);
        let mut table = Table::new(ids.next(), "Work", Preset::Projects, &mut ids);
        let status = table.fields[1].id;
        assert_eq!(table.done(), Some(Done { field: status, value: "Done".into(), before: "To do".into() }));
        let (view, due) = (table.views[0].clone(), table.fields[2].id);
        assert_eq!(table.date_of(&view), Some(due));
        let paid = Field::new(ids.next(), "Paid", Kind::Tick, &[]);
        table.fields.push(paid.clone());
        assert_eq!(table.done(), Some(Done { field: paid.id, value: YES.into(), before: String::new() }));
        let mut stage = Table::new(ids.next(), "Leads", Preset::Blank, &mut ids);
        stage.fields.push(Field::new(ids.next(), "Stage", Kind::Choice, &["New", "Won"]));
        assert_eq!((stage.done(), stage.date_of(&stage.views[0])), (None, None));
        // Another date than the first, when the view goes by that one.
        let start = Field::new(ids.next(), "Start", Kind::Date, &[]);
        table.fields.push(start.clone());
        let by_start = View { sort: vec![crate::Sort { field: NAME, down: false }, crate::Sort { field: start.id, down: false }], ..view };
        assert_eq!(table.date_of(&by_start), Some(start.id));
    }

    #[test]
    fn a_widget_keeps_room_for_what_is_in_it() {
        let mut ids = Ids::new(1);
        for make in [Item::records, Item::timer, Item::countdown, Item::goal, Item::habits, Item::links] {
            let new = make(ids.next(), [0.0; 2]);
            let mut small = new.clone();
            small.tidy();
            assert_eq!(small, new, "it begins no smaller than it can be");
            small.size = [1.0, 1.0];
            small.tidy();
            assert_eq!(Some(small.size), small.what.least());
            assert!(small.what.is_widget());
        }
    }
}
