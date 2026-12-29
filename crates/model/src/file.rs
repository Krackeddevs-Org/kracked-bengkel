//! A board as text: what is saved on the device and what a downloaded copy holds.

use std::rc::Rc;

use serde::{Deserialize, Serialize};

use crate::{Desk, Id, Ids, Item, merge::all_different};

const FAMILY: &str = "kracked-bengkel.board/";
/// Raise the number when an older app could no longer read what this one writes.
const VERSION: u32 = 1;
pub const FORMAT: &str = "kracked-bengkel.board/1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unreadable {
    /// Something else altogether.
    NotABoard,
    /// Written by a newer version of the app: never write over it.
    Newer,
    Damaged,
}

#[derive(Serialize)]
struct Written<'a> {
    format: &'a str,
    #[serde(skip_serializing_if = "<[Id]>::is_empty")]
    saves: &'a [Id],
    items: &'a [Rc<Item>],
}

#[derive(Deserialize)]
struct Head {
    format: String,
}

#[derive(Deserialize)]
struct Content {
    #[serde(default)]
    saves: Vec<Id>,
    items: Vec<Item>,
}

pub fn write(desk: &Desk) -> String {
    write_save(desk, &[])
}

pub fn read(text: &str) -> Result<Desk, Unreadable> {
    read_save(text).map(|(desk, _)| desk)
}

/// A board together with the names of the saves it grew from, the newest last.
pub(crate) fn write_save(desk: &Desk, saves: &[Id]) -> String {
    serde_json::to_string(&Written { format: FORMAT, saves, items: &desk.items })
        .expect("a board is made of text and plain numbers")
}

pub(crate) fn read_save(text: &str) -> Result<(Desk, Vec<Id>), Unreadable> {
    let head: Head = serde_json::from_str(text).map_err(|e| {
        // Cut off or scrambled, but it did begin as one of ours.
        if !e.is_data() && text.contains(FAMILY) { Unreadable::Damaged } else { Unreadable::NotABoard }
    })?;
    let version = head.format.strip_prefix(FAMILY).ok_or(Unreadable::NotABoard)?;
    match version.parse::<u32>() {
        Ok(v) if v > VERSION => return Err(Unreadable::Newer),
        Ok(1) => {}
        _ => return Err(Unreadable::Damaged),
    }
    let content: Content = serde_json::from_str(text).map_err(|_| Unreadable::Damaged)?;
    let mut items = content.items;
    items.iter_mut().for_each(Item::tidy);
    name_once(items.iter_mut().map(|i| &mut i.id));
    for tasks in items.iter_mut().filter_map(Item::tasks_mut) {
        name_once(tasks.iter_mut().map(|t| &mut t.id));
    }
    Ok((Desk { items: items.into_iter().map(Rc::new).collect() }, content.saves))
}

/// A file edited by hand can hold one thing twice; both get to stay, under their own names.
fn name_once<'a>(ids: impl Iterator<Item = &'a mut Id>) {
    let mut ids: Vec<&mut Id> = ids.collect();
    if all_different(ids.iter().map(|id| **id)) {
        return;
    }
    let mut seen = std::collections::HashSet::new();
    for id in &mut ids {
        let mut more = Ids::new(id.0);
        while !seen.insert(**id) {
            **id = more.next();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Task;

    fn desk() -> Desk {
        let mut ids = Ids::new(5);
        let mut card = Item::card(ids.next(), [-12.0, 40.0]);
        card.set_title("Plan \"it\"\n");
        let mut list = Item::list(ids.next(), [300.0, 0.0]);
        list.tasks_mut().unwrap().push(Task { id: ids.next(), text: "Beli kopi ☕".into(), done: true });
        let mut note = Item::note(ids.next(), [0.0, 0.0]);
        note.set_text("Selamat datang\n\n你好");
        Desk { items: [card, list, note].map(Rc::new).into() }
    }

    #[test]
    fn what_is_written_reads_back_the_same() {
        let text = write(&desk());
        assert!(text.starts_with("{\"format\":\"kracked-bengkel.board/1\""));
        assert_eq!(read(&text), Ok(desk()));
        assert_eq!(read(&write(&Desk::default())), Ok(Desk::default()));
    }

    /// Boards people saved with the first version have to open for good: never change this text.
    #[test]
    fn a_board_from_the_first_version_opens() {
        let text = r#"{"format":"kracked-bengkel.board/1","items":[
            {"id":"000000000000000a","at":[10.0,-20.0],"size":[240.0,136.0],"card":{"title":"Plan","text":"Soon","label":"Idea"}},
            {"id":"000000000000000b","at":[300,0],"size":[340,336],"note":{"title":"","text":"Hello"}},
            {"id":"000000000000000c","at":[700,0],"size":[340,336],"list":{"title":"This week","tasks":[
                {"id":"000000000000000d","text":"Book the hall","done":true},{"id":"000000000000000e","text":"Food"}]}}]}"#;
        let desk = read(text).unwrap();
        assert_eq!(desk.items.len(), 3);
        assert_eq!(desk.items[0].title(), "Plan");
        assert_eq!(desk.items[1].text(), Some("Hello"));
        let tasks = desk.items[2].tasks();
        assert_eq!((tasks[0].done, tasks[1].done), (true, false));
    }

    #[test]
    fn anything_else_is_told_apart() {
        let text = write(&desk());
        assert_eq!(read(""), Err(Unreadable::NotABoard));
        assert_eq!(read("hello"), Err(Unreadable::NotABoard));
        assert_eq!(read(r#"{"format":"bengkel.workspace/4","pages":{}}"#), Err(Unreadable::NotABoard));
        assert_eq!(read(&text.replace("board/1", "board/2")), Err(Unreadable::Newer));
        assert_eq!(read(&text.replace("board/1", "board/x")), Err(Unreadable::Damaged));
        assert_eq!(read(&text.replace("\"items\"", "\"itemz\"")), Err(Unreadable::Damaged));
        for cut in (1..text.len()).filter(|i| text.is_char_boundary(*i)) {
            assert!(read(&text[..cut]).is_err(), "{cut}");
        }
        assert_eq!(read(&text[..text.len() / 2]), Err(Unreadable::Damaged));
    }

    #[test]
    fn the_same_name_twice_becomes_two_names() {
        let mut twice = desk();
        twice.items.push(twice.items[0].clone());
        let back = read(&write(&twice)).unwrap();
        assert_eq!(back.items.len(), 4);
        assert!(all_different(back.items.iter().map(|i| i.id)));
    }
}
