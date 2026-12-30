//! Databases: records, views, fields, and what opens beside them.

use std::rc::Rc;

use bengkel_model::{Day, Kind, Layout, NAME, Op, Preset, Record, Table};

use super::*;
use crate::places::{At, Side};
use crate::tables::Slot;

impl Screen {
    fn table(&self) -> &Rc<Table> {
        &self.state().look.sheet.as_ref().expect("a database").table
    }

    fn field(&self, name: &str) -> Id {
        self.table().fields.iter().find(|f| f.name == name).unwrap_or_else(|| panic!("no field “{name}”")).id
    }

    fn record(&self, name: &str) -> &Rc<Record> {
        self.table().records.iter().find(|r| r.name() == name).unwrap_or_else(|| panic!("no record “{name}”"))
    }

    /// The names of the records shown, in order.
    fn names(&self) -> Vec<String> {
        let sheet = self.state().look.sheet.as_ref().expect("a database");
        sheet.shown.iter().map(|i| sheet.table.records[*i].name().to_string()).collect()
    }

    fn view(&mut self, layout: Layout) {
        let id = self.table().views.iter().find(|v| v.layout == layout).expect("such a view").id;
        self.click(&format!("view-{id}"));
    }

    /// Adds a record with these cells, by field.
    fn add(&mut self, name: &str, cells: &[(&str, &str)]) -> Id {
        let table = self.table().id;
        let mut all: std::collections::BTreeMap<Id, String> = cells.iter().map(|(f, w)| (self.field(f), w.to_string())).collect();
        all.insert(NAME, name.into());
        self.act(|s, tx| {
            s.board.update_table(table, None, |t, ids| t.records.push(Record { id: ids.next(), cells: all }.into()));
            s.changed(tx);
        });
        self.record(name).id
    }
}

fn projects(size: (f32, f32)) -> Screen {
    let mut s = Screen::first(size);
    s.act(|s, tx| s.add_table(Preset::Projects, tx));
    s
}

#[test]
fn a_database_is_made_from_the_list_and_gets_a_record() {
    let mut s = Screen::first(LAPTOP);
    s.click("list-button");
    s.click("first-table");
    assert_eq!(s.table().name, "Projects");
    s.click("add-record");
    let cell = |s: &Screen, f: &str| Slot::Cell(s.field(f)).key();
    assert_eq!(s.focus(), Slot::Cell(NAME).key());
    s.write("Paint the door");
    s.click(&format!("choose-{}-1", s.field("Status")));
    s.click(&cell(&s, "Who"));
    s.write("Mira");
    s.key(Key::Escape);
    assert_eq!(s.state().here.side, None);
    let r = s.record("Paint the door").clone();
    assert_eq!((r.get(s.field("Status")), r.get(s.field("Who"))), ("Doing", "Mira"));
    assert_eq!(s.focus(), format!("record-{}", r.id));
    s.wait(1.0);
    assert_eq!(kept().unwrap().tables[0].records[0], r);
    // The chosen one pressed again is chosen no more.
    s.key(Key::Enter);
    s.click(&format!("choose-{}-1", s.field("Status")));
    assert_eq!(s.record("Paint the door").get(s.field("Status")), "");
}

#[test]
fn a_record_nothing_was_written_in_goes_away() {
    let mut s = projects(LAPTOP);
    s.click("add-record");
    s.click("side-done");
    assert!(s.table().records.is_empty() && s.shows("no-records"));
    // What the view asks for is filled in, and doesn't count as written.
    let status = s.field("Status");
    s.act(|s, tx| {
        s.add_filter(tx);
        s.set_filter_value(0, "Doing", tx);
    });
    s.click("add-record");
    assert_eq!(s.table().records[0].get(status), "Doing");
    s.go_board();
    assert!(s.state().board.desk().tables[0].records.is_empty());
}

impl Screen {
    fn go_board(&mut self) {
        self.act(|s, tx| s.go_to(At::Board, tx));
    }
}

#[test]
fn half_a_number_isnt_kept_and_goes_back_to_what_was() {
    let mut s = projects(LAPTOP);
    s.act(|s, tx| s.beside(Some(Side::Fields), tx));
    s.act(|s, tx| s.add_field(tx));
    let id = s.table().fields.last().unwrap().id;
    s.write("Cost");
    assert_eq!(s.field("Cost"), id);
    s.act(|s, tx| s.change_fields(|t| t.set_kind(id, Kind::Number), tx));
    let r = s.add("Door", &[("Cost", "12")]);
    s.act(|s, tx| s.open_record(r, Some(id), tx));
    s.key(Key::End);
    s.write(".5");
    assert_eq!(s.record("Door").get(id), "12.5");
    s.write("x");
    assert_eq!(s.record("Door").get(id), "12.5");
    assert!(s.state().is_wrong(Slot::Cell(id)));
    s.click(&Slot::Cell(NAME).key());
    assert!(!s.state().is_wrong(Slot::Cell(id)));
    assert_eq!(s.state().lines[&Slot::Cell(id)].edit.text, "12.5");
}

#[test]
fn a_view_sorts_filters_and_searches() {
    let mut s = projects(LAPTOP);
    s.add("Door", &[("Status", "Doing"), ("Due", "2027-01-05"), ("Who", "Mira")]);
    s.add("Roof", &[("Status", "To do"), ("Due", "2026-12-31")]);
    s.add("Wall", &[("Status", "Doing")]);
    assert_eq!(s.names(), ["Door", "Roof", "Wall"]);
    let head = format!("head-{}", s.field("Due"));
    s.click(&head);
    assert_eq!(s.names(), ["Roof", "Door", "Wall"]);
    s.click(&head);
    assert_eq!(s.names()[0], "Door");
    s.click(&head);
    assert_eq!(s.names(), ["Door", "Roof", "Wall"]);
    s.click("this-view");
    assert_eq!(s.state().here.side, Some(Side::View));
    s.click("add-filter");
    // A condition without a value yet hides nothing.
    assert_eq!(s.names().len(), 3);
    s.act(|s, tx| s.set_filter_value(0, "Doing", tx));
    assert_eq!(s.names(), ["Door", "Wall"]);
    s.click("filter-0-remove");
    s.act(|s, tx| {
        s.add_filter(tx);
        let who = s.look.sheet.as_ref().unwrap().table.fields.iter().find(|f| f.name == "Who").unwrap().id;
        s.set_filter_field(0, who, tx);
        s.set_filter_op(0, Op::Empty, tx);
    });
    assert_eq!(s.names(), ["Roof", "Wall"]);
    s.click("this-view");
    s.click("search");
    s.write("roo");
    assert_eq!(s.names(), ["Roof"]);
}

#[test]
fn a_mouse_drags_a_record_to_another_column() {
    let mut s = projects(LAPTOP);
    let door = s.add("Door", &[("Status", "To do")]);
    s.add("Roof", &[("Status", "Doing")]);
    s.view(Layout::Board);
    // Every record has a status, so there is no column for those without.
    assert!(!s.shows("column-0") && s.shows("column-1"));
    let (from, to) = (s.0.find(&format!("record-{door}")).unwrap(), s.0.find("column-3").unwrap());
    s.drag(from, (to.0 - from.0, 0.0));
    assert_eq!(s.record("Door").get(s.field("Status")), "Done");
    assert_eq!(s.state().over, None);
    s.ctrl('z', false);
    assert_eq!(s.record("Door").get(s.field("Status")), "To do");
    // Something added in a column begins there.
    s.click("add-to-2");
    assert_eq!(s.table().records[2].get(s.field("Status")), "Doing");
}

#[test]
fn a_calendar_shows_a_day_and_adds_to_it() {
    let mut s = projects(LAPTOP);
    let door = s.add("Door", &[("Due", "2026-12-24")]);
    s.view(Layout::Calendar);
    assert!(s.shows(&format!("on-{door}")));
    s.click("month-after");
    assert!(!s.shows(&format!("on-{door}")));
    s.click("month-today");
    assert_eq!(s.state().day, Day::new(2026, 12, 30));
    // Beside the record lying on it, which would open.
    let (x, y) = s.0.find("day-24").unwrap();
    s.drag((x, y - 38.0), (0.0, 0.0));
    assert!(s.shows(&format!("day-record-{door}")));
    // It opened below the month and came into view, above the bar.
    let (_, y) = s.0.find("add-on-day").unwrap();
    assert!((80.0..690.0).contains(&y), "{y}");
    s.click("add-on-day");
    s.write("Paint");
    assert_eq!(s.record("Paint").get(s.field("Due")), "2026-12-24");
    s.click("side-done");
    s.click(&format!("on-{door}"));
    assert_eq!(s.state().here.side, Some(Side::Record(door)));
}

#[test]
fn a_view_without_the_field_it_needs_says_so() {
    let mut s = Screen::first(LAPTOP);
    s.act(|s, tx| s.add_table(Preset::Blank, tx));
    // Its name is ready to be written over.
    s.write("Books");
    assert_eq!(s.table().name, "Books");
    s.act(|s, tx| s.add_view(Layout::Calendar, tx));
    assert!(s.shows("no-field"));
    s.click("missing-field");
    assert_eq!(s.state().here.side, Some(Side::Fields));
}

#[test]
fn fields_change_and_what_they_held_comes_along() {
    let mut s = projects(LAPTOP);
    s.add("Door", &[("Status", "Doing"), ("Who", "Mira")]);
    let status = s.field("Status");
    s.act(|s, tx| s.beside(Some(Side::Fields), tx));
    s.click(&Slot::Choice(status, 1).key());
    s.key(Key::End);
    s.write(" now");
    // Not before the name is whole.
    assert_eq!(s.record("Door").get(status), "Doing");
    s.key(Key::Enter);
    assert_eq!(s.record("Door").get(status), "Doing now");
    s.click(&Slot::NewChoice(status).key());
    s.write("Later");
    s.key(Key::Enter);
    assert_eq!(s.focus(), Slot::NewChoice(status).key());
    assert_eq!(s.table().field(status).unwrap().options, ["To do", "Doing now", "Done", "Later"]);
    s.write("Never");
    s.key(Key::Enter);
    assert_eq!(s.table().field(status).unwrap().options, ["To do", "Doing now", "Done", "Later", "Never"]);
    let who = s.field("Who");
    s.act(|s, tx| s.remove_field(who, tx));
    assert!(s.table().field(who).is_none());
    s.click("told-undo");
    assert_eq!(s.record("Door").get(who), "Mira");
}

#[test]
fn what_another_window_removes_closes_here() {
    let mut s = projects(LAPTOP);
    let door = s.add("Door", &[]);
    s.act(|s, tx| s.open_record(door, None, tx));
    let mut theirs = s.state().board.desk().clone();
    Rc::make_mut(&mut theirs.tables[0]).records.clear();
    s.act(|s, tx| {
        s.board.take(theirs.clone());
        s.changed(tx);
    });
    assert_eq!(s.state().here.side, None);
    theirs.tables.clear();
    s.act(|s, tx| {
        s.board.take(theirs);
        s.changed(tx);
    });
    assert_eq!(s.state().here.at, At::Board);
}

#[test]
fn on_a_phone_a_record_has_the_screen() {
    let mut s = projects(PHONE);
    let door = s.add("Door", &[]);
    s.click(&format!("record-{door}"));
    assert!(s.shows("side-record") && !s.shows("table") && !s.shows("table-tools"));
    s.click("side-done");
    assert!(s.shows("table") && s.shows("table-tools"));
}

#[test]
fn ten_thousand_records_only_draw_what_is_in_view() {
    let mut s = projects(LAPTOP);
    let (table, status) = (s.table().id, s.field("Status"));
    s.act(|s, tx| {
        s.board.update_table(table, None, |t, ids| {
            t.records.extend((0..10_000).map(|i| {
                let cells = [(NAME, format!("Record {i}")), (status, ["To do", "Doing", "Done"][i % 3].into())];
                Rc::new(Record { id: ids.next(), cells: cells.into() })
            }));
        });
        s.changed(tx);
    });
    let drawn = |s: &Screen| s.0.elements().iter().filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("record-"))).count();
    assert!((10..80).contains(&drawn(&s)), "{}", drawn(&s));
    // Down and Up go from one to the next.
    let ids: Vec<Id> = s.table().records.iter().take(3).map(|r| r.id).collect();
    s.act(|_, tx| tx.focus(format!("record-{}", ids[0]), true));
    s.key(Key::Down);
    s.key(Key::Down);
    assert_eq!(s.focus(), format!("record-{}", ids[2]));
    s.view(Layout::Board);
    assert!((10..150).contains(&drawn(&s)), "{}", drawn(&s));
}

#[test]
fn a_view_downloads_for_a_spreadsheet() {
    let mut s = projects(LAPTOP);
    s.add("Door, front", &[("Status", "Doing")]);
    FILES.take();
    s.act(|s, _| s.download_view());
    let files = FILES.take();
    assert_eq!(files[0].0, "projects.csv");
    assert!(files[0].1.contains("\"Door, front\",\"Doing\""), "{}", files[0].1);
}

#[test]
fn a_record_has_the_whole_height_while_a_keyboard_is_up() {
    let mut s = projects(PHONE);
    let id = s.add("Hall", &[]);
    let table = s.table().id;
    s.act(|s, tx| s.beside(Some(Side::Record(id)), tx));
    s.wait(0.5);
    assert!(s.shows("brand") && s.state().here.at == At::Table(table));
    for height in [300.0, 371.0, 471.0] {
        keyboard(&mut s, height);
        assert!(!s.shows("brand"), "at {height}");
        let [_, y, _, h] = seen(&s, "side-done");
        assert!(y >= 0.0 && y + h <= height, "at {height}: Done from {y}");
    }
    keyboard(&mut s, PHONE.1);
    s.click("side-done");
    assert!(s.shows("brand") && s.state().here.side.is_none());
}
