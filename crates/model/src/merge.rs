//! Brings two changed copies of one board together: two windows, or two devices. Both started from
//! the same `base`. Whatever only one of them changed is taken from that one, down
//! to a single title or task. Undo works the same way: it takes one change back and leaves
//! everything that happened since alone.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::rc::Rc;

use crate::{Desk, Field, Habit, Id, Ids, Item, Page, Record, Table, Task, View, Web, What};

/// What to do when both copies rewrote the same words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clash {
    /// Keep mine, and put theirs next to it: nothing anyone wrote is lost.
    KeepBoth,
    KeepMine,
}

/// How far a second copy lands from the first.
const ASIDE: f32 = 28.0;

pub fn merge(base: &Desk, mine: &Desk, theirs: &Desk, clash: Clash, ids: &mut Ids) -> Desk {
    if mine == base {
        return theirs.clone();
    }
    if theirs == base {
        return mine.clone();
    }
    let mut copies = Vec::new();
    let mut items = merge_all(&base.items, &mine.items, &theirs.items, |b, m, t| {
        let (item, clashed) = merge_item(b.map(Rc::as_ref), m, t, clash, ids);
        if clashed && clash == Clash::KeepBoth {
            let mut copy = Item::clone(t);
            copy.id = ids.next();
            copy.at = [item.at[0] + ASIDE, item.at[1] + ASIDE];
            copies.push(Rc::new(copy));
        }
        Rc::new(item)
    });
    items.append(&mut copies);
    let mut other = Vec::new();
    let mut pages = merge_all(&base.pages, &mine.pages, &theirs.pages, |b, m, t| {
        let (page, clashed) = merge_page(b.map(Rc::as_ref), m, t);
        if clashed && clash == Clash::KeepBoth {
            // Under a title of its own, or links would no longer know which of the two is meant.
            let title = format!("{} (other version)", t.title.trim());
            other.push(Rc::new(Page { id: ids.next(), title, within: page.within, text: t.text.clone() }));
        }
        Rc::new(page)
    });
    pages.append(&mut other);
    let tables = merge_all(&base.tables, &mine.tables, &theirs.tables, |b, m, t| {
        Rc::new(merge_table(b.map(Rc::as_ref), m, t, clash, ids))
    });
    let mut desk = Desk { items, pages, tables };
    desk.tidy_pages();
    desk
}

trait Named: Clone + PartialEq {
    fn id(&self) -> Id;
}

macro_rules! named {
    ($($what:ty),*) => {
        $(impl Named for $what {
            fn id(&self) -> Id {
                self.id
            }
        })*
    };
}

named!(Rc<Item>, Task, Habit, Web, Rc<Page>, Rc<Table>, Rc<Record>, Field, View);

fn by_id<T: Named>(all: &[T]) -> HashMap<Id, &T> {
    all.iter().map(|t| (t.id(), t)).collect()
}

/// In my order, with what is new in theirs at the end.
fn merge_all<T: Named>(
    base: &[T],
    mine: &[T],
    theirs: &[T],
    mut both: impl FnMut(Option<&T>, &T, &T) -> T,
) -> Vec<T> {
    let (was, their, my) = (by_id(base), by_id(theirs), by_id(mine));
    let kept = mine.iter().filter_map(|m| match (was.get(&m.id()), their.get(&m.id())) {
        // Gone from theirs: that holds, unless I changed it meanwhile.
        (Some(b), None) => (*b != m).then(|| m.clone()),
        (Some(b), Some(t)) if *b == m => Some((*t).clone()),
        (Some(b), Some(t)) if b == t || m == *t => Some(m.clone()),
        // Known to both but not from `base`, such as a downloaded copy opened on another device.
        (None, Some(t)) if m == *t => Some(m.clone()),
        (b, Some(t)) => Some(both(b.copied(), m, t)),
        (None, None) => Some(m.clone()),
    });
    // Gone from mine: that holds too, unless they changed it meanwhile.
    let new = theirs.iter()
        .filter(|t| !my.contains_key(&t.id()) && was.get(&t.id()).is_none_or(|b| *b != *t));
    kept.chain(new.cloned()).collect()
}

fn pick<T: PartialEq + Clone>(base: &T, mine: &T, theirs: &T) -> T {
    if mine == base { theirs.clone() } else { mine.clone() }
}

fn merge_item(b: Option<&Item>, m: &Item, t: &Item, clash: Clash, ids: &mut Ids) -> (Item, bool) {
    // Nobody knows what both started from: where they differ, both have rewritten it. Lists still
    // come together line by line.
    let blank;
    let b = match b {
        Some(b) => b,
        None => {
            let mut none = m.clone();
            match &mut none.what {
                What::List { tasks, .. } => tasks.clear(),
                What::Habits { habits, .. } => habits.clear(),
                What::Links { links, .. } => links.clear(),
                _ => return (m.clone(), m.what != t.what),
            }
            blank = none;
            &blank
        }
    };
    let mut clashed = false;
    let mut words = |b: &String, m: &String, t: &String| {
        clashed |= m != b && t != b && m != t;
        pick(b, m, t)
    };
    let what = match (&b.what, &m.what, &t.what) {
        (
            What::Card { title: b1, text: b2, label: b3 },
            What::Card { title: m1, text: m2, label: m3 },
            What::Card { title: t1, text: t2, label: t3 },
        ) => What::Card {
            title: words(b1, m1, t1),
            text: words(b2, m2, t2),
            label: pick(b3, m3, t3),
        },
        (
            What::Note { title: b1, text: b2 },
            What::Note { title: m1, text: m2 },
            What::Note { title: t1, text: t2 },
        ) => What::Note { title: words(b1, m1, t1), text: words(b2, m2, t2) },
        (
            What::List { title: b1, tasks: b2 },
            What::List { title: m1, tasks: m2 },
            What::List { title: t1, tasks: t2 },
        ) => {
            // Two versions of one task become two tasks in the same list, not two lists. Of two new
            // names for the list itself, mine stays.
            let mut twice = Vec::new();
            let mut tasks = merge_all(b2, m2, t2, |b, m, t| {
                let rewritten = m.text != t.text && b.is_none_or(|b| m.text != b.text && t.text != b.text);
                if clash == Clash::KeepBoth && rewritten {
                    twice.push(Task { id: ids.next(), ..t.clone() });
                }
                let Some(b) = b else { return m.clone() };
                Task { id: m.id, text: pick(&b.text, &m.text, &t.text), done: pick(&b.done, &m.done, &t.done) }
            });
            tasks.append(&mut twice);
            What::List { title: pick(b1, m1, t1), tasks }
        }
        (
            What::Habits { title: b1, habits: b2 },
            What::Habits { title: m1, habits: m2 },
            What::Habits { title: t1, habits: t2 },
        ) => {
            let mut twice = Vec::new();
            let mut habits = merge_all(b2, m2, t2, |b, m, t| {
                if clash == Clash::KeepBoth && m.name != t.name && b.is_none_or(|b| m.name != b.name && t.name != b.name) {
                    twice.push(Habit { id: ids.next(), ..t.clone() });
                }
                let (name, was) = b.map_or((m.name.clone(), Default::default()), |b| (pick(&b.name, &m.name, &t.name), b.days.clone()));
                // Day by day: ticked on either is ticked, unless one of them took it back.
                let kept = m.days.iter().filter(|d| t.days.contains(d) || !was.contains(d));
                let new = t.days.iter().filter(|d| !m.days.contains(d) && !was.contains(d));
                Habit { id: m.id, name, days: kept.chain(new).copied().collect() }
            });
            habits.append(&mut twice);
            What::Habits { title: pick(b1, m1, t1), habits }
        }
        (
            What::Links { title: b1, links: b2 },
            What::Links { title: m1, links: m2 },
            What::Links { title: t1, links: t2 },
        ) => {
            let mut twice = Vec::new();
            let mut links = merge_all(b2, m2, t2, |b, m, t| {
                let rewritten = |of: fn(&Web) -> &str| of(m) != of(t) && b.is_none_or(|b| of(m) != of(b) && of(t) != of(b));
                if clash == Clash::KeepBoth && (rewritten(|w| &w.name) || rewritten(|w| &w.address)) {
                    twice.push(Web { id: ids.next(), ..t.clone() });
                }
                let Some(b) = b else { return m.clone() };
                Web { id: m.id, name: pick(&b.name, &m.name, &t.name), address: pick(&b.address, &m.address, &t.address) }
            });
            links.append(&mut twice);
            What::Links { title: pick(b1, m1, t1), links }
        }
        // Of two databases, times, days or numbers mine stays, as in a record.
        (
            What::Records { title: b1, table: b2, view: b3 },
            What::Records { title: m1, table: m2, view: m3 },
            What::Records { title: t1, table: t2, view: t3 },
        ) => {
            // A view goes with its database.
            let (table, view) = pick(&(*b2, *b3), &(*m2, *m3), &(*t2, *t3));
            What::Records { title: pick(b1, m1, t1), table, view }
        }
        (
            What::Timer { title: b1, minutes: b2, run: b3 },
            What::Timer { title: m1, minutes: m2, run: m3 },
            What::Timer { title: t1, minutes: t2, run: t3 },
        ) => What::Timer { title: words(b1, m1, t1), minutes: pick(b2, m2, t2), run: pick(b3, m3, t3) },
        (
            What::Countdown { title: b1, day: b2 },
            What::Countdown { title: m1, day: m2 },
            What::Countdown { title: t1, day: t2 },
        ) => What::Countdown { title: words(b1, m1, t1), day: pick(b2, m2, t2) },
        (
            What::Goal { title: b1, now: b2, target: b3, step: b4, unit: b5 },
            What::Goal { title: m1, now: m2, target: m3, step: m4, unit: m5 },
            What::Goal { title: t1, now: t2, target: t3, step: t4, unit: t5 },
        ) => What::Goal {
            title: words(b1, m1, t1),
            now: pick(b2, m2, t2),
            target: pick(b3, m3, t3),
            step: pick(b4, m4, t4),
            unit: pick(b5, m5, t5),
        },
        (
            What::Words { text: b1, big: b2, ink: b3 },
            What::Words { text: m1, big: m2, ink: m3 },
            What::Words { text: t1, big: t2, ink: t3 },
        ) => What::Words { text: words(b1, m1, t1), big: pick(b2, m2, t2), ink: pick(b3, m3, t3) },
        (
            What::Shape { text: b1, form: b2, ink: b3 },
            What::Shape { text: m1, form: m2, ink: m3 },
            What::Shape { text: t1, form: t2, ink: t3 },
        ) => What::Shape { text: words(b1, m1, t1), form: pick(b2, m2, t2), ink: pick(b3, m3, t3) },
        // Of two words on an arrow, or two ways it goes, mine stays: two arrows between the same things would only
        // lie on top of each other.
        (
            What::Arrow { from: b1, to: b2, text: b3, bend: b4, tips: b5, ink: b6 },
            What::Arrow { from: m1, to: m2, text: m3, bend: m4, tips: m5, ink: m6 },
            What::Arrow { from: t1, to: t2, text: t3, bend: t4, tips: t5, ink: t6 },
        ) => What::Arrow {
            from: pick(b1, m1, t1),
            to: pick(b2, m2, t2),
            text: pick(b3, m3, t3),
            bend: pick(b4, m4, t4),
            tips: pick(b5, m5, t5),
            ink: pick(b6, m6, t6),
        },
        (What::Frame { title: b1 }, What::Frame { title: m1 }, What::Frame { title: t1 }) => What::Frame { title: pick(b1, m1, t1) },
        (
            What::Stroke { ink: b1, .. },
            What::Stroke { line, natural, wide, marker, ink: m1 },
            What::Stroke { ink: t1, .. },
        ) => What::Stroke { line: line.clone(), natural: *natural, wide: *wide, marker: *marker, ink: pick(b1, m1, t1) },
        (
            What::File { name: b1, .. },
            What::File { file, name: m1, ending, bytes, natural },
            What::File { name: t1, .. },
        ) => What::File { file: *file, name: pick(b1, m1, t1), ending: ending.clone(), bytes: *bytes, natural: *natural },
        _ => m.what.clone(),
    };
    let item = Item {
        id: m.id,
        at: pick(&b.at, &m.at, &t.at),
        size: pick(&b.size, &m.size, &t.size),
        locked: pick(&b.locked, &m.locked, &t.locked),
        what,
    };
    (item, clashed)
}

fn merge_page(b: Option<&Page>, m: &Page, t: &Page) -> (Page, bool) {
    // Without knowing what both started from, only the text can have been written twice.
    let Some(b) = b else { return (m.clone(), m.text != t.text) };
    let clashed = m.text != b.text && t.text != b.text && m.text != t.text;
    let page = Page {
        id: m.id,
        title: pick(&b.title, &m.title, &t.title),
        text: pick(&b.text, &m.text, &t.text),
        within: pick(&b.within, &m.within, &t.within),
    };
    (page, clashed)
}

fn merge_table(b: Option<&Table>, m: &Table, t: &Table, clash: Clash, ids: &mut Ids) -> Table {
    // Without knowing what both started from: everything in either, and of two versions both.
    let blank;
    let b = match b {
        Some(b) => b,
        None => {
            blank = Table { fields: Vec::new(), records: Vec::new(), views: Vec::new(), ..m.clone() };
            &blank
        }
    };
    let fields = merge_all(&b.fields, &m.fields, &t.fields, |b, m, t| {
        let Some(b) = b else { return Field { options: both_words(&[], &m.options, &t.options), ..m.clone() } };
        Field {
            id: m.id,
            name: pick(&b.name, &m.name, &t.name),
            kind: pick(&b.kind, &m.kind, &t.kind),
            options: both_words(&b.options, &m.options, &t.options),
        }
    });
    let views = merge_all(&b.views, &m.views, &t.views, |b, m, t| {
        let Some(b) = b else { return m.clone() };
        View {
            id: m.id,
            name: pick(&b.name, &m.name, &t.name),
            layout: pick(&b.layout, &m.layout, &t.layout),
            filters: pick(&b.filters, &m.filters, &t.filters),
            any: pick(&b.any, &m.any, &t.any),
            sort: pick(&b.sort, &m.sort, &t.sort),
            hidden: pick(&b.hidden, &m.hidden, &t.hidden),
            by: pick(&b.by, &m.by, &t.by),
        }
    });
    // Two different words in one field become two records. Of two dates, numbers or choices mine stays.
    let words: HashSet<Id> = fields.iter().filter(|f| f.kind.is_words()).map(|f| f.id).collect();
    let mut twice = Vec::new();
    let mut records = merge_all(&b.records, &m.records, &t.records, |b, m, t| {
        let mut record = Record { id: m.id, cells: Default::default() };
        let mut clashed = false;
        for field in m.cells.keys().chain(t.cells.keys()) {
            let (was, mine, theirs) = (b.map_or("", |b| b.get(*field)), m.get(*field), t.get(*field));
            // One that only one of them has is new there, unless it is known that both had it.
            let was = if b.is_none() && (mine.is_empty() || theirs.is_empty()) { "" } else { was };
            record.set(*field, if mine == was { theirs } else { mine });
            clashed |= words.contains(field) && mine != was && theirs != was && mine != theirs;
        }
        if clashed && clash == Clash::KeepBoth {
            twice.push(Rc::new(Record { id: ids.next(), cells: t.cells.clone() }));
        }
        Rc::new(record)
    });
    records.append(&mut twice);
    let mut table = Table { id: m.id, name: pick(&b.name, &m.name, &t.name), fields, records, views };
    table.tidy();
    table
}

/// Two changed lists of words as one: what either added is in it, what either removed is not.
fn both_words(b: &[String], m: &[String], t: &[String]) -> Vec<String> {
    if m == b {
        return t.to_vec();
    }
    let kept = m.iter().filter(|w| t.contains(w) || !b.contains(w));
    let new = t.iter().filter(|w| !m.contains(w) && !b.contains(w));
    kept.chain(new).cloned().collect()
}

/// Whether every name is used once: merging relies on it.
pub(crate) fn all_different<T: Eq + Hash>(names: impl IntoIterator<Item = T>) -> bool {
    let mut seen = HashSet::new();
    names.into_iter().all(|n| seen.insert(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids() -> Ids {
        Ids::new(42)
    }

    fn desk(ids: &mut Ids) -> Desk {
        let mut card = Item::card(ids.next(), [0.0, 0.0]);
        card.set_title("Plan");
        let mut note = Item::note(ids.next(), [300.0, 0.0]);
        note.set_text("First words");
        let mut list = Item::list(ids.next(), [700.0, 0.0]);
        *list.tasks_mut().unwrap() = ["Hall", "Food", "Tags"]
            .map(|t| Task { id: ids.next(), text: t.into(), done: false }).into();
        Desk { items: [card, note, list].map(Rc::new).into(), ..Desk::default() }
    }

    fn change(d: &Desk, i: usize, f: impl FnOnce(&mut Item)) -> Desk {
        let mut d = d.clone();
        f(Rc::make_mut(&mut d.items[i]));
        d
    }

    #[test]
    fn changes_to_different_things_are_both_kept() {
        let mut ids = ids();
        let base = desk(&mut ids);
        let mine = change(&base, 0, |i| i.set_title("Plan it"));
        let mut theirs = change(&base, 1, |i| i.set_text("Other words"));
        theirs.items.push(Rc::new(Item::card(ids.next(), [9.0, 9.0])));
        let both = merge(&base, &mine, &theirs, Clash::KeepBoth, &mut ids);
        assert_eq!(both.items.len(), 4);
        assert_eq!(both.items[0].title(), "Plan it");
        assert_eq!(both.items[1].text(), Some("Other words"));
    }

    #[test]
    fn one_thing_moved_here_and_renamed_there() {
        let mut ids = ids();
        let base = desk(&mut ids);
        let mine = change(&base, 0, |i| i.at = [50.0, 60.0]);
        let theirs = change(&base, 0, |i| i.set_title("Renamed"));
        let both = merge(&base, &mine, &theirs, Clash::KeepBoth, &mut ids);
        assert_eq!(both.items.len(), 3);
        assert_eq!((both.items[0].at, both.items[0].title()), ([50.0, 60.0], "Renamed"));
    }

    #[test]
    fn the_same_words_rewritten_twice_are_kept_twice() {
        let mut ids = ids();
        let base = desk(&mut ids);
        let mine = change(&base, 1, |i| i.set_text("Mine"));
        let theirs = change(&base, 1, |i| i.set_text("Theirs"));
        let both = merge(&base, &mine, &theirs, Clash::KeepBoth, &mut ids);
        let words: Vec<_> = both.items.iter().filter_map(|i| i.text()).collect();
        assert_eq!(words, ["", "Mine", "Theirs"]);
        assert!(all_different(both.items.iter().map(|i| i.id)));
        let one = merge(&base, &mine, &theirs, Clash::KeepMine, &mut ids);
        assert_eq!((one.items.len(), one.items[1].text()), (3, Some("Mine")));
    }

    #[test]
    fn copies_that_met_nowhere_before_keep_what_differs_twice() {
        let mut ids = ids();
        let mine = desk(&mut ids);
        let theirs = change(&change(&mine, 1, |i| i.set_text("Written elsewhere")), 0, |i| i.at = [9.0, 9.0]);
        let both = merge(&Desk::default(), &mine, &theirs, Clash::KeepBoth, &mut ids);
        let words: Vec<_> = both.items.iter().filter_map(|i| i.text()).collect();
        assert_eq!(words, ["", "First words", "Written elsewhere"]);
        assert_eq!(both.items[0].at, [0.0, 0.0]);
        let theirs = change(&mine, 2, |i| {
            let tasks = i.tasks_mut().unwrap();
            tasks[1].text = "Drinks".into();
            tasks.push(Task { id: ids.next(), text: "Music".into(), done: true });
        });
        let both = merge(&Desk::default(), &mine, &theirs, Clash::KeepBoth, &mut ids);
        let tasks: Vec<_> = both.items[2].tasks().iter().map(|t| t.text.as_str()).collect();
        assert_eq!((both.items.len(), tasks), (3, vec!["Hall", "Food", "Tags", "Music", "Drinks"]));
        assert_eq!(merge(&Desk::default(), &mine, &mine.clone(), Clash::KeepBoth, &mut ids), mine);
    }

    #[test]
    fn removing_holds_unless_the_other_side_changed_it() {
        let mut ids = ids();
        let base = desk(&mut ids);
        let mut mine = base.clone();
        mine.items.remove(1);
        let theirs = change(&base, 0, |i| i.set_title("Renamed"));
        assert_eq!(merge(&base, &mine, &theirs, Clash::KeepBoth, &mut ids).items.len(), 2);
        assert_eq!(merge(&base, &theirs, &mine, Clash::KeepBoth, &mut ids).items.len(), 2);
        let theirs = change(&base, 1, |i| i.set_text("Still needed"));
        for both in [
            merge(&base, &mine, &theirs, Clash::KeepBoth, &mut ids),
            merge(&base, &theirs, &mine, Clash::KeepBoth, &mut ids),
        ] {
            assert!(both.items.iter().any(|i| i.text() == Some("Still needed")));
        }
    }

    #[test]
    fn tasks_come_together_one_by_one() {
        let mut ids = ids();
        let base = desk(&mut ids);
        let extra = Task { id: ids.next(), text: "Music".into(), done: false };
        let mine = change(&base, 2, |i| {
            let tasks = i.tasks_mut().unwrap();
            tasks[0].done = true;
            tasks[2].text = "Name tags".into();
            tasks.push(extra);
        });
        let theirs = change(&base, 2, |i| {
            let tasks = i.tasks_mut().unwrap();
            tasks[2].text = "Badges".into();
            tasks[0].text = "Book the hall".into();
            tasks.remove(1);
        });
        let both = merge(&base, &mine, &theirs, Clash::KeepBoth, &mut ids);
        assert_eq!(both.items.len(), 3);
        let tasks: Vec<_> = both.items[2].tasks().iter().map(|t| (t.text.as_str(), t.done)).collect();
        assert_eq!(
            tasks,
            [("Book the hall", true), ("Name tags", false), ("Music", false), ("Badges", false)]
        );
    }

    fn widget(ids: &mut Ids, make: fn(Id, [f32; 2]) -> Item, fill: impl FnOnce(&mut Item)) -> Desk {
        let mut item = make(ids.next(), [0.0; 2]);
        fill(&mut item);
        Desk { items: vec![Rc::new(item)], ..Desk::default() }
    }

    #[test]
    fn habits_come_together_day_by_day() {
        let mut ids = ids();
        let day = |w: &str| crate::Day::read(w).unwrap();
        let line = ids.next();
        let base = widget(&mut ids, Item::habits, |i| i.add_line(line, "Read"));
        let days = |d: &Desk, f: &dyn Fn(&mut Habit)| change(d, 0, |i| if let What::Habits { habits, .. } = &mut i.what { f(&mut habits[0]) });
        let base = days(&base, &|h| h.days = [day("2026-12-28")].into());
        let mine = days(&base, &|h| { h.days.insert(day("2026-12-29")); h.days.remove(&day("2026-12-28")); });
        let theirs = days(&base, &|h| { h.days.insert(day("2026-12-30")); h.name = "Read a book".into(); });
        let habits = |d: &Desk| match &d.items[0].what { What::Habits { habits, .. } => habits.clone(), _ => Vec::new() };
        for both in [merge(&base, &mine, &theirs, Clash::KeepBoth, &mut ids), merge(&base, &theirs, &mine, Clash::KeepBoth, &mut ids)] {
            let all = habits(&both);
            assert_eq!((both.items.len(), all.len(), all[0].name.as_str()), (1, 1, "Read a book"));
            assert_eq!(all[0].days, [day("2026-12-29"), day("2026-12-30")].into());
        }
        // Never met before: every day either has, and one habit each for two names.
        let all = habits(&merge(&Desk::default(), &mine, &theirs, Clash::KeepBoth, &mut ids));
        assert_eq!((all.len(), all[0].days.len(), all[1].name.as_str()), (2, 3, "Read a book"));
    }

    #[test]
    fn links_come_together_and_both_versions_of_one_stay() {
        let mut ids = ids();
        let (line, more) = (ids.next(), ids.next());
        let base = widget(&mut ids, Item::links, |i| i.add_line(line, "krackeddevs.com"));
        let mine = change(&base, 0, |i| i.set_line(line, "KD"));
        let theirs = change(&base, 0, |i| {
            if let What::Links { links, .. } = &mut i.what { links[0].address = "krackeddevs.com/labs".into(); }
            i.add_line(more, "example.com");
        });
        let both = merge(&base, &mine, &theirs, Clash::KeepBoth, &mut ids);
        let links = |d: &Desk| match &d.items[0].what {
            What::Links { links, .. } => links.iter().map(|l| format!("{} {}", l.name, l.address)).collect::<Vec<_>>(),
            _ => Vec::new(),
        };
        assert_eq!((both.items.len(), links(&both)), (1, vec!["KD krackeddevs.com/labs".into(), " example.com".into()]));
        let other = change(&base, 0, |i| i.set_line(line, "Home"));
        assert_eq!(links(&merge(&base, &mine, &other, Clash::KeepBoth, &mut ids)), ["KD krackeddevs.com", "Home krackeddevs.com"]);
        assert_eq!(links(&merge(&base, &mine, &other, Clash::KeepMine, &mut ids)), ["KD krackeddevs.com"]);
    }

    #[test]
    fn other_widgets_come_together_part_by_part() {
        let mut ids = ids();
        let base = widget(&mut ids, Item::goal, |i| i.set_title("Books"));
        let goal = |d: &Desk, f: &dyn Fn(&mut crate::Amount, &mut crate::Amount)| change(d, 0, |i| {
            if let What::Goal { now, target, .. } = &mut i.what { f(now, target) }
        });
        let mine = goal(&base, &|now, _| *now = crate::Amount::whole(3));
        let theirs = goal(&change(&base, 0, |i| i.set_title("Books this year")), &|_, target| *target = crate::Amount::whole(24));
        let both = merge(&base, &mine, &theirs, Clash::KeepBoth, &mut ids);
        assert!(matches!(&both.items[..], [i] if matches!(&i.what, What::Goal { title, now, target, .. }
            if title == "Books this year" && now.to_string() == "3" && target.to_string() == "24")));
        // Of two numbers mine stays, and two new names are both kept.
        let other = goal(&base, &|now, _| *now = crate::Amount::whole(9));
        assert_eq!(merge(&base, &mine, &other, Clash::KeepBoth, &mut ids), mine);
        let (one, two) = (change(&base, 0, |i| i.set_title("Novels")), change(&base, 0, |i| i.set_title("Comics")));
        assert_eq!(merge(&base, &one, &two, Clash::KeepBoth, &mut ids).items.len(), 2);

        // Started here, renamed there; and a view is never taken without its database.
        let base = widget(&mut ids, Item::timer, |_| {});
        let mine = change(&base, 0, |i| if let What::Timer { run, .. } = &mut i.what { *run = crate::Run::Until(5) });
        let theirs = change(&base, 0, |i| i.set_title("Study"));
        assert!(matches!(&merge(&base, &mine, &theirs, Clash::KeepBoth, &mut ids).items[0].what,
            What::Timer { title, run: crate::Run::Until(5), .. } if title == "Study"));
        let base = widget(&mut ids, Item::records, |_| {});
        let leads = |d: &Desk, t: u64, v: Option<u64>| change(d, 0, |i| {
            if let What::Records { table, view, .. } = &mut i.what { (*table, *view) = (Some(Id(t)), v.map(Id)) }
        });
        let (mine, theirs) = (leads(&base, 1, None), leads(&base, 2, Some(3)));
        assert_eq!(merge(&base, &mine, &theirs, Clash::KeepBoth, &mut ids), mine);
        assert_eq!(merge(&base, &theirs, &mine, Clash::KeepBoth, &mut ids), theirs);
    }

    fn pages(ids: &mut Ids) -> Desk {
        let mut desk = Desk::default();
        for title in ["Trip", "Food", "Work"] {
            desk.pages.push(Rc::new(Page { title: title.into(), text: "Before".into(), ..Page::new(ids.next(), None) }));
        }
        desk
    }

    fn page(d: &Desk, i: usize, f: impl FnOnce(&mut Page)) -> Desk {
        let mut d = d.clone();
        f(Rc::make_mut(&mut d.pages[i]));
        d
    }

    #[test]
    fn pages_come_together_and_both_versions_of_one_stay() {
        let mut ids = ids();
        let base = pages(&mut ids);
        let trip = base.pages[0].id;
        let mine = page(&page(&base, 0, |p| p.title = "Trip to Ipoh".into()), 1, |p| p.within = Some(trip));
        let theirs = page(&base, 0, |p| p.text = "Bus at nine".into());
        let both = merge(&base, &mine, &theirs, Clash::KeepBoth, &mut ids);
        assert_eq!((both.pages.len(), both.pages[0].title.as_str(), both.pages[0].text.as_str()), (3, "Trip to Ipoh", "Bus at nine"));
        assert_eq!(both.pages[1].within, Some(trip));
        let mine = page(&base, 2, |p| p.text = "Mine".into());
        let theirs = page(&base, 2, |p| p.text = "Theirs".into());
        let both = merge(&base, &mine, &theirs, Clash::KeepBoth, &mut ids);
        let all: Vec<_> = both.pages.iter().map(|p| (p.title.as_str(), p.text.as_str())).collect();
        assert_eq!(all[2..], [("Work", "Mine"), ("Work (other version)", "Theirs")]);
        assert_eq!(merge(&base, &mine, &theirs, Clash::KeepMine, &mut ids).pages.len(), 3);
    }

    #[test]
    fn a_page_written_inside_a_removed_one_is_not_lost() {
        let mut ids = ids();
        let base = pages(&mut ids);
        let mut mine = base.clone();
        let gone = mine.pages.remove(0);
        let mut theirs = base.clone();
        theirs.pages.push(Rc::new(Page { title: "New".into(), ..Page::new(ids.next(), Some(gone.id)) }));
        let both = merge(&base, &mine, &theirs, Clash::KeepBoth, &mut ids);
        assert_eq!(both.pages.len(), 3);
        assert!(both.tree().iter().any(|(depth, p)| *depth == 0 && p.title == "New"));
        // Each put one inside the other.
        let (a, b) = (base.pages[0].id, base.pages[1].id);
        let mine = page(&base, 0, |p| p.within = Some(b));
        let theirs = page(&base, 1, |p| p.within = Some(a));
        assert_eq!(merge(&base, &mine, &theirs, Clash::KeepBoth, &mut ids).tree().len(), 3);
    }

    fn table(ids: &mut Ids) -> (Desk, Id) {
        let mut t = Table::new(ids.next(), "Work", crate::Preset::Projects, ids);
        for name in ["Hall", "Food"] {
            let cells = [(crate::NAME, name.to_string()), (t.fields[3].id, "Aina".into())].into();
            t.records.push(Rc::new(Record { id: ids.next(), cells }));
        }
        let status = t.fields[1].id;
        (Desk { tables: vec![Rc::new(t)], ..Desk::default() }, status)
    }

    fn change_table(d: &Desk, f: impl FnOnce(&mut Table)) -> Desk {
        let mut d = d.clone();
        f(Rc::make_mut(&mut d.tables[0]));
        d
    }

    #[test]
    fn records_come_together_field_by_field() {
        let mut ids = ids();
        let (base, status) = table(&mut ids);
        let set = |t: &mut Table, i: usize, field: Id, words: &str| Rc::make_mut(&mut t.records[i]).set(field, words);
        let mine = change_table(&base, |t| {
            set(t, 0, status, "Doing");
            set(t, 0, crate::NAME, "Big hall");
            t.fields[1].options.push("Later".into());
            t.views[0].name = "Everything".into();
        });
        let new = ids.next();
        let theirs = change_table(&base, |t| {
            set(t, 0, status, "Done");
            t.fields[1].options.retain(|o| o != "To do");
            t.fields[1].options.push("Dropped".into());
            t.views[0].sort = vec![crate::Sort { field: status, down: true }];
            t.fields.push(Field::new(new, "Cost", crate::Kind::Number, &[]));
            set(t, 1, new, "20");
        });
        let both = merge(&base, &mine, &theirs, Clash::KeepBoth, &mut ids);
        let t = &both.tables[0];
        assert_eq!((t.records.len(), t.fields.len()), (2, 5));
        assert_eq!((t.records[0].name(), t.records[0].get(status), t.records[1].get(new)), ("Big hall", "Doing", "20"));
        assert_eq!(t.fields[1].options, ["Doing", "Done", "Later", "Dropped"]);
        assert_eq!((t.views[0].name.as_str(), t.views[0].sort.len()), ("Everything", 1));
    }

    #[test]
    fn a_record_renamed_twice_becomes_two_and_emptied_cells_stay_empty() {
        let mut ids = ids();
        let (base, _) = table(&mut ids);
        let who = base.tables[0].fields[3].id;
        let name = |words: &'static str| move |t: &mut Table| Rc::make_mut(&mut t.records[0]).set(crate::NAME, words);
        let (mine, theirs) = (change_table(&base, name("Dewan")), change_table(&base, name("Auditorium")));
        let names = |d: &Desk| d.tables[0].records.iter().map(|r| r.name().to_string()).collect::<Vec<_>>();
        assert_eq!(names(&merge(&base, &mine, &theirs, Clash::KeepBoth, &mut ids)), ["Dewan", "Food", "Auditorium"]);
        assert_eq!(names(&merge(&base, &mine, &theirs, Clash::KeepMine, &mut ids)), ["Dewan", "Food"]);
        let mine = change_table(&base, |t| Rc::make_mut(&mut t.records[0]).set(who, ""));
        let both = merge(&base, &mine, &theirs, Clash::KeepBoth, &mut ids);
        assert_eq!((both.tables[0].records[0].get(who), names(&both)[0].as_str()), ("", "Auditorium"));
        // Never met before: what only one of them has is kept.
        let both = merge(&Desk::default(), &mine, &base, Clash::KeepBoth, &mut ids);
        assert_eq!((both.tables[0].records.len(), both.tables[0].records[0].get(who)), (2, "Aina"));
        assert_eq!(merge(&Desk::default(), &base, &base.clone(), Clash::KeepBoth, &mut ids), base);
    }

    /// Both windows must end up with the same things whichever of them does the merging.
    #[test]
    fn nothing_anyone_wrote_is_lost_in_thousands_of_mixed_changes() {
        let mut ids = ids();
        let mut dice = Ids::new(3);
        let mut roll = |n: u64| (u64::from_str_radix(&dice.next().to_string(), 16).unwrap() % n) as usize;
        for round in 0..2000 {
            let base = desk(&mut ids);
            let mut written = Vec::new();
            let mut side = |name: &str, roll: &mut dyn FnMut(u64) -> usize| {
                let mut d = base.clone();
                for step in 0..1 + roll(4) {
                    let words = format!("{name} {round} {step}");
                    let i = roll(d.items.len() as u64);
                    let item = Rc::make_mut(&mut d.items[i]);
                    match roll(3) {
                        0 => item.at[0] += 10.0,
                        1 if item.tasks().is_empty() => item.set_text(&words),
                        1 => {
                            let k = roll(item.tasks().len() as u64);
                            item.tasks_mut().unwrap()[k].text = words;
                        }
                        _ => {
                            let mut new = Item::card(ids.next(), [0.0, 0.0]);
                            new.set_title(&words);
                            d.items.push(Rc::new(new));
                        }
                    }
                }
                for item in &d.items {
                    let mine = |t: &str| t.starts_with(name).then(|| t.to_string());
                    written.extend(mine(item.title()));
                    written.extend(item.text().and_then(mine));
                    written.extend(item.tasks().iter().filter_map(|t| mine(&t.text)));
                }
                d
            };
            let mine = side("mine", &mut roll);
            let theirs = side("theirs", &mut roll);
            let both = merge(&base, &mine, &theirs, Clash::KeepBoth, &mut ids);
            let all = crate::write(&both);
            for words in &written {
                assert!(all.contains(&format!("\"{words}\"")), "round {round}: lost {words}");
            }
            assert!(all_different(both.items.iter().map(|i| i.id)));
        }
    }

    #[test]
    fn a_drawing_changed_on_two_devices_comes_together() {
        use crate::{End, Ink};
        let mut ids = ids();
        let (a, b) = (Item::words(ids.next(), [0.0; 2]), Item::words(ids.next(), [0.0, 200.0]));
        let arrow = Item::arrow(ids.next(), End::fixed(a.id, [0.0; 2]), End::loose([500.0, 0.0]));
        let base = Desk { items: [a, b, arrow].map(Rc::new).into(), ..Desk::default() };
        let (mut mine, mut theirs) = (base.clone(), base.clone());
        Rc::make_mut(&mut mine.items[0]).set_text("One");
        Rc::make_mut(&mut theirs.items[0]).what.set_ink(Ink::Red);
        Rc::make_mut(&mut theirs.items[0]).locked = true;
        let two = mine.items[1].id;
        if let What::Arrow { to, .. } = &mut Rc::make_mut(&mut mine.items[2]).what {
            *to = End::fixed(two, [0.0; 2]);
        }
        Rc::make_mut(&mut theirs.items[2]).what.set_ink(Ink::Blue);
        let both = merge(&base, &mine, &theirs, Clash::KeepBoth, &mut ids);
        assert_eq!(both.items.len(), 3);
        assert!(both.items[0].text() == Some("One") && both.items[0].what.ink() == Some(Ink::Red) && both.items[0].locked);
        assert!(matches!(&both.items[2].what, What::Arrow { to, ink: Ink::Blue, .. } if to.on == Some(two)));
        // Words written twice are kept twice.
        Rc::make_mut(&mut theirs.items[0]).set_text("Two");
        assert_eq!(merge(&base, &mine, &theirs, Clash::KeepBoth, &mut ids).items.len(), 4);
    }
}
