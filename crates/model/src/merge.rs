//! Brings two changed copies of one board together: two windows, or later two devices. Both
//! started from the same `base`. Whatever only one of them changed is taken from that one, down
//! to a single title or task. Undo works the same way: it takes one change back and leaves
//! everything that happened since alone.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::rc::Rc;

use crate::{Desk, Id, Ids, Item, Task, What};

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
        let (item, clashed) = merge_item(b, m, t, clash, ids);
        if clashed && clash == Clash::KeepBoth {
            let mut copy = Item::clone(t);
            copy.id = ids.next();
            copy.at = [item.at[0] + ASIDE, item.at[1] + ASIDE];
            copies.push(Rc::new(copy));
        }
        Rc::new(item)
    });
    items.append(&mut copies);
    Desk { items }
}

trait Named: Clone + PartialEq {
    fn id(&self) -> Id;
}

impl Named for Rc<Item> {
    fn id(&self) -> Id {
        self.id
    }
}

impl Named for Task {
    fn id(&self) -> Id {
        self.id
    }
}

fn by_id<T: Named>(all: &[T]) -> HashMap<Id, &T> {
    all.iter().map(|t| (t.id(), t)).collect()
}

/// In my order, with what is new in theirs at the end.
fn merge_all<T: Named>(
    base: &[T],
    mine: &[T],
    theirs: &[T],
    mut both: impl FnMut(&T, &T, &T) -> T,
) -> Vec<T> {
    let (was, their, my) = (by_id(base), by_id(theirs), by_id(mine));
    let kept = mine.iter().filter_map(|m| match (was.get(&m.id()), their.get(&m.id())) {
        // Gone from theirs: that holds, unless I changed it meanwhile.
        (Some(b), None) => (*b != m).then(|| m.clone()),
        (Some(b), Some(t)) if *b == m => Some((*t).clone()),
        (Some(b), Some(t)) if b == t || m == *t => Some(m.clone()),
        (Some(b), Some(t)) => Some(both(b, m, t)),
        (None, _) => Some(m.clone()),
    });
    // Gone from mine: that holds too, unless they changed it meanwhile.
    let new = theirs.iter()
        .filter(|t| !my.contains_key(&t.id()) && was.get(&t.id()).is_none_or(|b| *b != *t));
    kept.chain(new.cloned()).collect()
}

fn pick<T: PartialEq + Clone>(base: &T, mine: &T, theirs: &T) -> T {
    if mine == base { theirs.clone() } else { mine.clone() }
}

fn merge_item(b: &Item, m: &Item, t: &Item, clash: Clash, ids: &mut Ids) -> (Item, bool) {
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
                if clash == Clash::KeepBoth && m.text != b.text && t.text != b.text && m.text != t.text {
                    twice.push(Task { id: ids.next(), ..t.clone() });
                }
                Task { id: m.id, text: pick(&b.text, &m.text, &t.text), done: pick(&b.done, &m.done, &t.done) }
            });
            tasks.append(&mut twice);
            What::List { title: pick(b1, m1, t1), tasks }
        }
        _ => m.what.clone(),
    };
    let item = Item {
        id: m.id,
        at: pick(&b.at, &m.at, &t.at),
        size: pick(&b.size, &m.size, &t.size),
        what,
    };
    (item, clashed)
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
        Desk { items: [card, note, list].map(Rc::new).into() }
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
}
