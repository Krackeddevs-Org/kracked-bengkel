//! Keeps a board on the device. The rules: what is there and can't be read is never written over,
//! and a second window with the same board never loses the first one's work.

use crate::file::{read_save, write_save};
use crate::{Clash, Desk, Id, Ids, Unreadable, merge};

/// Where the board is kept, in the browser's storage for this address.
pub const SHELF: &str = "kracked-bengkel.board";
/// The board as it was when it was last opened, in case the newest can't be read.
pub(crate) const EARLIER: &str = "kracked-bengkel.board.earlier";
const ASIDE: &str = "kracked-bengkel.board.unreadable";
/// How many saves back two windows can still tell what they had in common.
const SAVES: usize = 32;
/// The name of the starter, which every first visit begins with.
const START: Id = Id(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// The browser gives this address no more room.
    Full,
    /// The browser keeps nothing for this address.
    Blocked,
    /// A newer version of the app saved here: this one has to be reloaded first.
    Newer,
}

/// A place that keeps text by name, such as the browser's `localStorage`.
pub trait Shelf {
    fn get(&self, name: &str) -> Result<Option<String>, Trouble>;
    fn set(&mut self, name: &str, text: &str) -> Result<(), Trouble>;
    fn remove(&mut self, name: &str);
}

#[derive(Debug, PartialEq)]
pub enum Opened {
    /// Nothing was kept here yet.
    New,
    Board(Desk),
    /// The newest could not be read and was put aside; this is the one from last time.
    Earlier(Desk),
    /// It could not be read and was put aside, and there is no other.
    Unreadable,
    /// Kept here, but nothing will be saved until this is solved.
    Trouble(Trouble),
}

pub struct Keeper<S> {
    pub shelf: S,
    /// The board as this window last read or saved it: what others started from too.
    base: Desk,
    seen: Option<String>,
    /// The names of the saves this board grew from, the newest last.
    saves: Vec<Id>,
    /// What the board was at those saves this window has seen.
    known: Vec<(Id, Desk)>,
}

impl<S: Shelf> Keeper<S> {
    /// `starter` is what a first visit shows. It counts as saved: nobody wrote it.
    pub fn open(shelf: S, starter: &Desk) -> (Self, Opened) {
        let mut k = Keeper {
            shelf, base: Desk::default(), seen: None, saves: Vec::new(), known: Vec::new(),
        };
        let opened = k.read_shelf();
        if k.saves.is_empty() && !matches!(opened, Opened::Board(_) | Opened::Earlier(_)) {
            k.grew_from(starter, &[START]);
        }
        (k, opened)
    }

    /// From here on `desk`, saved after all of `saves`, is what others started from too.
    fn grew_from(&mut self, desk: &Desk, saves: &[Id]) {
        self.base = desk.clone();
        for save in saves {
            if !self.saves.contains(save) {
                self.saves.push(*save);
            }
        }
        if let Some(last) = saves.last() {
            self.known.push((*last, desk.clone()));
        }
        self.saves.drain(..self.saves.len().saturating_sub(SAVES));
        self.known.drain(..self.known.len().saturating_sub(SAVES));
    }

    fn read_shelf(&mut self) -> Opened {
        let text = match self.shelf.get(SHELF) {
            Ok(Some(text)) => text,
            Ok(None) => return Opened::New,
            Err(trouble) => return Opened::Trouble(trouble),
        };
        match read_save(&text) {
            Ok((desk, saves)) => {
                self.grew_from(&desk, &saves);
                // Only a spare: without room for it, the board itself still saves.
                let _ = self.shelf.set(EARLIER, &text);
                self.seen = Some(text);
                Opened::Board(desk)
            }
            Err(Unreadable::Newer) => Opened::Trouble(Trouble::Newer),
            Err(_) => {
                if let Err(trouble) = self.put_aside(&text) {
                    return Opened::Trouble(trouble);
                }
                self.seen = Some(text);
                match self.shelf.get(EARLIER).ok().flatten().and_then(|t| read_save(&t).ok()) {
                    Some((desk, saves)) => {
                        self.grew_from(&desk, &saves);
                        Opened::Earlier(desk)
                    }
                    None => Opened::Unreadable,
                }
            }
        }
    }

    /// Keeps text nobody could read, next to any kept before.
    fn put_aside(&mut self, text: &str) -> Result<(), Trouble> {
        for name in (1..).map(aside_name) {
            match self.shelf.get(&name)? {
                Some(kept) if kept == text => break,
                Some(_) => {}
                None => return self.shelf.set(&name, text),
            }
        }
        Ok(())
    }

    /// What was put aside, the newest last, for downloading.
    pub fn unreadable(&self) -> Vec<String> {
        (1..).map_while(|n| self.shelf.get(&aside_name(n)).ok().flatten()).collect()
    }

    pub fn is_saved(&self, desk: &Desk) -> bool {
        *desk == self.base
    }

    /// Saves the board. When another window saved meanwhile, both are brought together first, and
    /// the result is handed back to be shown.
    pub fn save(&mut self, desk: &Desk, ids: &mut Ids) -> Result<Option<Desk>, Trouble> {
        let merged = self.catch_up(desk, ids)?;
        let now = merged.as_ref().unwrap_or(desk);
        if *now != self.base || self.seen.is_none() {
            let mut saves = self.saves.clone();
            saves.push(ids.next());
            let text = write_save(now, &saves);
            match self.shelf.set(SHELF, &text) {
                Err(Trouble::Full) => {
                    // The spare copy makes way for the real one.
                    self.shelf.remove(EARLIER);
                    self.shelf.set(SHELF, &text)?;
                }
                other => other?,
            }
            self.grew_from(now, &saves);
            self.seen = Some(text);
        }
        Ok(merged)
    }

    /// Another window saved: what this one should show now, if that is something else.
    pub fn catch_up(&mut self, desk: &Desk, ids: &mut Ids) -> Result<Option<Desk>, Trouble> {
        let Some(text) = self.shelf.get(SHELF)? else {
            // Cleared from outside: what is on screen is saved again.
            self.seen = None;
            return Ok(None);
        };
        if self.seen.as_ref() == Some(&text) {
            return Ok(None);
        }
        match read_save(&text) {
            Ok((theirs, saves)) => {
                // Almost always the last save. But two windows can save in the same instant, unseen
                // by each other; then what they had in common is older.
                let base = saves.iter().rev()
                    .find_map(|save| self.known.iter().find(|(known, _)| known == save))
                    .map_or(&self.base, |(_, desk)| desk);
                let merged = merge(base, desk, &theirs, Clash::KeepBoth, ids);
                self.grew_from(&theirs, &saves);
                self.seen = Some(text);
                Ok((merged != *desk).then_some(merged))
            }
            Err(Unreadable::Newer) => Err(Trouble::Newer),
            Err(_) => {
                self.put_aside(&text)?;
                self.seen = None;
                Ok(None)
            }
        }
    }
}

fn aside_name(n: usize) -> String {
    if n == 1 { ASIDE.into() } else { format!("{ASIDE}-{n}") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Board, Item};
    use std::{cell::RefCell, collections::HashMap, rc::Rc};

    /// One browser's storage, which its windows share.
    #[derive(Clone)]
    struct Memory {
        kept: Rc<RefCell<HashMap<String, String>>>,
        room: usize,
        blocked: bool,
    }

    impl Memory {
        fn new() -> Self {
            Memory { kept: Rc::default(), room: usize::MAX, blocked: false }
        }

        fn put(&self, name: &str, text: &str) {
            self.kept.borrow_mut().insert(name.into(), text.into());
        }
    }

    impl Shelf for Memory {
        fn get(&self, name: &str) -> Result<Option<String>, Trouble> {
            if self.blocked { Err(Trouble::Blocked) } else { Ok(self.kept.borrow().get(name).cloned()) }
        }

        fn set(&mut self, name: &str, text: &str) -> Result<(), Trouble> {
            if self.blocked {
                return Err(Trouble::Blocked);
            }
            let others: usize = self.kept.borrow().iter().filter(|(n, _)| *n != name).map(|(_, t)| t.len()).sum();
            if others + text.len() > self.room {
                return Err(Trouble::Full);
            }
            self.put(name, text);
            Ok(())
        }

        fn remove(&mut self, name: &str) {
            self.kept.borrow_mut().remove(name);
        }
    }

    /// Both windows of a first visit begin with the same things.
    fn starter() -> Desk {
        Desk { items: vec![Rc::new(Item::note(Ids::new(0).next(), [0.0; 2]))], ..Desk::default() }
    }

    struct Window {
        board: Board,
        keeper: Keeper<Memory>,
    }

    impl Window {
        fn open(memory: &Memory, seed: u64) -> Window {
            let (keeper, opened) = Keeper::open(memory.clone(), &starter());
            let desk = match opened {
                Opened::Board(desk) | Opened::Earlier(desk) => desk,
                _ => starter(),
            };
            Window { board: Board::new(desk, Ids::new(seed)), keeper }
        }

        fn write(&mut self, title: &str) {
            self.board.add(|id| {
                let mut i = Item::card(id, [0.0; 2]);
                i.set_title(title);
                i
            });
        }

        fn save(&mut self) {
            let desk = self.board.desk().clone();
            if let Some(merged) = self.keeper.save(&desk, &mut self.board.ids).unwrap() {
                self.board.take(merged);
            }
            assert!(self.keeper.is_saved(self.board.desk()));
        }

        fn titles(&self) -> Vec<String> {
            let items = &self.board.desk().items;
            let mut all: Vec<_> = items.iter().map(|i| i.title().to_string()).filter(|t| !t.is_empty()).collect();
            all.sort();
            all
        }
    }

    #[test]
    fn a_saved_board_opens_again() {
        let memory = Memory::new();
        let mut w = Window::open(&memory, 1);
        w.write("One");
        assert!(!w.keeper.is_saved(w.board.desk()));
        w.save();
        assert_eq!(Window::open(&memory, 2).titles(), ["One"]);
    }

    #[test]
    fn an_emptied_board_stays_empty() {
        let memory = Memory::new();
        let mut w = Window::open(&memory, 1);
        let id = w.board.desk().items[0].id;
        w.board.remove(id);
        w.save();
        assert_eq!(Keeper::open(memory, &starter()).1, Opened::Board(Desk::default()));
    }

    #[test]
    fn two_first_windows_share_one_starter() {
        let memory = Memory::new();
        let (mut a, mut b) = (Window::open(&memory, 1), Window::open(&memory, 2));
        let id = a.board.desk().items[0].id;
        assert!(a.keeper.is_saved(a.board.desk()));
        a.board.update(id, None, |i| i.set_title("Mine now"));
        b.write("From b");
        a.save();
        b.save();
        a.save();
        assert_eq!(a.titles(), ["From b", "Mine now"]);
        assert_eq!(a.titles(), b.titles());
        assert_eq!(b.board.desk().items.len(), 2);
    }

    #[test]
    fn two_windows_keep_each_others_work() {
        let memory = Memory::new();
        let (mut a, mut b) = (Window::open(&memory, 1), Window::open(&memory, 2));
        for round in 0..20 {
            a.write(&format!("a{round:02}"));
            b.write(&format!("b{round:02}"));
            if round % 3 == 0 { b.save() }
            a.save();
            b.save();
        }
        a.save();
        assert_eq!(a.titles().len(), 40);
        assert_eq!(a.titles(), b.titles());
        assert_eq!(a.titles(), Window::open(&memory, 3).titles());
    }

    /// Saves as if what others saved since `before` had not arrived yet.
    fn save_unseen(w: &mut Window, memory: &Memory, before: Option<String>) {
        match before {
            Some(text) => memory.put(SHELF, &text),
            None => drop(memory.kept.borrow_mut().remove(SHELF)),
        }
        w.save();
    }

    #[test]
    fn two_saves_in_the_same_instant_both_count() {
        let memory = Memory::new();
        let (mut a, mut b) = (Window::open(&memory, 1), Window::open(&memory, 2));
        for round in 0..40 {
            let before = memory.kept.borrow().get(SHELF).cloned();
            a.write(&format!("a{round:02}"));
            b.write(&format!("b{round:02}"));
            a.save();
            save_unseen(&mut b, &memory, before);
            a.save();
            b.save();
            assert_eq!(a.titles().len(), 2 * round + 2);
            assert_eq!(a.titles(), b.titles());
        }
    }

    #[test]
    fn three_busy_windows_lose_nothing() {
        let memory = Memory::new();
        let mut all: Vec<_> = (1..4).map(|n| Window::open(&memory, n)).collect();
        let mut dice = Ids::new(99);
        let mut roll = |n: u64| dice.next().0 % n;
        let mut written = Vec::new();
        let mut earlier = None;
        for round in 0..1500 {
            let w = &mut all[roll(3) as usize];
            let before = memory.kept.borrow().get(SHELF).cloned();
            match roll(5) {
                0 | 1 if written.len() < 150 => {
                    written.push(format!("{round:04}"));
                    w.write(&written[written.len() - 1]);
                }
                2 => {
                    // Whoever it is overwritten for hears about it right after.
                    save_unseen(w, &memory, earlier.clone().or(before.clone()));
                    all.iter_mut().for_each(Window::save);
                }
                _ => w.save(),
            }
            earlier = before;
        }
        for _ in 0..3 {
            all.iter_mut().for_each(Window::save);
        }
        for w in &all {
            assert_eq!(w.titles(), written);
        }
    }

    #[test]
    fn what_cannot_be_read_is_kept_and_the_earlier_board_opens() {
        let memory = Memory::new();
        let mut w = Window::open(&memory, 1);
        w.write("One");
        w.save();
        let mut w = Window::open(&memory, 2);
        w.write("Two");
        w.save();
        let broken = memory.kept.borrow()[SHELF].replace("\"items\":[", "\"items\":[oops");
        memory.put(SHELF, &broken);
        let (_, opened) = Keeper::open(memory.clone(), &starter());
        assert!(matches!(opened, Opened::Earlier(d) if d.items.len() == 2));
        let mut w = Window::open(&memory, 3);
        w.write("Three");
        w.save();
        assert_eq!(w.titles(), ["One", "Three"]);
        assert_eq!(w.keeper.unreadable(), [broken]);
    }

    #[test]
    fn several_unreadable_boards_are_all_kept() {
        let memory = Memory::new();
        for n in 0..3 {
            memory.put(SHELF, &format!("nonsense {n}"));
            assert_eq!(Keeper::open(memory.clone(), &starter()).1, Opened::Unreadable);
        }
        assert_eq!(Keeper::open(memory, &starter()).0.unreadable(), ["nonsense 0", "nonsense 1", "nonsense 2"]);
    }

    #[test]
    fn a_newer_board_is_left_alone() {
        let memory = Memory::new();
        let newer = r#"{"format":"kracked-bengkel.board/9","things":[]}"#;
        memory.put(SHELF, newer);
        let (mut k, opened) = Keeper::open(memory.clone(), &starter());
        assert_eq!(opened, Opened::Trouble(Trouble::Newer));
        let mut w = Window::open(&Memory::new(), 1);
        w.write("Mine");
        assert_eq!(k.save(w.board.desk(), &mut Ids::new(1)), Err(Trouble::Newer));
        assert_eq!(memory.kept.borrow()[SHELF], newer);
    }

    #[test]
    fn without_room_the_last_saved_board_stays_whole() {
        let mut memory = Memory::new();
        let mut w = Window::open(&memory, 1);
        w.write("One");
        w.save();
        memory.room = memory.kept.borrow()[SHELF].len() * 2 + 200;
        let mut w = Window::open(&memory, 2);
        assert!(memory.kept.borrow().contains_key(EARLIER));
        // The spare copy makes way first.
        w.write(&"long ".repeat(30));
        w.save();
        assert!(!memory.kept.borrow().contains_key(EARLIER));
        w.write(&"longer ".repeat(200));
        let desk = w.board.desk().clone();
        assert_eq!(w.keeper.save(&desk, &mut w.board.ids), Err(Trouble::Full));
        assert!(!w.keeper.is_saved(&desk));
        assert_eq!(Window::open(&memory, 3).titles().len(), 2);
    }

    #[test]
    fn a_browser_that_keeps_nothing_says_so() {
        let mut memory = Memory::new();
        memory.blocked = true;
        assert_eq!(Keeper::open(memory, &starter()).1, Opened::Trouble(Trouble::Blocked));
    }

    #[test]
    fn a_board_cleared_from_outside_is_saved_again() {
        let memory = Memory::new();
        let mut w = Window::open(&memory, 1);
        w.write("One");
        w.save();
        memory.kept.borrow_mut().clear();
        w.save();
        assert_eq!(Window::open(&memory, 2).titles(), ["One"]);
    }
}
