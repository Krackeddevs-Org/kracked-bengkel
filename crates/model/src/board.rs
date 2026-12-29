//! A board being worked on: every change goes through here, so every change can be undone.

use std::rc::Rc;

use crate::{Clash, Desk, Id, Ids, Item, merge};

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
        for task in item.tasks_mut().into_iter().flatten() {
            task.id = self.ids.next();
        }
        let [x, y, w, h] = item.rect();
        item.at = self.desk.free_place(item.size, [x + w / 2.0, y + h / 2.0]);
        Some(self.add(|id| Item { id, ..item }))
    }

    pub fn remove(&mut self, id: Id) -> bool {
        self.change(None, |desk, _| desk.items.retain(|i| i.id != id))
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
}
