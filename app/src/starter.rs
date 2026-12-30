//! What a first visit shows: a few things to try on.

use std::rc::Rc;

use bengkel_model::{Desk, Ids, Item, Task, What};

pub fn starter() -> Desk {
    // The same names everywhere, so two first windows don't end up with everything twice.
    let mut ids = Ids::new(0);
    let mut note = Item::note(ids.next(), [0.0, 0.0]);
    note.set_title("Welcome to your board");
    note.set_text(
        "Put anything anywhere. Scroll or pinch to zoom. Hold the right mouse button to move around, or use one finger.\n\n\
         Press something once to pick it up, and once more to write in it.\n\n\
         It’s all saved as you go.",
    );
    let mut list = Item::list(ids.next(), [368.0, 0.0]);
    list.set_title("Try these");
    let tasks = ["Tick this off", "Pick up a card and drag it", "Add a card of your own"];
    list.what = What::List {
        title: "Try these".into(),
        tasks: tasks.map(|t| Task { id: ids.next(), text: t.into(), done: false }).into(),
    };
    let mut card = |at, title: &str, text: &str, label: &str| Item {
        what: What::Card { title: title.into(), text: text.into(), label: label.into() },
        ..Item::card(ids.next(), at)
    };
    let week = card([736.0, 0.0], "Plan the week", "What has to be done by Friday?", "To do");
    let idea = card([736.0, 164.0], "A new idea", "Write it down before it’s gone.", "Idea");
    Desk { items: [note, list, week, idea].map(Rc::new).into(), ..Desk::default() }
}
