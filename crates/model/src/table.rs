//! Databases: records with fields, and views that show them as a table, a list, a board or a calendar.
//!
//! The rules (what a filter matches, what comes first, what is empty) are those of today's app and its
//! engine in `crates/records`, so a view shows the same records after moving here. That engine copies the
//! whole database for every change. Here records are shared between copies, as everything on a board is,
//! so that undoing and merging stay quick.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

use serde::{Deserialize, Serialize};

use crate::{Day, Desk, Id, Ids};

/// The field every database has: a record's name.
pub const NAME: Id = Id(0);
/// What a ticked box holds. One that isn't ticked holds nothing.
pub const YES: &str = "true";

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Table {
    pub id: Id,
    pub name: String,
    /// The first one is the record's name.
    pub fields: Vec<Field>,
    pub records: Vec<Rc<Record>>,
    /// Never none.
    pub views: Vec<View>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Field {
    pub id: Id,
    pub name: String,
    pub kind: Kind,
    /// What can be chosen, in the order of a board's columns.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
}

/// What a field holds. All of it is kept as text, so nothing is ever rounded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Name,
    Text,
    Number,
    /// `2026-12-30`
    Date,
    /// One of the options.
    Choice,
    /// [`YES`] or nothing.
    Tick,
    /// An address of the web.
    Link,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Record {
    pub id: Id,
    /// By field. What is empty isn't here.
    pub cells: BTreeMap<Id, String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct View {
    pub id: Id,
    pub name: String,
    pub layout: Layout,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub filters: Vec<Filter>,
    /// One matching filter is enough.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub any: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sort: Vec<Sort>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden: Vec<Id>,
    /// The choice or tick a board has its columns from, or the date of a calendar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<Id>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    Table,
    List,
    Board,
    Calendar,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Filter {
    pub field: Id,
    pub op: Op,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub value: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Op {
    Is,
    IsNot,
    Contains,
    Lacks,
    Starts,
    Ends,
    Less,
    AtMost,
    More,
    AtLeast,
    Ticked,
    Unticked,
    Empty,
    Filled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Sort {
    pub field: Id,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub down: bool,
}

/// What a new database starts with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Blank,
    Projects,
    Contacts,
}

impl Kind {
    pub const ALL: [Kind; 6] = [Kind::Text, Kind::Number, Kind::Date, Kind::Choice, Kind::Tick, Kind::Link];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Name => "Name",
            Kind::Text => "Text",
            Kind::Number => "Number",
            Kind::Date => "Date",
            Kind::Choice => "Choice",
            Kind::Tick => "Checkbox",
            Kind::Link => "Web address",
        }
    }

    /// People write words in it, so of two versions neither may get lost.
    pub(crate) fn is_words(self) -> bool {
        matches!(self, Kind::Name | Kind::Text | Kind::Link)
    }

    /// The conditions that make sense for it, the most useful first.
    pub fn ops(self) -> &'static [Op] {
        use Op::*;
        match self {
            Kind::Name | Kind::Text | Kind::Link => &[Contains, Lacks, Is, IsNot, Starts, Ends, Filled, Empty],
            Kind::Number | Kind::Date => &[Is, IsNot, Less, AtMost, More, AtLeast, Filled, Empty],
            Kind::Choice => &[Is, IsNot, Filled, Empty],
            Kind::Tick => &[Ticked, Unticked],
        }
    }
}

impl Op {
    pub fn name(self, kind: Kind) -> &'static str {
        match (self, kind) {
            (Op::Less, Kind::Date) => "is before",
            (Op::AtMost, Kind::Date) => "is on or before",
            (Op::More, Kind::Date) => "is after",
            (Op::AtLeast, Kind::Date) => "is on or after",
            (Op::Is, _) => "is",
            (Op::IsNot, _) => "is not",
            (Op::Contains, _) => "contains",
            (Op::Lacks, _) => "doesn’t contain",
            (Op::Starts, _) => "starts with",
            (Op::Ends, _) => "ends with",
            (Op::Less, _) => "is less than",
            (Op::AtMost, _) => "is at most",
            (Op::More, _) => "is more than",
            (Op::AtLeast, _) => "is at least",
            (Op::Ticked, _) => "is ticked",
            (Op::Unticked, _) => "is not ticked",
            (Op::Empty, _) => "is empty",
            (Op::Filled, _) => "is not empty",
        }
    }

    pub fn needs_value(self) -> bool {
        !matches!(self, Op::Ticked | Op::Unticked | Op::Empty | Op::Filled)
    }
}

impl Layout {
    pub const ALL: [Layout; 4] = [Layout::Table, Layout::List, Layout::Board, Layout::Calendar];

    pub fn name(self) -> &'static str {
        match self {
            Layout::Table => "Table",
            Layout::List => "List",
            Layout::Board => "Board",
            Layout::Calendar => "Calendar",
        }
    }
}

impl Record {
    pub fn get(&self, field: Id) -> &str {
        self.cells.get(&field).map_or("", String::as_str)
    }

    pub fn set(&mut self, field: Id, words: &str) {
        if words.is_empty() {
            self.cells.remove(&field);
        } else {
            self.cells.insert(field, words.into());
        }
    }

    pub fn name(&self) -> &str {
        self.get(NAME)
    }
}

impl Field {
    pub fn new(id: Id, name: &str, kind: Kind, options: &[&str]) -> Field {
        Field { id, name: name.into(), kind, options: options.iter().map(|o| o.to_string()).collect() }
    }

    /// Whether this can be kept in the field. Nothing at all always can.
    pub fn takes(&self, words: &str) -> bool {
        words.is_empty() || match self.kind {
            Kind::Number => number(words).is_some(),
            Kind::Date => Day::read(words).is_some(),
            _ => true,
        }
    }
}

fn number(words: &str) -> Option<f64> {
    let plain = !words.contains(|c: char| c.is_alphabetic() && c != 'e' && c != 'E');
    words.parse::<f64>().ok().filter(|n| plain && n.is_finite())
}

impl View {
    pub fn new(id: Id, name: &str, layout: Layout) -> View {
        View {
            id, name: name.into(), layout, filters: Vec::new(), any: false, sort: Vec::new(), hidden: Vec::new(), by: None,
        }
    }
}

impl Desk {
    pub fn table(&self, id: Id) -> Option<&Rc<Table>> {
        self.tables.iter().find(|t| t.id == id)
    }
}

impl Table {
    pub fn new(id: Id, name: &str, preset: Preset, ids: &mut Ids) -> Table {
        let mut fields = vec![Field::new(NAME, "Name", Kind::Name, &[])];
        let mut field = |name, kind, options: &[&str]| fields.push(Field::new(ids.next(), name, kind, options));
        let layouts: &[Layout] = match preset {
            Preset::Blank => &[Layout::Table],
            Preset::Projects => {
                field("Status", Kind::Choice, &["To do", "Doing", "Done"]);
                field("Due", Kind::Date, &[]);
                field("Who", Kind::Text, &[]);
                &[Layout::Table, Layout::Board, Layout::Calendar]
            }
            Preset::Contacts => {
                field("Company", Kind::Text, &[]);
                field("Email", Kind::Text, &[]);
                field("Relationship", Kind::Choice, &["Lead", "Client", "Partner"]);
                &[Layout::Table]
            }
        };
        let views = layouts.iter().map(|l| View::new(ids.next(), l.name(), *l)).collect();
        Table { id, name: name.into(), fields, records: Vec::new(), views }
    }

    pub fn field(&self, id: Id) -> Option<&Field> {
        self.fields.iter().find(|f| f.id == id)
    }

    pub fn record(&self, id: Id) -> Option<&Rc<Record>> {
        self.records.iter().find(|r| r.id == id)
    }

    pub fn view(&self, id: Id) -> Option<&View> {
        self.views.iter().find(|v| v.id == id)
    }

    /// The fields a view shows, after the name.
    pub fn shown<'a>(&'a self, view: &'a View) -> impl Iterator<Item = &'a Field> {
        self.fields.iter().filter(|f| f.id != NAME && !view.hidden.contains(&f.id))
    }

    /// What a layout could be arranged by.
    pub fn could_be_by(&self, layout: Layout) -> impl Iterator<Item = &Field> {
        self.fields.iter().filter(move |f| match layout {
            Layout::Board => matches!(f.kind, Kind::Choice | Kind::Tick),
            Layout::Calendar => f.kind == Kind::Date,
            _ => false,
        })
    }

    /// The field a board or a calendar is arranged by: the chosen one, or the first that can be.
    pub fn by(&self, view: &View) -> Option<&Field> {
        self.could_be_by(view.layout).find(|f| Some(f.id) == view.by)
            .or_else(|| self.could_be_by(view.layout).next())
    }

    /// Where a view's records are in `records`, in the order it shows them.
    pub fn show(&self, view: &View, search: &str) -> Vec<usize> {
        let tests: Vec<Test> = view.filters.iter()
            // A condition without its value isn't finished yet: it hides nothing.
            .filter(|f| !f.op.needs_value() || !f.value.trim().is_empty())
            .filter_map(|f| Some(Test::new(self.field(f.field)?, f)))
            .collect();
        let search = search.trim().to_lowercase();
        let mut all: Vec<usize> = (0..self.records.len())
            .filter(|i| {
                let r = &self.records[*i];
                let fits = tests.is_empty()
                    || if view.any { tests.iter().any(|t| t.fits(r)) } else { tests.iter().all(|t| t.fits(r)) };
                fits && (search.is_empty() || self.fields.iter().any(|f| {
                    f.kind != Kind::Tick && r.get(f.id).to_lowercase().contains(&search)
                }))
            })
            .collect();
        for sort in view.sort.iter().rev() {
            let Some(field) = self.field(sort.field) else { continue };
            let mut keyed: Vec<(Key, usize)> = all.iter().map(|i| (Key::of(field, self.records[*i].get(field.id)), *i)).collect();
            keyed.sort_by(|(a, _), (b, _)| a.compare(b, sort.down));
            all = keyed.into_iter().map(|(_, i)| i).collect();
        }
        all
    }

    /// The columns of a board with their records: every option, then what no option fits, then none.
    pub fn columns(&self, by: &Field, shown: &[usize]) -> Vec<(String, Vec<usize>)> {
        let mut all: Vec<(String, Vec<usize>)> = match by.kind {
            Kind::Tick => vec![(String::new(), Vec::new()), (YES.into(), Vec::new())],
            _ => by.options.iter().map(|o| (o.clone(), Vec::new())).collect(),
        };
        let mut none = Vec::new();
        for i in shown {
            let words = self.records[*i].get(by.id);
            match all.iter_mut().find(|(name, _)| name == words) {
                Some((_, column)) => column.push(*i),
                None if words.is_empty() => none.push(*i),
                None => all.push((words.into(), vec![*i])),
            }
        }
        if by.kind != Kind::Tick {
            all.insert(0, (String::new(), none));
        }
        all
    }

    /// The records of each day.
    pub fn days(&self, by: &Field, shown: &[usize]) -> BTreeMap<Day, Vec<usize>> {
        let mut all: BTreeMap<Day, Vec<usize>> = BTreeMap::new();
        for i in shown {
            if let Some(day) = Day::read(self.records[*i].get(by.id)) {
                all.entry(day).or_default().push(*i);
            }
        }
        all
    }

    /// What a new record of this view already holds, so that it doesn't vanish behind its filters.
    pub fn fitting(&self, view: &View) -> BTreeMap<Id, String> {
        let mut cells = BTreeMap::new();
        if !view.any {
            for f in &view.filters {
                let value = match f.op {
                    Op::Is => f.value.trim(),
                    Op::Ticked => YES,
                    // Something it may be: a field without anything doesn't fit "is not" either.
                    Op::IsNot if !cells.contains_key(&f.field) => {
                        let not = |o: &str| view.filters.iter().any(|g| g.field == f.field && g.op == Op::IsNot && g.value.trim() == o);
                        let options = self.field(f.field).map_or(&[][..], |field| &field.options);
                        options.iter().find(|o| !not(o)).map_or("", String::as_str)
                    }
                    _ => continue,
                };
                if f.field != NAME && !value.is_empty() && self.field(f.field).is_some_and(|field| field.takes(value)) {
                    cells.insert(f.field, value.to_string());
                }
            }
        }
        cells
    }

    /// Lets a field hold something else from now on. What it held stays as it was written, also where
    /// that is no number or no day.
    pub fn set_kind(&mut self, id: Id, kind: Kind) {
        let Some(field) = self.fields.iter_mut().find(|f| f.id == id && id != NAME && f.kind != kind) else { return };
        field.kind = kind;
        field.options.clear();
        match kind {
            Kind::Choice => {
                let mut seen = HashSet::new();
                field.options = self.records.iter().map(|r| r.get(id))
                    .filter(|words| !words.is_empty() && seen.insert(*words))
                    .take(50).map(str::to_string).collect();
            }
            Kind::Tick => {
                for r in self.records.iter_mut().filter(|r| !r.get(id).is_empty()) {
                    let no = matches!(r.get(id).trim().to_lowercase().as_str(), "" | "no" | "n" | "false" | "0");
                    Rc::make_mut(r).set(id, if no { "" } else { YES });
                }
            }
            _ => {}
        }
        self.tidy();
    }

    pub fn remove_field(&mut self, id: Id) {
        if id == NAME {
            return;
        }
        self.fields.retain(|f| f.id != id);
        for r in self.records.iter_mut().filter(|r| r.cells.contains_key(&id)) {
            Rc::make_mut(r).cells.remove(&id);
        }
        self.tidy();
    }

    /// Gives an option another name, in every record that has it too.
    pub fn rename_option(&mut self, field: Id, old: &str, new: &str) {
        let Some(f) = self.fields.iter_mut().find(|f| f.id == field) else { return };
        let new = new.trim();
        if new.is_empty() || f.options.iter().any(|o| o == new) {
            return;
        }
        f.options.iter_mut().filter(|o| *o == old).for_each(|o| *o = new.into());
        for r in self.records.iter_mut().filter(|r| r.get(field) == old) {
            Rc::make_mut(r).set(field, new);
        }
        for f in self.views.iter_mut().flat_map(|v| &mut v.filters) {
            if f.field == field && f.value == old {
                f.value = new.into();
            }
        }
    }

    /// The records of a view for a spreadsheet, with the fields it shows.
    pub fn csv(&self, view: &View, search: &str) -> String {
        let fields: Vec<&Field> = self.field(NAME).into_iter().chain(self.shown(view)).collect();
        // The mark at the start makes Excel read it as UTF-8.
        let mut out = String::from("\u{feff}");
        let mut line = |cells: &mut dyn Iterator<Item = &str>| {
            out += &cells.map(quoted).collect::<Vec<_>>().join(",");
            out += "\r\n";
        };
        line(&mut fields.iter().map(|f| f.name.as_str()));
        for i in self.show(view, search) {
            line(&mut fields.iter().map(|f| self.records[i].get(f.id)));
        }
        out
    }

    /// Makes what a file or another device brought whole again, and changes nothing that already is.
    pub(crate) fn tidy(&mut self) {
        match self.fields.iter().position(|f| f.id == NAME) {
            Some(0) => {}
            Some(i) => {
                let name = self.fields.remove(i);
                self.fields.insert(0, name);
            }
            None => self.fields.insert(0, Field::new(NAME, "Name", Kind::Name, &[])),
        }
        for (i, f) in self.fields.iter_mut().enumerate() {
            if (f.kind == Kind::Name) != (i == 0) {
                f.kind = if i == 0 { Kind::Name } else { Kind::Text };
            }
            let mut seen = HashSet::new();
            f.options.retain(|o| f.kind == Kind::Choice && !o.is_empty() && seen.insert(o.clone()));
        }
        if self.views.is_empty() {
            // The same name on every device, so two of them don't make two.
            self.views.push(View::new(Ids::new(self.id.0).next(), Layout::Table.name(), Layout::Table));
        }
        let kinds: BTreeMap<Id, Kind> = self.fields.iter().map(|f| (f.id, f.kind)).collect();
        for v in &mut self.views {
            v.filters.retain(|f| kinds.get(&f.field).is_some_and(|k| k.ops().contains(&f.op)));
            v.sort.retain(|s| kinds.contains_key(&s.field));
            v.hidden.retain(|id| *id != NAME && kinds.contains_key(id));
            v.by = v.by.filter(|id| kinds.contains_key(id));
        }
    }
}

/// One filter, made ready for many records.
struct Test {
    field: Id,
    op: Op,
    key: Key,
    options: Vec<String>,
    kind: Kind,
}

impl Test {
    fn new(field: &Field, f: &Filter) -> Test {
        Test { field: field.id, op: f.op, key: Key::of(field, f.value.trim()), options: field.options.clone(), kind: field.kind }
    }

    fn fits(&self, record: &Record) -> bool {
        let words = record.get(self.field);
        match self.op {
            Op::Empty | Op::Unticked => return words.is_empty(),
            Op::Filled | Op::Ticked => return !words.is_empty(),
            // As in today's app: no condition but those two is about what isn't there.
            _ if words.is_empty() => return false,
            _ => {}
        }
        let key = Key::from(self.kind, &self.options, words);
        match (self.op, &key, &self.key) {
            (Op::Contains, Key::Words(a), Key::Words(b)) => a.contains(b.as_str()),
            (Op::Lacks, Key::Words(a), Key::Words(b)) => !a.contains(b.as_str()),
            (Op::Starts, Key::Words(a), Key::Words(b)) => a.starts_with(b.as_str()),
            (Op::Ends, Key::Words(a), Key::Words(b)) => a.ends_with(b.as_str()),
            (Op::Is, a, b) => a == b,
            (Op::IsNot, a, b) => a != b,
            (op, Key::Number(a), Key::Number(b)) => match op {
                Op::Less => a < b,
                Op::AtMost => a <= b,
                Op::More => a > b,
                Op::AtLeast => a >= b,
                _ => false,
            },
            _ => false,
        }
    }
}

/// What a cell is compared by.
#[derive(Clone, Debug, PartialEq)]
enum Key {
    Nothing,
    Number(f64),
    Words(String),
}

impl Key {
    fn of(field: &Field, words: &str) -> Key {
        Key::from(field.kind, &field.options, words)
    }

    fn from(kind: Kind, options: &[String], words: &str) -> Key {
        if words.is_empty() {
            return Key::Nothing;
        }
        let as_number = match kind {
            Kind::Number => number(words),
            Kind::Date => Day::read(words).map(|d| d.number() as f64),
            Kind::Choice => options.iter().position(|o| o == words).map(|i| i as f64),
            Kind::Tick => Some(1.0),
            _ => None,
        };
        as_number.map_or_else(|| Key::Words(words.to_lowercase()), Key::Number)
    }

    /// Whatever the direction, what is empty comes last.
    fn compare(&self, other: &Key, down: bool) -> Ordering {
        let order = match (self, other) {
            (Key::Nothing, Key::Nothing) => return Ordering::Equal,
            (Key::Nothing, _) => return Ordering::Greater,
            (_, Key::Nothing) => return Ordering::Less,
            (Key::Number(a), Key::Number(b)) => a.total_cmp(b),
            (Key::Number(_), Key::Words(_)) => Ordering::Less,
            (Key::Words(_), Key::Number(_)) => Ordering::Greater,
            (Key::Words(a), Key::Words(b)) => natural(a, b),
        };
        if down { order.reverse() } else { order }
    }
}

/// The order people expect: "Task 9" before "Task 10".
fn natural(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a, b);
    loop {
        let (Some(x), Some(y)) = (a.chars().next(), b.chars().next()) else {
            return a.len().cmp(&b.len());
        };
        if x.is_ascii_digit() && y.is_ascii_digit() {
            let split = |s: &'_ str| s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len();
            let ((m, after_a), (n, after_b)) = (a.split_at(split(a)), b.split_at(split(b)));
            let (m, n) = (m.trim_start_matches('0'), n.trim_start_matches('0'));
            let order = m.len().cmp(&n.len()).then_with(|| m.cmp(n));
            if order != Ordering::Equal {
                return order;
            }
            (a, b) = (after_a, after_b);
        } else {
            let order = place(x).cmp(&place(y)).then(x.cmp(&y));
            if order != Ordering::Equal {
                return order;
            }
            (a, b) = (&a[x.len_utf8()..], &b[y.len_utf8()..]);
        }
    }
}

/// Letters with an accent stand next to those without, not after z.
fn place(c: char) -> char {
    match c {
        'à'..='å' => 'a',
        'ç' => 'c',
        'è'..='ë' => 'e',
        'ì'..='ï' => 'i',
        'ñ' => 'n',
        'ò'..='ö' => 'o',
        'ù'..='ü' => 'u',
        'ý' | 'ÿ' => 'y',
        c => c,
    }
}

/// A cell of a spreadsheet file. What a spreadsheet would run as a formula stays plain text.
fn quoted(words: &str) -> String {
    let formula = words.trim_start().starts_with(['=', '+', '-', '@']) && number(words).is_none();
    format!("\"{}{}\"", if formula { "'" } else { "" }, words.replace('"', "\"\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATUS: Id = Id(1);
    const DUE: Id = Id(2);
    const COST: Id = Id(3);
    const PAID: Id = Id(4);

    fn table() -> Table {
        let mut ids = Ids::new(9);
        let mut t = Table::new(Id(100), "Work", Preset::Blank, &mut ids);
        t.fields.extend([
            Field::new(STATUS, "Status", Kind::Choice, &["To do", "Doing", "Done"]),
            Field::new(DUE, "Due", Kind::Date, &[]),
            Field::new(COST, "Cost", Kind::Number, &[]),
            Field::new(PAID, "Paid", Kind::Tick, &[]),
        ]);
        let rows = [
            ("Task 10", "Done", "2026-12-30", "9.50", YES),
            ("task 9", "To do", "", "100", ""),
            ("Zebra", "Doing", "2026-01-02", "", ""),
            ("Éclair", "", "2027-01-01", "-3", YES),
            ("", "Old", "2026-12-30", "1e2", ""),
        ];
        for (n, (name, status, due, cost, paid)) in rows.into_iter().enumerate() {
            let mut r = Record { id: Id(200 + n as u64), cells: BTreeMap::new() };
            for (field, words) in [(NAME, name), (STATUS, status), (DUE, due), (COST, cost), (PAID, paid)] {
                r.set(field, words);
            }
            t.records.push(Rc::new(r));
        }
        t
    }

    fn view(filters: &[(Id, Op, &str)], sort: &[(Id, bool)]) -> View {
        View {
            filters: filters.iter().map(|(field, op, value)| Filter { field: *field, op: *op, value: value.to_string() }).collect(),
            sort: sort.iter().map(|(field, down)| Sort { field: *field, down: *down }).collect(),
            ..View::new(Id(50), "View", Layout::Table)
        }
    }

    #[test]
    fn records_are_sorted_as_people_expect() {
        let t = table();
        let by = |sort: &[(Id, bool)]| t.show(&view(&[], sort), "");
        assert_eq!(by(&[]), [0, 1, 2, 3, 4]);
        assert_eq!(by(&[(NAME, false)]), [3, 1, 0, 2, 4]);
        assert_eq!(by(&[(NAME, true)]), [2, 0, 1, 3, 4]);
        assert_eq!(by(&[(STATUS, false)]), [1, 2, 0, 4, 3]);
        assert_eq!(by(&[(COST, false)]), [3, 0, 1, 4, 2]);
        assert_eq!(by(&[(DUE, true)]), [3, 0, 4, 2, 1]);
        assert_eq!(by(&[(DUE, true), (COST, true)]), [3, 4, 0, 2, 1]);
        assert_eq!(by(&[(PAID, false)]), [0, 3, 1, 2, 4]);
    }

    #[test]
    fn filters_and_search_find_what_they_say() {
        let t = table();
        let only = |f: &[(Id, Op, &str)]| t.show(&view(f, &[]), "");
        assert_eq!(only(&[(NAME, Op::Contains, "TASK")]), [0, 1]);
        assert_eq!(only(&[(NAME, Op::Lacks, "task")]), [2, 3]);
        assert_eq!(only(&[(NAME, Op::Empty, "")]), [4]);
        assert_eq!(only(&[(STATUS, Op::Is, "Done")]), [0]);
        assert_eq!(only(&[(STATUS, Op::Is, "Old")]), [4]);
        assert_eq!(only(&[(STATUS, Op::IsNot, "Done")]), [1, 2, 4]);
        assert_eq!(only(&[(COST, Op::Is, "100.0")]), [1, 4]);
        assert_eq!(only(&[(COST, Op::Less, "50")]), [0, 3]);
        assert_eq!(only(&[(DUE, Op::AtMost, "2026-12-30")]), [0, 2, 4]);
        assert_eq!(only(&[(PAID, Op::Unticked, ""), (DUE, Op::Filled, "")]), [2, 4]);
        // Still being written.
        assert_eq!(only(&[(NAME, Op::Contains, " ")]).len(), 5);
        let either = View { any: true, ..view(&[(STATUS, Op::Is, "Done"), (NAME, Op::Starts, "z")], &[]) };
        assert_eq!(t.show(&either, ""), [0, 2]);
        assert_eq!(t.show(&view(&[], &[]), " 2026-12 "), [0, 4]);
        assert_eq!(t.show(&view(&[], &[]), "true"), [0; 0]);
    }

    #[test]
    fn boards_and_calendars_show_every_record_once() {
        let t = table();
        let all = t.show(&view(&[], &[]), "");
        let columns = t.columns(t.field(STATUS).unwrap(), &all);
        let names: Vec<_> = columns.iter().map(|(n, r)| (n.as_str(), r.clone())).collect();
        assert_eq!(names, [("", vec![3]), ("To do", vec![1]), ("Doing", vec![2]), ("Done", vec![0]), ("Old", vec![4])]);
        let ticks = t.columns(t.field(PAID).unwrap(), &all);
        assert_eq!(ticks, [(String::new(), vec![1, 2, 4]), (YES.to_string(), vec![0, 3])]);
        let days: Vec<_> = t.days(t.field(DUE).unwrap(), &all).into_iter().map(|(d, r)| (d.write(), r)).collect();
        assert_eq!(days, [("2026-01-02".to_string(), vec![2]), ("2026-12-30".into(), vec![0, 4]), ("2027-01-01".into(), vec![3])]);
    }

    #[test]
    fn a_new_record_shows_up_in_its_view() {
        let mut t = table();
        let v = view(&[(STATUS, Op::Is, "Doing"), (PAID, Op::Ticked, ""), (COST, Op::More, "3"), (DUE, Op::Is, "soon")], &[]);
        assert_eq!(t.fitting(&v), [(STATUS, "Doing".to_string()), (PAID, YES.to_string())].into());
        // "Is not" is about something else that is there.
        let not = |all: &[&str]| view(&all.iter().map(|o| (STATUS, Op::IsNot, *o)).collect::<Vec<_>>(), &[]);
        let options = t.field(STATUS).unwrap().options.clone();
        assert_eq!(t.fitting(&not(&["Done"])), [(STATUS, options[0].clone())].into());
        assert_eq!(t.fitting(&not(&[&options[0], "Done"])), [(STATUS, options[1].clone())].into());
        assert!(t.fitting(&not(&options.iter().map(String::as_str).collect::<Vec<_>>())).is_empty());
        let v = view(&[(STATUS, Op::Is, "Doing")], &[]);
        t.records.push(Rc::new(Record { id: Id(300), cells: t.fitting(&v) }));
        assert_eq!(t.show(&v, ""), [2, 5]);
    }

    #[test]
    fn fields_and_options_change_everywhere_at_once() {
        let mut t = table();
        t.views = vec![view(&[(STATUS, Op::Is, "Done"), (NAME, Op::Filled, "")], &[(STATUS, false)])];
        t.rename_option(STATUS, "Done", " Finished ");
        assert_eq!(t.records[0].get(STATUS), "Finished");
        assert_eq!(t.show(&t.views[0], ""), [0]);
        t.rename_option(STATUS, "To do", "Doing");
        assert_eq!(t.field(STATUS).unwrap().options, ["To do", "Doing", "Finished"]);
        t.remove_field(STATUS);
        assert_eq!((t.fields.len(), t.views[0].filters.len(), t.views[0].sort.len()), (4, 1, 0));
        assert!(t.records.iter().all(|r| !r.cells.contains_key(&STATUS)));
        t.remove_field(NAME);
        assert_eq!(t.fields[0].id, NAME);
    }

    #[test]
    fn a_spreadsheet_gets_words_and_no_formulas() {
        let mut t = table();
        t.records.truncate(1);
        Rc::make_mut(&mut t.records[0]).set(NAME, "=1+1 \"x\"");
        Rc::make_mut(&mut t.records[0]).set(COST, "-3.5");
        let v = View { hidden: vec![STATUS, DUE], ..view(&[], &[]) };
        assert_eq!(t.csv(&v, ""), "\u{feff}\"Name\",\"Cost\",\"Paid\"\r\n\"'=1+1 \"\"x\"\"\",\"-3.5\",\"true\"\r\n");
    }

    #[test]
    fn a_broken_database_is_made_whole() {
        let mut t = table();
        t.fields.rotate_left(1);
        t.fields[1].options = vec!["stray".into()];
        t.views = Vec::new();
        t.tidy();
        assert_eq!((t.fields[0].id, t.fields[0].kind, t.views.len()), (NAME, Kind::Name, 1));
        assert!(t.fields.iter().all(|f| f.options.is_empty() || f.kind == Kind::Choice));
        let once = t.clone();
        t.tidy();
        assert_eq!(t, once);
        for name in ["inf", "NaN", "infinity", "0x10", "1,000", "12abc"] {
            assert!(!Field::new(COST, "", Kind::Number, &[]).takes(name), "{name}");
        }
        assert!(["1", "-0.5", "1e3", "+7", ""].iter().all(|n| Field::new(COST, "", Kind::Number, &[]).takes(n)));
    }

    #[test]
    fn a_field_can_hold_something_else() {
        let mut ids = Ids::new(1);
        let mut t = Table::new(ids.next(), "Things", Preset::Blank, &mut ids);
        let size = ids.next();
        t.fields.push(Field::new(size, "Size", Kind::Text, &[]));
        for words in ["Large", "", "no", "Large", "12"] {
            let mut r = Record { id: ids.next(), cells: BTreeMap::new() };
            r.set(size, words);
            t.records.push(Rc::new(r));
        }
        let held = |t: &Table| t.records.iter().map(|r| r.get(size).to_string()).collect::<Vec<_>>();
        let before = held(&t);
        t.views[0].filters.push(Filter { field: size, op: Op::Contains, value: "L".into() });
        t.set_kind(size, Kind::Choice);
        assert_eq!(t.field(size).unwrap().options, ["Large", "no", "12"]);
        assert_eq!(held(&t), before);
        // A condition that makes no sense for it any more goes.
        assert!(t.views[0].filters.is_empty());
        t.set_kind(size, Kind::Number);
        assert!(t.field(size).unwrap().options.is_empty());
        assert_eq!(held(&t), before);
        t.set_kind(size, Kind::Tick);
        assert_eq!(held(&t), [YES, "", "", YES, YES]);
        t.set_kind(NAME, Kind::Tick);
        assert_eq!(t.field(NAME).unwrap().kind, Kind::Name);
    }
}
