//! Databases: which records are shown and in what order, and every change to one.

use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use bengkel_model::{
    Day, Desk, Field, Filter, Id, Kind, Layout, NAME, Op, Preset, Record, Sort, Table, Topic, View, YES, month_away,
};
use rune::{TextEdit, Tx};
use rune_kit::{DateFieldState, DateValue};

use crate::device;
use crate::places::{At, Here, Side};
use crate::state::{State, field, refresh};
use crate::widgets::row_key;

/// The database being shown.
pub struct Sheet {
    pub table: Rc<Table>,
    pub view: Id,
    search: String,
    /// Its records' places in the table, in the order of the view.
    pub shown: Vec<usize>,
    /// For a board: its columns.
    pub columns: Vec<(String, Vec<usize>)>,
    /// For a calendar: the records of each day.
    pub days: BTreeMap<Day, Vec<usize>>,
    /// Another number whenever other records are shown, or in another order.
    pub turn: u64,
}

impl Sheet {
    pub fn view(&self) -> &View {
        self.table.view(self.view).unwrap_or(&self.table.views[0])
    }

    pub fn record(&self, place: usize) -> Option<&Rc<Record>> {
        self.shown.get(place).map(|i| &self.table.records[*i])
    }
}

/// The text fields of a database and of what is open beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    Search,
    TableName,
    ViewName,
    /// A field of the open record.
    Cell(Id),
    /// The value of a condition.
    Filter(usize),
    FieldName(Id),
    /// One of the things to choose from.
    Choice(Id, usize),
    NewChoice(Id),
}

impl Slot {
    pub fn key(self) -> String {
        match self {
            Slot::Search => "search".into(),
            Slot::TableName => "table-name".into(),
            Slot::ViewName => "view-name".into(),
            Slot::Cell(id) => format!("cell-{id}"),
            Slot::Filter(i) => format!("filter-{i}-value"),
            Slot::FieldName(id) => format!("field-{id}-name"),
            Slot::Choice(id, i) => format!("choice-{id}-{i}"),
            Slot::NewChoice(id) => format!("new-choice-{id}"),
        }
    }
}

/// A text field, and what the board said when the two last agreed. In between, a half-written number
/// can stand in the field without being kept.
pub struct Line {
    pub edit: TextEdit,
    known: String,
}

impl Line {
    pub fn new(words: &str) -> Line {
        Line { edit: field(words), known: words.into() }
    }

    pub fn follow(&mut self, words: &str) {
        if self.known != words {
            refresh(&mut self.edit, words);
            self.known = words.into();
        }
    }
}

pub fn day_of(date: DateValue) -> Option<Day> {
    Day::new(date.year(), date.month().into(), date.day().into())
}

pub fn date_of(words: &str) -> Option<DateValue> {
    let day = Day::read(words)?;
    DateValue::new(day.year, day.month as u8, day.day as u8)
}

/// How a cell reads for people.
pub fn shown_as(field: &Field, words: &str) -> String {
    match field.kind {
        Kind::Date => Day::read(words).map_or(words.into(), Day::short),
        Kind::Tick if !words.is_empty() => field.name.clone(),
        _ => words.into(),
    }
}

impl State {
    pub fn table_id(&self) -> Option<Id> {
        if let At::Table(id) = self.here.at { Some(id) } else { None }
    }

    pub fn look_at_table(&mut self, desk: &Desk) {
        let had = self.look.sheet.take();
        let Some(table) = self.table_id().and_then(|id| desk.table(id)) else {
            self.lines.clear();
            self.dates.clear();
            return;
        };
        let had = had.filter(|sheet| sheet.table.id == table.id);
        if had.is_none() {
            self.lines.clear();
            self.dates.clear();
        }
        let view = self.views.get(&table.id).copied().filter(|id| table.view(*id).is_some()).unwrap_or(table.views[0].id);
        let search = self.lines.get(&Slot::Search).map_or(String::new(), |l| l.edit.text.trim().to_string());
        self.look.sheet = match had {
            Some(sheet) if Rc::ptr_eq(&sheet.table, table) && sheet.view == view && sheet.search == search => Some(sheet),
            had => {
                let now = table.view(view).unwrap_or(&table.views[0]);
                let shown = table.show(now, &search);
                let by = table.by(now);
                let columns = by.filter(|_| now.layout == Layout::Board).map(|by| table.columns(by, &shown));
                let days = by.filter(|_| now.layout == Layout::Calendar).map(|by| table.days(by, &shown));
                let turn = had.map_or(0, |sheet| sheet.turn) + 1;
                Some(Sheet {
                    table: table.clone(), view, search, shown, turn,
                    columns: columns.unwrap_or_default(), days: days.unwrap_or_default(),
                })
            }
        };
        self.follow_fields(&table.clone(), view);
    }

    /// Has a text field for everything on screen that takes one, saying what the board says.
    fn follow_fields(&mut self, table: &Table, view: Id) {
        let mut wanted: Vec<(Slot, String)> = vec![(Slot::Search, String::new()), (Slot::TableName, table.name.clone())];
        let mut dates: Vec<(Slot, String)> = Vec::new();
        match self.here.side {
            Some(Side::Record(id)) => {
                let Some(record) = table.record(id) else { return };
                for f in &table.fields {
                    let place = (Slot::Cell(f.id), record.get(f.id).to_string());
                    match f.kind {
                        Kind::Choice | Kind::Tick => {}
                        Kind::Date => dates.push(place),
                        _ => wanted.push(place),
                    }
                }
            }
            Some(Side::View) => {
                let Some(view) = table.view(view) else { return };
                wanted.push((Slot::ViewName, view.name.clone()));
                for (i, f) in view.filters.iter().enumerate() {
                    let place = (Slot::Filter(i), f.value.clone());
                    match table.field(f.field).map(|f| f.kind) {
                        Some(Kind::Date) => dates.push(place),
                        _ => wanted.push(place),
                    }
                }
            }
            Some(Side::Fields) => {
                for f in &table.fields {
                    wanted.push((Slot::FieldName(f.id), f.name.clone()));
                    if f.kind == Kind::Choice {
                        wanted.extend(f.options.iter().enumerate().map(|(i, o)| (Slot::Choice(f.id, i), o.clone())));
                        wanted.push((Slot::NewChoice(f.id), String::new()));
                    }
                }
            }
            None => {}
        }
        let mut had: HashMap<Slot, Line> = std::mem::take(&mut self.lines);
        // Another record's fields have the same names, and nothing else in common.
        if self.lines_of != self.here.side {
            had.retain(|slot, _| matches!(slot, Slot::Search | Slot::TableName));
            self.dates.clear();
            self.lines_of = self.here.side;
        }
        for (slot, words) in wanted {
            let line = match had.remove(&slot) {
                Some(mut line) => {
                    line.follow(&words);
                    line
                }
                None => Line::new(&words),
            };
            self.lines.insert(slot, line);
        }
        let mut had = std::mem::take(&mut self.dates);
        for (slot, words) in dates {
            let now = date_of(&words);
            let state = had.remove(&slot).filter(|d| d.value() == now || d.has_draft()).unwrap_or_else(|| DateFieldState::new(now));
            self.dates.insert(slot, state);
        }
    }

    pub fn line(&mut self, slot: Slot) -> Option<&mut TextEdit> {
        self.lines.get_mut(&slot).map(|l| &mut l.edit)
    }

    /// After every letter in one of those fields.
    pub fn typed(&mut self, slot: Slot, tx: &mut Tx) {
        let (Some(words), Some(table)) = (self.lines.get(&slot).map(|l| l.edit.text.clone()), self.table_id()) else { return };
        match slot {
            Slot::Search => return self.look(tx),
            Slot::TableName => {
                self.board.update_table(table, Some(Topic::Title(table)), |t, _| t.name = words);
            }
            Slot::ViewName => {
                let Some(view) = self.look.sheet.as_ref().map(|s| s.view) else { return };
                return self.on_view(Some(Topic::Title(view)), |v| v.name = words, tx);
            }
            Slot::Cell(id) => return self.set_cell_typed(id, words.trim_end_matches('\n'), tx),
            Slot::Filter(i) => {
                let Some(view) = self.look.sheet.as_ref().map(|s| s.view) else { return };
                let change = |v: &mut View| if let Some(f) = v.filters.get_mut(i) { f.value = words };
                return self.on_view(Some(Topic::Text(view)), change, tx);
            }
            Slot::FieldName(id) => {
                self.board.update_table(table, Some(Topic::Title(id)), |t, _| {
                    t.fields.iter_mut().filter(|f| f.id == id).for_each(|f| f.name = words.clone());
                });
            }
            // Only once they are whole: half of one could be another.
            Slot::Choice(..) | Slot::NewChoice(_) => return,
        }
        self.changed(tx);
    }

    fn set_cell_typed(&mut self, id: Id, words: &str, tx: &mut Tx) {
        let (Some(table), Some(Side::Record(record))) = (self.table_id(), self.here.side) else { return };
        let Some(kind) = self.look.sheet.as_ref().and_then(|s| s.table.field(id)).cloned() else { return };
        let words = if kind.kind == Kind::Number { words.trim() } else { words };
        if kind.takes(words) {
            self.board.update_record(table, record, Some(Topic::Cell(record, id)), |r| r.set(id, words));
            if let Some(line) = self.lines.get_mut(&Slot::Cell(id)) {
                line.known = words.into();
            }
            self.changed(tx);
        }
    }

    /// Whether what stands in this field can't be kept.
    pub fn is_wrong(&self, slot: Slot) -> bool {
        self.lines.get(&slot).is_some_and(|l| {
            let words = l.edit.text.trim();
            words != l.known.trim() && !words.is_empty()
        })
    }

    /// Enter was pressed in a field, or it was left.
    pub fn typed_all(&mut self, slot: Slot, tx: &mut Tx) {
        let Some(table) = self.table_id() else { return };
        let Some(words) = self.lines.get(&slot).map(|l| l.edit.text.trim().to_string()) else { return };
        match slot {
            Slot::Cell(id) => {
                // What couldn't be kept goes back to what is.
                let known = self.lines.get(&slot).map_or(String::new(), |l| l.known.clone());
                let number = self.look.sheet.as_ref().and_then(|s| s.table.field(id)).is_some_and(|f| f.kind == Kind::Number);
                if number && words != known {
                    self.lines.insert(slot, Line::new(&known));
                }
                self.board.settle();
            }
            Slot::Choice(id, i) => {
                let Some(old) = self.lines.get(&slot).map(|l| l.known.clone()).filter(|old| *old != words) else { return };
                self.board.update_table(table, None, |t, _| t.rename_option(id, &old, &words));
                self.changed(tx);
                // Another one is called that already, or it is empty: back to what it was.
                let now = self.look.sheet.as_ref().and_then(|s| s.table.field(id)?.options.get(i).cloned());
                if now.as_deref() == Some(old.as_str()) {
                    self.lines.insert(slot, Line::new(&old));
                }
            }
            Slot::NewChoice(id) => {
                if words.is_empty() {
                    return;
                }
                self.board.update_table(table, None, |t, _| {
                    t.fields.iter_mut().filter(|f| f.id == id).for_each(|f| f.options.push(words.clone()));
                });
                self.lines.insert(slot, Line::new(""));
                self.changed(tx);
            }
            _ => self.board.settle(),
        }
    }

    // ---- Databases and records -------------------------------------------------------------------

    pub fn add_table(&mut self, preset: Preset, tx: &mut Tx) {
        self.finish(tx);
        let name = match preset {
            Preset::Blank => "New database",
            Preset::Projects => "Projects",
            Preset::Contacts => "Contacts",
        };
        let mut new = None;
        self.board.change(None, |desk, ids| {
            let table = Table::new(ids.next(), name, preset, ids);
            new = Some(table.id);
            desk.tables.push(Rc::new(table));
        });
        self.changed(tx);
        new.into_iter().for_each(|id| self.go_to(At::Table(id), tx));
        if preset == Preset::Blank {
            if let Some(edit) = self.line(Slot::TableName) {
                edit.set_selection(0, edit.text.len());
            }
            tx.focus_when_shown(Slot::TableName.key(), false);
        }
    }

    pub fn remove_table(&mut self, tx: &mut Tx) {
        let Some(id) = self.table_id() else { return };
        self.finish(tx);
        self.board.change(None, |desk, _| desk.tables.retain(|t| t.id != id));
        self.changed(tx);
        self.tell("Database removed", true, tx);
    }

    /// Adds a record that holds `cells`, and what the view's conditions ask for.
    pub fn add_record(&mut self, cells: Vec<(Id, String)>, tx: &mut Tx) {
        self.finish(tx);
        let Some(sheet) = &self.look.sheet else { return };
        let (table, mut all) = (sheet.table.id, sheet.table.fitting(sheet.view()));
        all.extend(cells.into_iter().filter(|(_, words)| !words.is_empty()));
        let id = self.new_record(table, all.clone());
        self.fresh = Some((id, all));
        self.changed(tx);
        self.open_record(id, Some(NAME), tx);
    }

    pub fn new_record(&mut self, table: Id, cells: BTreeMap<Id, String>) -> Id {
        let id = self.board.ids.next();
        self.board.update_table(table, None, |t, _| t.records.push(Rc::new(Record { id, cells })));
        id
    }

    /// Opens a record beside the database, with the caret in one of its fields where one is asked for.
    pub fn open_record(&mut self, id: Id, at: Option<Id>, tx: &mut Tx) {
        let fresh = self.fresh.take();
        self.beside(Some(Side::Record(id)), tx);
        self.fresh = fresh.filter(|(new, _)| *new == id);
        if let Some(field) = at {
            tx.focus_when_shown(Slot::Cell(field).key(), false);
        }
    }

    /// Opens something beside the database, or closes what is there.
    pub fn beside(&mut self, side: Option<Side>, tx: &mut Tx) {
        let here = Here { side, list: false, ..self.here };
        match (self.here.side, side) {
            // One opened from the board leads back there, to the list it was in.
            (Some(Side::Record(id)), None) if self.before == Some(Here::default()) => {
                self.close(Here::default(), tx);
                self.current.into_iter().for_each(|item| tx.focus_when_shown(row_key(item, id), false));
            }
            (_, None) => self.close(here, tx),
            // From one to the next: Back leads to the database, not through every one.
            (Some(_), Some(_)) if here != self.here => {
                self.finish(tx);
                self.before.take_if(|before| *before == Here::default());
                self.here = here;
                let _ = tx.replace_url(&here.address());
                self.look(tx);
            }
            _ => self.visit(here, tx),
        }
    }

    /// A record nothing was written in goes.
    pub fn finish_record(&mut self, tx: &mut Tx) {
        self.board.settle();
        let Some((id, cells)) = self.fresh.take() else { return };
        let Some(table) = self.table_id() else { return };
        let untouched = self.board.desk().table(table).and_then(|t| t.record(id)).is_some_and(|r| r.cells == cells);
        if untouched {
            self.board.update_table(table, None, |t, _| t.records.retain(|r| r.id != id));
            self.changed(tx);
        }
    }

    pub fn set_cell(&mut self, record: Id, id: Id, words: &str, tx: &mut Tx) {
        let Some(table) = self.table_id() else { return };
        self.board.update_record(table, record, None, |r| r.set(id, words));
        self.changed(tx);
    }

    pub fn tick_cell(&mut self, record: Id, id: Id, tx: &mut Tx) {
        let Some(table) = self.table_id() else { return };
        self.board.update_record(table, record, None, |r| {
            let now = if r.get(id).is_empty() { YES } else { "" };
            r.set(id, now);
        });
        self.changed(tx);
    }

    pub fn copy_record(&mut self, id: Id, tx: &mut Tx) {
        let Some(table) = self.table_id() else { return };
        let mut new = None;
        self.board.update_table(table, None, |t, ids| {
            let Some(i) = t.records.iter().position(|r| r.id == id) else { return };
            let copy = Record { id: ids.next(), cells: t.records[i].cells.clone() };
            new = Some(copy.id);
            t.records.insert(i + 1, Rc::new(copy));
        });
        self.changed(tx);
        new.into_iter().for_each(|id| self.open_record(id, Some(NAME), tx));
    }

    pub fn remove_record(&mut self, id: Id, tx: &mut Tx) {
        let Some(table) = self.table_id() else { return };
        self.fresh = None;
        self.beside(None, tx);
        self.board.update_table(table, None, |t, _| t.records.retain(|r| r.id != id));
        self.changed(tx);
        self.tell("Record removed", true, tx);
    }

    // ---- Views and fields --------------------------------------------------------------------------

    pub fn on_view(&mut self, topic: Option<Topic>, f: impl FnOnce(&mut View), tx: &mut Tx) {
        let Some((table, view)) = self.look.sheet.as_ref().map(|s| (s.table.id, s.view)) else { return };
        self.board.update_table(table, topic, |t, _| {
            if let Some(view) = t.views.iter_mut().find(|v| v.id == view) {
                f(view);
            }
        });
        self.changed(tx);
    }

    pub fn show_view(&mut self, id: Id, tx: &mut Tx) {
        let Some(table) = self.table_id() else { return };
        self.views.insert(table, id);
        self.look(tx);
    }

    pub fn add_view(&mut self, layout: Layout, tx: &mut Tx) {
        let Some(table) = self.table_id() else { return };
        let mut new = None;
        self.board.update_table(table, None, |t, ids| {
            let mut name = layout.name().to_string();
            let mut n = 2;
            while t.views.iter().any(|v| v.name == name) {
                name = format!("{} {n}", layout.name());
                n += 1;
            }
            let view = View::new(ids.next(), &name, layout);
            new = Some(view.id);
            t.views.push(view);
        });
        self.changed(tx);
        new.into_iter().for_each(|id| self.show_view(id, tx));
    }

    pub fn remove_view(&mut self, tx: &mut Tx) {
        let Some((table, view)) = self.look.sheet.as_ref().map(|s| (s.table.id, s.view)) else { return };
        self.board.update_table(table, None, |t, _| {
            if t.views.len() > 1 {
                t.views.retain(|v| v.id != view);
            }
        });
        self.beside(None, tx);
        self.changed(tx);
        self.tell("View removed. Its records are still there.", true, tx);
    }

    /// Up, down, and back to the order they were added in.
    pub fn sort_by(&mut self, id: Id, tx: &mut Tx) {
        self.on_view(None, |v| {
            v.sort = match v.sort.first().filter(|s| s.field == id && v.sort.len() == 1) {
                None => vec![Sort { field: id, down: false }],
                Some(s) if !s.down => vec![Sort { field: id, down: true }],
                Some(_) => Vec::new(),
            };
        }, tx);
    }

    /// Asks about another field. What was asked before means nothing for it.
    pub fn set_filter_field(&mut self, i: usize, field: Id, tx: &mut Tx) {
        let Some(kind) = self.look.sheet.as_ref().and_then(|s| s.table.field(field)).map(|f| f.kind) else { return };
        self.on_view(None, |v| {
            if let Some(f) = v.filters.get_mut(i).filter(|f| f.field != field) {
                *f = Filter { field, op: kind.ops()[0], value: String::new() };
            }
        }, tx);
    }

    pub fn set_filter_op(&mut self, i: usize, op: Op, tx: &mut Tx) {
        self.on_view(None, |v| {
            if let Some(f) = v.filters.get_mut(i) {
                f.op = op;
            }
        }, tx);
    }

    pub fn set_filter_value(&mut self, i: usize, words: &str, tx: &mut Tx) {
        self.on_view(None, |v| {
            if let Some(f) = v.filters.get_mut(i) {
                f.value = words.into();
            }
        }, tx);
    }

    pub fn add_filter(&mut self, tx: &mut Tx) {
        let Some(sheet) = &self.look.sheet else { return };
        // What a condition is mostly about: a choice, when there is one.
        let field = sheet.table.fields.iter().find(|f| f.kind == Kind::Choice).unwrap_or(&sheet.table.fields[0]);
        let filter = Filter { field: field.id, op: field.kind.ops()[0], value: String::new() };
        self.on_view(None, |v| v.filters.push(filter), tx);
    }

    pub fn add_field(&mut self, tx: &mut Tx) {
        let Some(table) = self.table_id() else { return };
        let mut new = None;
        self.board.update_table(table, None, |t, ids| {
            let field = Field::new(ids.next(), "New field", Kind::Text, &[]);
            new = Some(field.id);
            t.fields.push(field);
        });
        self.changed(tx);
        if let Some(slot) = new.map(Slot::FieldName) {
            if let Some(edit) = self.line(slot) {
                edit.set_selection(0, edit.text.len());
            }
            tx.focus_when_shown_and_reveal(slot.key(), false);
        }
    }

    pub fn change_fields(&mut self, f: impl FnOnce(&mut Table), tx: &mut Tx) {
        let Some(table) = self.table_id() else { return };
        self.board.update_table(table, None, |t, _| f(t));
        self.changed(tx);
    }

    pub fn remove_field(&mut self, id: Id, tx: &mut Tx) {
        let Some(name) = self.look.sheet.as_ref().and_then(|s| s.table.field(id)).map(|f| f.name.clone()) else { return };
        self.change_fields(|t| t.remove_field(id), tx);
        self.tell(format!("“{name}” removed, with what was in it"), true, tx);
    }

    pub fn download_view(&mut self) {
        if let Some(sheet) = &self.look.sheet {
            device::download(&device::file_name(&sheet.table.name, "database"), "csv", &sheet.table.csv(sheet.view(), &sheet.search));
        }
    }

    // ---- The calendar ------------------------------------------------------------------------------

    /// The month in view: this one, until another is chosen.
    pub fn month(&self) -> (i32, u32) {
        self.month.unwrap_or_else(|| {
            let today = device::today();
            (today.year, today.month)
        })
    }

    pub fn turn_month(&mut self, by: i32) {
        let (year, month) = self.month();
        self.month = Some(month_away(year, month, by));
        self.day = None;
    }
}
