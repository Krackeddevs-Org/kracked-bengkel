//! A board being worked on: every change goes through here, so every change can be undone.

use std::rc::Rc;

use crate::{Clash, Desk, End, Id, Ids, Item, Page, Record, Table, What, merge};

/// How many steps can be undone.
const STEPS: usize = 200;

/// What a run of changes is about. Changes in a row about the same thing are undone at once: a
/// sentence rather than a letter, a move with the arrow keys rather than one press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topic {
    Title(Id),
    Text(Id),
    Task(Id),
    Place(Id),
    Size(Id),
    /// A record's field.
    Cell(Id, Id),
    /// One of the smaller fields of a widget.
    Part(Id, u8),
    /// Several things at once: what happens to them together.
    Many,
    /// What one sweep of the eraser takes away.
    Wipe,
}

struct Step {
    before: Desk,
    after: Desk,
    topic: Option<Topic>,
}

pub struct Board {
    desk: Desk,
    pub ids: Ids,
    past: Vec<Step>,
    undone: Vec<Step>,
}

impl Board {
    pub fn new(desk: Desk, ids: Ids) -> Self {
        Board { desk, ids, past: Vec::new(), undone: Vec::new() }
    }

    pub fn desk(&self) -> &Desk {
        &self.desk
    }

    pub fn get(&self, id: Id) -> Option<&Rc<Item>> {
        self.desk.get(id)
    }

    /// Makes one change, undone in one step; false when it changed nothing.
    pub fn change(&mut self, topic: Option<Topic>, f: impl FnOnce(&mut Desk, &mut Ids)) -> bool {
        let before = self.desk.clone();
        f(&mut self.desk, &mut self.ids);
        if self.desk == before {
            return false;
        }
        self.undone.clear();
        match self.past.last_mut() {
            Some(last) if topic.is_some() && last.topic == topic => last.after = self.desk.clone(),
            _ => {
                if self.past.len() == STEPS {
                    self.past.remove(0);
                }
                self.past.push(Step { before, after: self.desk.clone(), topic });
            }
        }
        true
    }

    pub fn update(&mut self, id: Id, topic: Option<Topic>, f: impl FnOnce(&mut Item)) -> bool {
        self.change(topic, |desk, _| {
            if let Some(item) = desk.items.iter_mut().find(|i| i.id == id) {
                let item = Rc::make_mut(item);
                f(item);
                item.tidy();
            }
        })
    }

    pub fn update_page(&mut self, id: Id, topic: Option<Topic>, f: impl FnOnce(&mut Page)) -> bool {
        self.change(topic, |desk, _| {
            if let Some(page) = desk.pages.iter_mut().find(|p| p.id == id) {
                f(Rc::make_mut(page));
            }
        })
    }

    pub fn update_table(&mut self, id: Id, topic: Option<Topic>, f: impl FnOnce(&mut Table, &mut Ids)) -> bool {
        self.change(topic, |desk, ids| {
            if let Some(table) = desk.tables.iter_mut().find(|t| t.id == id) {
                let table = Rc::make_mut(table);
                f(table, ids);
                table.tidy();
            }
        })
    }

    pub fn update_record(&mut self, table: Id, id: Id, topic: Option<Topic>, f: impl FnOnce(&mut Record)) -> bool {
        self.update_table(table, topic, |table, _| {
            if let Some(record) = table.records.iter_mut().find(|r| r.id == id) {
                f(Rc::make_mut(record));
            }
        })
    }

    pub fn add(&mut self, make: impl FnOnce(Id) -> Item) -> Id {
        let id = self.ids.next();
        self.change(None, |desk, _| {
            let mut item = make(id);
            item.tidy();
            desk.items.push(Rc::new(item));
        });
        id
    }

    /// A second one in the closest free place.
    pub fn copy(&mut self, id: Id) -> Option<Id> {
        let mut item = Item::clone(self.get(id)?);
        item.line_ids().into_iter().for_each(|line| *line = self.ids.next());
        let [x, y, w, h] = item.rect();
        item.at = self.desk.free_place(item.size, [x + w / 2.0, y + h / 2.0]);
        Some(self.add(|id| Item { id, ..item }))
    }

    pub fn remove(&mut self, id: Id) -> bool {
        self.remove_all(&[id], None)
    }

    /// Arrows that led to them stay, with loose ends.
    pub fn remove_all(&mut self, ids: &[Id], topic: Option<Topic>) -> bool {
        self.change(topic, |desk, _| {
            desk.loosen(ids);
            desk.items.retain(|i| !ids.contains(&i.id));
        })
    }

    pub fn update_all(&mut self, ids: &[Id], topic: Option<Topic>, f: impl Fn(&mut Item)) -> bool {
        self.change(topic, |desk, _| {
            for item in desk.items.iter_mut().filter(|i| ids.contains(&i.id)) {
                let item = Rc::make_mut(item);
                f(item);
                item.tidy();
            }
        })
    }

    /// Moves them together, and puts them on top of the pile in the order they had.
    pub fn shift(&mut self, ids: &[Id], by: [f32; 2], topic: Option<Topic>) -> bool {
        if by == [0.0; 2] {
            return false;
        }
        self.change(topic, |desk, _| {
            for item in desk.items.iter_mut().filter(|i| ids.contains(&i.id)) {
                let item = Rc::make_mut(item);
                item.shift(by);
                item.tidy();
            }
            pile(desk, ids, true);
        })
    }

    /// Moves each of these by its own way, in one step and without changing what lies on what.
    pub fn shift_each(&mut self, all: &[(Id, [f32; 2])]) -> bool {
        self.change(None, |desk, _| {
            for item in &mut desk.items {
                let Some((_, by)) = all.iter().find(|(id, _)| *id == item.id) else { continue };
                let item = Rc::make_mut(item);
                item.shift(*by);
                item.tidy();
            }
        })
    }

    /// On top of everything else, or beneath it.
    pub fn pile(&mut self, ids: &[Id], top: bool) -> bool {
        self.change(None, |desk, _| pile(desk, ids, top))
    }

    /// The same again, a little to the side. Arrows between them join the copies.
    pub fn copy_all(&mut self, ids: &[Id], aside: [f32; 2]) -> Vec<Id> {
        let names: Vec<(Id, Id)> = self.desk.items.iter().filter(|i| ids.contains(&i.id)).map(|i| i.id)
            .map(|id| (id, self.ids.next())).collect();
        let copy = |id: Id| names.iter().find(|(old, _)| *old == id).map(|(_, new)| *new);
        self.change(None, |desk, ids| {
            let mut more: Vec<Item> = Vec::new();
            for item in &desk.items {
                let Some(id) = copy(item.id) else { continue };
                let mut new = Item { id, ..Item::clone(item) };
                new.line_ids().into_iter().for_each(|line| *line = ids.next());
                if let (Some(line), What::Arrow { from, to, .. }) = (desk.arrow(item), &mut new.what) {
                    for (end, at) in [(from, line[0]), (to, line[line.len() - 1])] {
                        *end = match end.on.and_then(copy) {
                            Some(on) => End { on: Some(on), ..*end },
                            None => End::loose(at),
                        };
                    }
                }
                new.shift(aside);
                new.tidy();
                more.push(new);
            }
            desk.items.extend(more.into_iter().map(Rc::new));
        });
        names.into_iter().map(|(_, new)| new).collect()
    }

    /// Moves it, and puts it on top of the pile.
    pub fn place(&mut self, id: Id, at: [f32; 2], topic: Option<Topic>) -> bool {
        self.change(topic, |desk, _| {
            let Some(i) = desk.items.iter().position(|i| i.id == id) else { return };
            let mut item = desk.items.remove(i);
            Rc::make_mut(&mut item).at = at;
            Rc::make_mut(&mut item).tidy();
            desk.items.push(item);
        })
    }

    /// Ends a run of changes: the next one is a step of its own.
    pub fn settle(&mut self) {
        if let Some(last) = self.past.last_mut() {
            last.topic = None;
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    /// Takes back the last change, but not what another window did since.
    pub fn undo(&mut self) -> bool {
        let Some(mut step) = self.past.pop() else { return false };
        self.desk = merge(&step.after, &step.before, &self.desk, Clash::KeepMine, &mut self.ids);
        step.topic = None;
        self.undone.push(step);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(step) = self.undone.pop() else { return false };
        self.desk = merge(&step.before, &step.after, &self.desk, Clash::KeepMine, &mut self.ids);
        self.past.push(step);
        true
    }

    /// Shows what came from another window. That isn't a step to undo here.
    pub fn take(&mut self, desk: Desk) {
        self.desk = desk;
        self.settle();
    }
}

fn pile(desk: &mut Desk, ids: &[Id], top: bool) {
    let (mut these, mut rest): (Vec<_>, Vec<_>) = std::mem::take(&mut desk.items).into_iter().partition(|i| ids.contains(&i.id));
    if top {
        rest.append(&mut these);
        desk.items = rest;
    } else {
        these.append(&mut rest);
        desk.items = these;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board() -> Board {
        Board::new(Desk::default(), Ids::new(11))
    }

    fn titles(b: &Board) -> Vec<&str> {
        b.desk().items.iter().map(|i| i.title()).collect()
    }

    fn type_title(b: &mut Board, id: Id, words: &str) {
        for end in 1..=words.len() {
            b.update(id, Some(Topic::Title(id)), |i| i.set_title(&words[..end]));
        }
    }

    #[test]
    fn typing_is_undone_word_run_by_word_run() {
        let mut b = board();
        let id = b.add(|id| Item::card(id, [0.0; 2]));
        type_title(&mut b, id, "Plan");
        b.settle();
        type_title(&mut b, id, "Plan it");
        assert_eq!(titles(&b), ["Plan it"]);
        assert!(b.undo());
        assert_eq!(titles(&b), ["Plan"]);
        assert!(b.undo() && b.undo());
        assert_eq!((titles(&b).len(), b.can_undo(), b.undo()), (0, false, false));
        assert!(b.redo() && b.redo() && b.redo() && !b.redo());
        assert_eq!(titles(&b), ["Plan it"]);
    }

    #[test]
    fn a_change_that_changes_nothing_is_no_step() {
        let mut b = board();
        let id = b.add(|id| Item::card(id, [0.0; 2]));
        b.undo();
        b.redo();
        assert!(!b.update(id, None, |i| i.set_title("")));
        assert!(!b.place(id, [0.2, 0.0], None));
        b.undo();
        assert!(!b.can_undo());
    }

    #[test]
    fn removed_things_come_back_where_they_were() {
        let mut b = board();
        let ids: Vec<Id> = (0..3).map(|i| b.add(|id| Item::card(id, [i as f32 * 300.0, 0.0]))).collect();
        b.remove(ids[1]);
        assert_eq!(b.desk().items.len(), 2);
        b.undo();
        assert_eq!(b.desk().items.iter().map(|i| i.id).collect::<Vec<_>>(), ids);
    }

    #[test]
    fn undo_leaves_what_another_window_did_alone() {
        let mut b = board();
        let id = b.add(|id| Item::card(id, [0.0; 2]));
        b.place(id, [500.0, 0.0], None);
        let mut theirs = b.desk().clone();
        Rc::make_mut(&mut theirs.items[0]).set_title("From the other window");
        theirs.items.push(Rc::new(Item::note(Id(99), [0.0; 2])));
        b.take(theirs);
        b.undo();
        assert_eq!(b.desk().items.len(), 2);
        assert_eq!((b.desk().items[0].at, b.desk().items[0].title()), ([0.0; 2], "From the other window"));
    }

    #[test]
    fn a_copy_is_its_own_thing() {
        let mut b = board();
        let id = b.add(|id| Item::list(id, [0.0; 2]));
        let task = crate::Task { id: b.ids.next(), text: "Hall".into(), done: false };
        b.update(id, None, |i| i.tasks_mut().unwrap().push(task));
        let copy = b.copy(id).unwrap();
        b.update(copy, None, |i| i.tasks_mut().unwrap()[0].done = true);
        assert_ne!(b.get(id).unwrap().tasks()[0].id, b.get(copy).unwrap().tasks()[0].id);
        assert!(!b.get(id).unwrap().tasks()[0].done);
    }

    #[test]
    fn long_work_keeps_the_last_steps() {
        let mut b = board();
        for i in 0..STEPS + 50 {
            b.add(|id| Item::card(id, [i as f32, 0.0]));
        }
        while b.undo() {}
        assert_eq!(b.desk().items.len(), 50);
    }

    /// Two cards, an arrow between them, and a frame around the first.
    fn drawn() -> (Board, [Id; 4]) {
        let mut b = board();
        let one = b.add(|id| Item::card(id, [0.0; 2]));
        let two = b.add(|id| Item::card(id, [900.0, 0.0]));
        let arrow = b.add(|id| Item::arrow(id, End::fixed(one, [0.0; 2]), End::fixed(two, [0.0; 2])));
        let frame = b.add(|id| Item { size: [400.0, 300.0], ..Item::frame(id, [-20.0; 2]) });
        (b, [one, two, arrow, frame])
    }

    #[test]
    fn several_things_move_go_and_come_back_together() {
        let (mut b, [one, two, arrow, frame]) = drawn();
        let within = b.desk().within(b.get(frame).unwrap());
        assert_eq!(within, [one]);
        assert!(b.shift(&[one, frame], [50.0, 7.0], None));
        assert_eq!((b.get(one).unwrap().at, b.get(two).unwrap().at), ([50.0, 7.0], [900.0, 0.0]));
        let line = b.desk().arrow(b.get(arrow).unwrap()).unwrap();
        assert_eq!(line[0], [50.0 + 240.0 + 6.0, 7.0 + 68.0]);
        assert_eq!(b.desk().items.iter().map(|i| i.id).collect::<Vec<_>>(), [two, arrow, one, frame]);
        assert!(b.pile(&[frame], false));
        assert_eq!(b.desk().items[0].id, frame);
        let before = b.desk().clone();
        assert!(b.remove_all(&[one, frame], None));
        assert_eq!(b.desk().arrow(b.get(arrow).unwrap()).unwrap()[0], line[0]);
        assert!(b.undo());
        assert_eq!(b.desk().arrow(b.get(arrow).unwrap()).unwrap(), before.arrow(b.get(arrow).unwrap()).unwrap());
        assert!(!b.shift(&[one], [0.0; 2], None));
    }

    #[test]
    fn copies_of_several_things_keep_the_arrows_between_them() {
        let (mut b, [one, two, arrow, _]) = drawn();
        let copies = b.copy_all(&[one, two, arrow], [28.0; 2]);
        assert_eq!((copies.len(), b.desk().items.len()), (3, 7));
        let What::Arrow { from, to, .. } = &b.get(copies[2]).unwrap().what else { panic!() };
        assert_eq!((from.on, to.on), (Some(copies[0]), Some(copies[1])));
        // An arrow alone would lie exactly on the first.
        let alone = b.copy_all(&[arrow], [28.0; 2])[0];
        let What::Arrow { from, to, .. } = &b.get(alone).unwrap().what else { panic!() };
        assert!(from.on.is_none() && to.on.is_none());
        assert_eq!(from.at, [246 + 28, 68 + 28]);
        assert!(b.undo() && b.undo());
        assert_eq!(b.desk().items.len(), 4);
    }
}
