//! Opens backups from the Bengkel before this one (`classic/`). They hold a whole workspace, so what
//! was pages and databases there stays that here. Its tasks, shop records and sheets become databases.
//! What someone wrote in the widgets of a page becomes a page beneath it.
//! What isn't brought over: the widgets themselves, how they were laid out, and the assistant's chat.

use std::collections::BTreeMap;
use std::fmt;
use std::rc::Rc;

use serde::Deserialize;
use serde::de::{Deserializer, IgnoredAny, MapAccess, Visitor};
use serde_json::Value;

use crate::{Day, Desk, Field, Filter, Id, Ids, Kind, Layout, NAME, Op, Page, Record, Sort, Table, Unreadable, View, YES};

const FAMILY: &str = "bengkel.workspace/";

#[derive(Deserialize)]
struct Head {
    format: String,
}

#[derive(Deserialize)]
struct Workspace {
    config: Config,
}

#[derive(Deserialize)]
struct Config {
    /// The widgets on its first screen, and what is in them.
    #[serde(default)]
    panels: Value,
    #[serde(default)]
    settings: Value,
    #[serde(default)]
    pages: Entries,
    #[serde(default, rename = "railOrder")]
    order: Vec<Value>,
    #[serde(default)]
    databases: Vec<Database>,
    #[serde(default)]
    rows: Vec<Value>,
    #[serde(default)]
    studio: Value,
    #[serde(default)]
    retail: Value,
    #[serde(default)]
    assist: Value,
}

/// An object's entries in the order of the file.
#[derive(Default)]
struct Entries(Vec<(String, Value)>);

impl<'de> Deserialize<'de> for Entries {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct All;
        impl<'de> Visitor<'de> for All {
            type Value = Entries;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an object")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Entries, A::Error> {
                let mut all = Vec::new();
                while let Some(entry) = map.next_entry()? {
                    all.push(entry);
                }
                Ok(Entries(all))
            }
        }
        d.deserialize_map(All)
    }
}

#[derive(Deserialize)]
struct Database {
    id: String,
    name: String,
    fields: Vec<OldField>,
    rows: Vec<Row>,
    views: Vec<OldView>,
}

#[derive(Deserialize)]
struct OldField {
    id: String,
    name: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    options: Vec<String>,
}

#[derive(Deserialize)]
struct Row {
    id: String,
    values: BTreeMap<String, Value>,
}

#[derive(Deserialize)]
struct OldView {
    id: String,
    name: String,
    #[serde(rename = "type")]
    layout: String,
    #[serde(default)]
    filters: Vec<OldFilter>,
    #[serde(default, rename = "match")]
    mode: String,
    #[serde(default)]
    sort: Vec<OldSort>,
    #[serde(default)]
    hidden: Vec<String>,
    #[serde(default)]
    group: String,
    #[serde(default)]
    date: String,
}

#[derive(Deserialize)]
struct OldFilter {
    field: String,
    op: String,
    #[serde(default)]
    value: String,
}

#[derive(Deserialize)]
struct OldSort {
    field: String,
    direction: String,
}

/// A large workspace: first everything but the records of some databases, then those in parts.
#[derive(Deserialize)]
struct Parts {
    batches: Vec<Part>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Part {
    First { data: Box<Workspace>, tables: Vec<Count> },
    Rows { index: usize, offset: usize, rows: Vec<Row> },
    Other(IgnoredAny),
}

#[derive(Deserialize)]
struct Count {
    index: usize,
    count: usize,
}

/// Whether this is one of those backups at all, damaged or not.
pub fn is_old(text: &str) -> bool {
    text.trim_start().starts_with('{') && text.contains(FAMILY)
}

pub fn read_old(text: &str) -> Result<Desk, Unreadable> {
    let head: Head = serde_json::from_str(text).map_err(|_| if is_old(text) { Unreadable::Damaged } else { Unreadable::NotABoard })?;
    let version = head.format.strip_prefix(FAMILY).ok_or(Unreadable::NotABoard)?;
    let config = match version {
        "3" => serde_json::from_str::<Workspace>(text).map_err(|_| Unreadable::Damaged)?.config,
        "4" => whole(serde_json::from_str(text).map_err(|_| Unreadable::Damaged)?).ok_or(Unreadable::Damaged)?,
        v => return Err(if v.parse::<u32>().is_ok_and(|v| v > 4) { Unreadable::Newer } else { Unreadable::Damaged }),
    };
    let mut desk = Desk { pages: pages(&config), ..Desk::default() };
    desk.tables.extend(config.databases.into_iter().map(database));
    desk.tables.extend(tasks(&config.rows, &config.studio));
    desk.tables.extend(shop(&config.retail));
    desk.tables.extend(sheets(&config.studio, &config.rows));
    desk.tables.retain(|t| !t.records.is_empty() || t.fields.len() > 1);
    for table in &mut desk.tables {
        let table = &mut Rc::make_mut(table);
        table.tidy();
    }
    desk.tidy_pages();
    Ok(desk)
}

/// Puts the parts together. Records that are missing, twice or out of order mean a damaged file.
fn whole(parts: Parts) -> Option<Config> {
    let mut parts = parts.batches.into_iter();
    let Some(Part::First { data, tables }) = parts.next() else { return None };
    let mut config = data.config;
    for part in parts {
        let Part::Rows { index, offset, rows } = part else { return None };
        let database = config.databases.get_mut(index)?;
        if database.rows.len() != offset {
            return None;
        }
        database.rows.extend(rows);
    }
    tables.iter().all(|t| config.databases.get(t.index).is_some_and(|d| d.rows.len() == t.count)).then_some(config)
}

/// The same name for the same old thing, so that opening a backup twice doesn't bring all of it twice.
fn id(kind: &str, old: &str) -> Id {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in kind.bytes().chain([b'/']).chain(old.bytes()) {
        hash = (hash ^ byte as u64).wrapping_mul(0x0100_0000_01b3);
    }
    Ids::new(hash).next()
}

fn words<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn rows<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default()
}

/// Any value as someone would write it.
fn flat(value: &Value) -> String {
    match value {
        Value::Null | Value::Bool(false) => String::new(),
        Value::Bool(true) => YES.into(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        Value::Array(all) => all.iter().map(flat).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "),
        Value::Object(all) => all.iter()
            .map(|(k, v)| (k, flat(v)))
            .filter(|(_, v)| !v.is_empty())
            .map(|(k, v)| format!("{k}: {v}"))
            .collect::<Vec<_>>()
            .join(", "),
    }
}

/// `launch_tasks` as "Launch tasks".
fn spoken(key: &str) -> String {
    let key = key.replace(['-', '_'], " ");
    let mut letters = key.chars();
    letters.next().map(|c| c.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// The widgets that hold words. A second one of a kind is called `notepad-` and 32 letters.
const WRITTEN: [&str; 19] = [
    "notepad", "sticky", "checklist", "htmlbox", "insights", "countdown", "goal", "meetings", "replies", "links",
    "followups", "flashcards", "timelog", "blocks", "bookshelf", "expenses", "quote", "matrix", "wheel",
];

/// One entry of a widget as one line: "- [x] Oil the hinge, 2026-12-16".
fn entry(value: &Value) -> String {
    // What names it comes first, the rest in the order of the alphabet.
    const FIRST: [&str; 9] = ["title", "label", "name", "person", "project", "q", "date", "start", "end"];
    const NOT_WORDS: [&str; 7] = ["id", "task", "sent", "done", "paid", "sen", "minutes"];
    let Some(all) = value.as_object() else { return flat(value) };
    let mut said: Vec<String> = FIRST.iter().map(|k| words(value, k).to_string()).collect();
    said.extend(all.iter()
        .filter(|(k, _)| !FIRST.contains(&k.as_str()) && !NOT_WORDS.contains(&k.as_str()))
        .filter_map(|(_, v)| v.as_str().map(String::from)));
    said.extend(all.get("qty").and_then(Value::as_u64).map(|n| format!("{n} pcs")));
    said.extend(all.get("minutes").and_then(Value::as_u64).map(|n| format!("{n} minutes")));
    said.extend(all.get("sen").and_then(Value::as_i64).map(|n| format!("RM {}.{:02}", n / 100, n % 100)));
    let said = said.iter().map(|s| s.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
    match all.get("done").or_else(|| all.get("paid")).and_then(Value::as_bool) {
        Some(done) if !said.is_empty() => format!("[{}] {said}", if done { "x" } else { " " }),
        _ => said,
    }
}

/// What someone wrote in the widgets of one screen, each under its name.
fn widgets(screen: &Value) -> String {
    let Some(settings) = screen.get("settings").and_then(Value::as_object) else { return String::new() };
    let laid: Vec<&str> = rows(screen, "panels").iter().filter_map(Value::as_array).flatten().filter_map(Value::as_str).collect();
    let mut keys: Vec<&String> = settings.keys().collect();
    keys.sort_by_key(|k| laid.iter().position(|l| l == k).unwrap_or(usize::MAX));
    keys.into_iter()
        .filter_map(|key| {
            let kind = key.split('-').next().filter(|k| WRITTEN.contains(k))?;
            let content = settings[key].get("content")?;
            let mut lines: Vec<String> = ["label", "name", "client", "ref", "question", "text", "date", "source", "next"].iter()
                .map(|k| words(content, k).trim().to_string())
                .collect();
            for list in ["items", "cards", "metrics", "entries", "books", "lines", "options"] {
                lines.extend(rows(content, list).iter().map(entry).filter(|e| !e.is_empty()).map(|e| format!("- {e}")));
            }
            lines.retain(|l| !l.is_empty());
            let name = Some(words(&settings[key], "title").trim()).filter(|t| !t.is_empty()).map_or_else(|| spoken(kind), String::from);
            (!lines.is_empty()).then(|| format!("## {name}\n{}", lines.join("\n")))
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn pages(config: &Config) -> Vec<Rc<Page>> {
    let place = |key: &str| config.order.iter().position(|k| k.as_str() == Some(key)).unwrap_or(usize::MAX);
    let mut all: Vec<(usize, Page)> = config.pages.0.iter()
        // The others are only how one of its built-in screens was laid out.
        .filter(|(key, page)| key.starts_with("page-") || !words(page, "note").trim().is_empty())
        .map(|(key, page)| {
            let title = Some(words(page, "title").trim()).filter(|t| !t.is_empty()).map_or_else(|| spoken(key), String::from);
            let within = Some(words(page, "parent")).filter(|p| p.starts_with("page-")).map(|p| id("page", p));
            (place(key), Page { id: id("page", key), title, text: words(page, "note").into(), within })
        })
        .collect();
    all.sort_by_key(|(place, _)| *place);
    let mut all: Vec<Page> = all.into_iter().map(|(_, page)| page).collect();
    let first = serde_json::json!({ "panels": config.panels, "settings": config.settings, "title": "Command centre" });
    let screens = config.pages.0.iter().map(|(key, page)| (key.as_str(), page)).chain([("", &first)]);
    for (key, screen) in screens {
        let text = widgets(screen);
        if !text.is_empty() {
            let (on, name) = (id("page", key), Some(words(screen, "title").trim()).filter(|t| !t.is_empty()));
            let title = format!("{} widgets", name.map_or_else(|| spoken(key), String::from));
            all.push(Page { id: id("widgets", key), title, text, within: all.iter().any(|p| p.id == on).then_some(on) });
        }
    }
    let kept: Vec<_> = rows(&config.assist, "memory").iter().map(|m| words(m, "text").trim()).filter(|t| !t.is_empty()).collect();
    if !kept.is_empty() {
        let text = kept.iter().map(|t| format!("- {}", t.replace('\n', " "))).collect::<Vec<_>>().join("\n");
        all.push(Page { id: id("assist", "memory"), title: "Memory".into(), text, within: None });
    }
    all.into_iter().map(Rc::new).collect()
}

fn database(old: Database) -> Rc<Table> {
    let field = |key: &str| if key == "title" { NAME } else { id("field", key) };
    let op = |op: &str| {
        Some(match op {
            "eq" => Op::Is,
            "neq" => Op::IsNot,
            "contains" => Op::Contains,
            "notContains" => Op::Lacks,
            "starts" => Op::Starts,
            "ends" => Op::Ends,
            "lt" => Op::Less,
            "lte" => Op::AtMost,
            "gt" => Op::More,
            "gte" => Op::AtLeast,
            "checked" => Op::Ticked,
            "unchecked" => Op::Unticked,
            "empty" => Op::Empty,
            "filled" => Op::Filled,
            _ => return None,
        })
    };
    let fields: Vec<Field> = old.fields.iter()
        .map(|f| {
            let kind = match f.kind.as_str() {
                "title" => Kind::Name,
                "number" => Kind::Number,
                "date" => Kind::Date,
                "checkbox" => Kind::Tick,
                "select" => Kind::Choice,
                "url" => Kind::Link,
                _ => Kind::Text,
            };
            Field { id: field(&f.id), name: f.name.clone(), kind, options: f.options.clone() }
        })
        .collect();
    let ticks: Vec<Id> = fields.iter().filter(|f| f.kind == Kind::Tick).map(|f| f.id).collect();
    let views = old.views.into_iter()
        .map(|v| {
            let layout = match v.layout.as_str() {
                "list" => Layout::List,
                "board" => Layout::Board,
                "calendar" => Layout::Calendar,
                _ => Layout::Table,
            };
            let by = if layout == Layout::Calendar { &v.date } else { &v.group };
            let mut filters: Vec<Filter> = v.filters.into_iter()
                .filter_map(|f| Some(Filter { field: field(&f.field), op: op(&f.op)?, value: f.value }))
                .collect();
            for f in filters.iter_mut().filter(|f| ticks.contains(&f.field)) {
                // A box was ticked, unticked or never touched. Here the last two are one.
                f.op = match f.op {
                    Op::Filled => Op::Ticked,
                    Op::Empty => Op::Unticked,
                    op => op,
                };
            }
            View {
                id: id("view", &v.id),
                name: v.name,
                layout,
                filters,
                any: v.mode == "any",
                sort: v.sort.iter().map(|s| Sort { field: field(&s.field), down: s.direction == "desc" }).collect(),
                hidden: v.hidden.iter().map(|h| field(h)).collect(),
                by: Some(by).filter(|b| !b.is_empty()).map(|b| field(b)),
            }
        })
        .collect();
    let records = old.rows.into_iter()
        .map(|r| {
            let cells = r.values.iter().map(|(k, v)| (field(k), flat(v))).filter(|(_, v)| !v.is_empty()).collect();
            Rc::new(Record { id: id("record", &r.id), cells })
        })
        .collect();
    Rc::new(Table { id: id("database", &old.id), name: old.name, fields, records, views })
}

/// A database made of rows with a cell for each column. Columns nobody used are left out.
struct Sheet {
    key: String,
    name: String,
    columns: Vec<Field>,
    records: Vec<Rc<Record>>,
}

impl Sheet {
    fn new(key: &str, name: &str, columns: &[(&str, Kind, &[&str])]) -> Sheet {
        let field = |(i, (name, kind, options)): (usize, &(&str, Kind, &[&str]))| {
            Field::new(if i == 0 { NAME } else { id(key, name) }, name, *kind, options)
        };
        Sheet { key: key.into(), name: name.into(), columns: columns.iter().enumerate().map(field).collect(), records: Vec::new() }
    }

    fn add(&mut self, old: &str, cells: &[String]) {
        let cells = self.columns.iter().zip(cells)
            .filter(|(_, words)| !words.is_empty())
            .map(|(field, words)| (field.id, words.clone()))
            .collect();
        self.records.push(Rc::new(Record { id: id(&self.key, old), cells }));
    }

    fn table(mut self, layouts: &[Layout]) -> Option<Rc<Table>> {
        if self.records.is_empty() {
            return None;
        }
        self.columns.retain(|f| f.id == NAME || self.records.iter().any(|r| !r.get(f.id).is_empty()));
        for field in self.columns.iter_mut().filter(|f| f.kind == Kind::Choice) {
            for record in &self.records {
                let words = record.get(field.id);
                if !words.is_empty() && !field.options.iter().any(|o| o == words) {
                    field.options.push(words.into());
                }
            }
        }
        let views = layouts.iter().map(|l| View::new(id(&self.key, l.name()), l.name(), *l)).collect();
        Some(Rc::new(Table { id: id(&self.key, ""), name: self.name, fields: self.columns, records: self.records, views }))
    }
}

/// What was "All work".
fn tasks(old: &[Value], studio: &Value) -> Option<Rc<Table>> {
    let mut sheet = Sheet::new("work", "Tasks", &[
        ("Name", Kind::Name, &[]),
        ("Status", Kind::Choice, &["To do", "Doing", "Done"]),
        ("Date", Kind::Date, &[]),
        ("List", Kind::Choice, &[]),
        ("Note", Kind::Text, &[]),
        ("Details", Kind::Text, &[]),
        ("More", Kind::Text, &[]),
        ("Belongs to", Kind::Text, &[]),
        ("Website", Kind::Link, &[]),
        ("Worksheet", Kind::Text, &[]),
    ]);
    for row in old {
        let key = words(row, "id");
        let stage = row.get("stage").and_then(Value::as_u64).unwrap_or(0).min(2) as usize;
        let parent = Some(words(row, "link")).filter(|l| !l.is_empty())
            .and_then(|l| old.iter().find(|r| words(r, "id") == l))
            .map_or("", |r| words(r, "title"));
        let website = rows(studio, "bookmarks").iter().find(|b| words(b, "id") == key).map_or("", |b| words(b, "url"));
        let date = Some(words(row, "date")).filter(|d| Day::read(d).is_some()).unwrap_or_default();
        sheet.add(key, &[
            words(row, "title").into(),
            ["To do", "Doing", "Done"][stage].into(),
            date.into(),
            spoken(words(row, "source")),
            words(row, "note").into(),
            words(row, "field").into(),
            words(row, "extra").into(),
            parent.into(),
            website.into(),
            row.get("sheet").and_then(|s| s.get("values")).map(flat).unwrap_or_default(),
        ]);
    }
    sheet.table(&[Layout::Table, Layout::Board, Layout::Calendar])
}

fn shop(retail: &Value) -> impl Iterator<Item = Rc<Table>> {
    let number = |v: &Value, key: &str| v.get(key).and_then(Value::as_i64);
    let whole = |v: &Value, key: &str| number(v, key).map(|n| n.to_string()).unwrap_or_default();
    // Prices were kept in sen.
    let money = |sen: i64| format!("{}{}.{:02}", if sen < 0 { "-" } else { "" }, sen.abs() / 100, sen.abs() % 100);
    let mut products = Sheet::new("products", "Products", &[
        ("Name", Kind::Name, &[]), ("Price (RM)", Kind::Number, &[]), ("Code", Kind::Text, &[]),
        ("Stock", Kind::Number, &[]), ("Order more at", Kind::Number, &[]),
    ]);
    for p in rows(retail, "products") {
        let price = number(p, "price").map(money).unwrap_or_default();
        products.add(&whole(p, "id"), &[words(p, "name").into(), price, words(p, "code").into(), whole(p, "stock"), whole(p, "min")]);
    }
    let mut sales = Sheet::new("sales", "Sales", &[
        ("Name", Kind::Name, &[]), ("Date", Kind::Date, &[]), ("Time", Kind::Text, &[]), ("Items", Kind::Text, &[]),
        ("Total (RM)", Kind::Number, &[]), ("Paid by", Kind::Choice, &[]), ("Reference", Kind::Text, &[]),
        ("Cancelled because", Kind::Text, &[]), ("Returned", Kind::Tick, &[]),
    ]);
    for s in rows(retail, "sales") {
        let lines = rows(s, "lines");
        let items: Vec<_> = lines.iter().map(|l| format!("{} × {}", whole(l, "qty"), words(l, "name"))).collect();
        let total = lines.iter().map(|l| number(l, "qty").unwrap_or(0).saturating_mul(number(l, "price").unwrap_or(0)))
            .fold(0, i64::saturating_add);
        sales.add(&whole(s, "id"), &[
            format!("Sale {}", whole(s, "id")), words(s, "date").into(), words(s, "time").into(), items.join(", "),
            money(total), spoken(words(s, "method")), words(s, "ref").into(), words(s, "voided").into(),
            s.get("returned").map(flat).unwrap_or_default(),
        ]);
    }
    const STAGES: [&str; 5] = ["New", "Contacted", "Trial", "Won", "Closed"];
    let mut leads = Sheet::new("leads", "Leads", &[
        ("Name", Kind::Name, &[]), ("Stage", Kind::Choice, &STAGES), ("Contact", Kind::Text, &[]),
        ("Source", Kind::Text, &[]), ("Note", Kind::Text, &[]),
    ]);
    for l in rows(retail, "leads") {
        let stage = STAGES[number(l, "stage").unwrap_or(0).clamp(0, 4) as usize];
        leads.add(&whole(l, "id"), &[
            words(l, "name").into(), stage.into(), words(l, "contact").into(), words(l, "source").into(), words(l, "note").into(),
        ]);
    }
    [products.table(&[Layout::Table]), sales.table(&[Layout::Table, Layout::Calendar]), leads.table(&[Layout::Table, Layout::Board])]
        .into_iter().flatten()
}

/// The small spreadsheets that belonged to tasks. Its first column gives a record its name.
fn sheets(studio: &Value, tasks: &[Value]) -> Vec<Rc<Table>> {
    const LETTERS: [&str; 16] = ["A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P"];
    rows(studio, "sheets").iter()
        .filter_map(|s| {
            let key = words(s, "id");
            let title = tasks.iter().find(|r| words(r, "id") == key).map_or("Sheet", |r| words(r, "title"));
            let columns = LETTERS.map(|l| (l, if l == "A" { Kind::Name } else { Kind::Text }, &[] as &[&str]));
            let mut sheet = Sheet::new(&format!("sheet {key}"), title, &columns);
            for (n, row) in rows(s, "cells").iter().enumerate() {
                let cells: Vec<String> = row.as_array().into_iter().flatten().map(flat).collect();
                if cells.iter().any(|c| !c.trim().is_empty()) {
                    sheet.add(&n.to_string(), &cells);
                }
            }
            sheet.table(&[Layout::Table])
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Clash, merge};

    const PAGE: &str = "page-0123456789abcdef0123456789abcdef";
    const INNER: &str = "page-fedcba9876543210fedcba9876543210";
    const DB: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    fn workspace(rows: &str) -> String {
        format!(r#"{{"format":"bengkel.workspace/3","title":"Kedai","starter":"blank","config":{{
            "sources":["launch_tasks"],"panels":[["sticky","checklist"],[],[]],"sample":false,
            "settings":{{"checklist":{{"title":"Opening","content":{{"items":[{{"label":"Lights","done":true}},{{"label":"Till","done":false}}],"entry":""}}}},
              "sticky":{{"content":{{"text":"Beli susu","colour":"lemon"}}}},"focus":{{"content":{{"minutes":25}}}}}},"railOrder":["{PAGE}"],
            "pages":{{
              "all":{{"panels":[[],[],[]]}},
              "{INNER}":{{"panels":[[],[],[]],"title":"Menu","parent":"{PAGE}","note":"- [ ] kopi\n[[Plan]]","capturedAt":5}},
              "{PAGE}":{{"panels":[[],["notepad"],[]],"title":"Plan","parent":"","note":"","kind":"folder","settings":{{
                "expenses":{{"content":{{"items":[{{"id":1,"name":"Paint","sen":1250,"date":"2026-12-16","project":"","paid":true}}]}}}},
                "notepad":{{"content":{{"text":"Bring the blue\nnotebook"}}}},"sticky-0123456789abcdef0123456789abcdef":{{"content":{{"text":""}}}}}}}}}},
            "databases":[{{"id":"{DB}","name":"Projects","fields":[
                {{"id":"title","name":"Task","type":"title","options":[]}},
                {{"id":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","name":"Status","type":"select","options":["To do","Done"]}},
                {{"id":"cccccccccccccccccccccccccccccccc","name":"Paid","type":"checkbox","options":[]}},
                {{"id":"dddddddddddddddddddddddddddddddd","name":"Due","type":"date","options":[]}}],
              "rows":[{rows}],
              "views":[{{"id":"eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee","name":"Open","type":"board","match":"any","hidden":["dddddddddddddddddddddddddddddddd"],
                "filters":[{{"field":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","op":"neq","value":"Done"}},{{"field":"cccccccccccccccccccccccccccccccc","op":"filled","value":""}}],
                "sort":[{{"field":"title","direction":"desc"}}],"group":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","date":""}}]}}],
            "rows":[{{"id":"work-1","title":"Buka kedai","source":"launch_tasks","stage":1,"day":2,"date":"2026-12-16","note":"Pagi","field":"","extra":"","link":""}},
              {{"id":"work-2","title":"Cat dinding","source":"launch_tasks","stage":2,"day":2,"date":"2026-12-17","note":"","field":"","extra":"","link":"work-1","sheet":{{"values":["12.50","","Two coats"],"done":[true,false,false]}}}}],
            "studio":{{"bookmarks":[{{"id":"work-1","url":"https://krackeddevs.com"}}],"sheets":[{{"id":"work-2","cells":[["Cat","3",""],["","",""]]}}]}},
            "retail":{{"products":[{{"id":1,"name":"Kopi","price":350,"code":"K1","stock":5,"min":2}}],
              "sales":[{{"id":7,"date":"2026-12-16","time":"09:30","method":"cash","ref":"","lines":[{{"id":1,"name":"Kopi","price":350,"qty":2}}],"voided":"","returned":false}}],
              "leads":[{{"id":3,"name":"Aina","stage":3,"contact":"","source":"","note":""}}]}},
            "assist":{{"memory":[{{"id":"m1","text":"Tutup\nSelasa"}}],"chat":[]}}}}}}"#)
    }

    fn row(n: usize) -> String {
        format!(r#"{{"id":"{n:032x}","values":{{"title":"Row {n}","bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb":"To do","cccccccccccccccccccccccccccccccc":{}}}}}"#, n % 2 == 1)
    }

    #[test]
    fn a_workspace_moves_over_with_everything_people_wrote() {
        let text = workspace(&[row(1), row(2)].join(","));
        let desk = read_old(&text).unwrap();
        let tree: Vec<_> = desk.tree().into_iter().map(|(d, p)| (d, p.title.as_str())).collect();
        assert_eq!(tree, [(0, "Plan"), (1, "Menu"), (1, "Plan widgets"), (0, "Command centre widgets"), (0, "Memory")]);
        assert_eq!(desk.page_called("Plan widgets").unwrap().text, "## Notepad\nBring the blue\nnotebook\n\n## Expenses\n- [x] Paint, 2026-12-16, RM 12.50");
        assert_eq!(desk.page_called("Command centre widgets").unwrap().text, "## Sticky\nBeli susu\n\n## Opening\n- [x] Lights\n- [ ] Till");
        assert_eq!(desk.page_called("menu").unwrap().text, "- [ ] kopi\n[[Plan]]");
        assert_eq!(desk.page_called("memory").unwrap().text, "- Tutup Selasa");
        let names: Vec<_> = desk.tables.iter().map(|t| (t.name.as_str(), t.records.len())).collect();
        assert_eq!(names, [("Projects", 2), ("Tasks", 2), ("Products", 1), ("Sales", 1), ("Leads", 1), ("Cat dinding", 1)]);
        let projects = &desk.tables[0];
        assert_eq!(projects.fields[0].name, "Task");
        let (view, paid) = (&projects.views[0], projects.fields[2].id);
        assert_eq!((view.layout, view.any, view.filters.len(), view.hidden.len(), view.by), (Layout::Board, true, 2, 1, Some(projects.fields[1].id)));
        assert_eq!((view.filters[1].op, projects.records[0].get(paid), projects.records[1].get(paid)), (Op::Ticked, YES, ""));
        assert_eq!(projects.show(view, ""), [1, 0]);
        let cells = |t: usize, r: usize| -> Vec<String> {
            let t = &desk.tables[t];
            t.fields.iter().map(|f| format!("{}={}", f.name, t.records[r].get(f.id))).collect()
        };
        assert_eq!(cells(1, 0), ["Name=Buka kedai", "Status=Doing", "Date=2026-12-16", "List=Launch tasks", "Note=Pagi", "Belongs to=", "Website=https://krackeddevs.com", "Worksheet="]);
        assert_eq!(cells(1, 1)[5..], ["Belongs to=Buka kedai", "Website=", "Worksheet=12.50, Two coats"]);
        assert_eq!(cells(2, 0), ["Name=Kopi", "Price (RM)=3.50", "Code=K1", "Stock=5", "Order more at=2"]);
        assert_eq!(cells(3, 0), ["Name=Sale 7", "Date=2026-12-16", "Time=09:30", "Items=2 × Kopi", "Total (RM)=7.00", "Paid by=Cash"]);
        assert_eq!(cells(4, 0), ["Name=Aina", "Stage=Won"]);
        assert_eq!(cells(5, 0), ["A=Cat", "B=3"]);
    }

    #[test]
    fn opening_it_twice_brings_it_once_and_it_saves_like_any_board() {
        let desk = read_old(&workspace(&row(1))).unwrap();
        let mut ids = Ids::new(1);
        let again = merge(&Desk::default(), &desk, &read_old(&workspace(&row(1))).unwrap(), Clash::KeepBoth, &mut ids);
        assert_eq!(again, desk);
        assert_eq!(crate::read(&crate::write(&desk)), Ok(desk));
    }

    fn in_parts(parts: &[(usize, usize)], count: usize) -> String {
        let mut text = format!("{{\"format\":\"bengkel.workspace/4\",\"batches\":[\n{{\"data\":{},\"tables\":[{{\"index\":0,\"count\":{count}}}]}}\n", workspace(""));
        for (offset, n) in parts {
            let rows: Vec<_> = (*offset..offset + n).map(row).collect();
            text += &format!(",{{\"index\":0,\"offset\":{offset},\"rows\":[{}]}}\n", rows.join(","));
        }
        text + "]}\n"
    }

    #[test]
    fn a_large_workspace_comes_in_parts() {
        let desk = read_old(&in_parts(&[(0, 100), (100, 25)], 125)).unwrap();
        assert_eq!((desk.tables[0].records.len(), desk.tables[0].records[124].name()), (125, "Row 124"));
        for bad in [in_parts(&[(0, 100)], 125), in_parts(&[(0, 100), (0, 25)], 125), in_parts(&[(100, 25), (0, 100)], 125), in_parts(&[(0, 126)], 125)] {
            assert_eq!(read_old(&bad), Err(Unreadable::Damaged));
        }
    }

    #[test]
    fn what_it_is_not_is_said() {
        let text = workspace("");
        assert_eq!(read_old("{}"), Err(Unreadable::NotABoard));
        assert_eq!(read_old(&crate::write(&Desk::default())), Err(Unreadable::NotABoard));
        assert_eq!(read_old(&text[..text.len() - 5]), Err(Unreadable::Damaged));
        assert_eq!(read_old(&text.replace("workspace/3", "workspace/9")), Err(Unreadable::Newer));
        assert_eq!(read_old(&text.replace("\"config\"", "\"other\"")), Err(Unreadable::Damaged));
        assert!(is_old(&text[..60]) && !is_old("hello"));
    }
}
