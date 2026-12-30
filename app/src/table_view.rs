//! A database on the screen: as a table, a list, a board with columns, or a calendar.

use std::rc::Rc;

use bengkel_kit::{bar, icon_tool, icons, main_tool, theme::*};
use bengkel_model::{Day, Field, Id, Kind, Layout, MONTHS, Record, Table, days_in, words};
use rune::{
    Align, Color, Cursor, El, Key, Link, PayloadHover, PayloadHoverPhase, Tx, col, el, icon, memo, row, text, text_input,
};
use rune_kit::{Kit, Menu, MenuItem, Placement};

use crate::controls::{faded, layout_icon, link_row, quiet};
use crate::device;
use crate::pages::named;
use crate::places::Side;
use crate::state::State;
use crate::tables::{Sheet, Slot, shown_as};
use crate::things::tick_box;

const ROW: f32 = 44.0;
const PAD: f32 = 16.0;

/// The colour of a thing to choose from: that of its word where it is a common one, else by its turn.
pub fn tone(field: &Field, words: &str) -> Color {
    match words.trim().to_lowercase().as_str() {
        "to do" | "todo" | "not started" | "new" => blue(),
        "doing" | "in progress" | "active" => leaf(),
        "waiting" | "blocked" | "late" => red(),
        "done" | "closed" | "finished" => ink_2(),
        _ => {
            let turns = [amber(), blue(), leaf(), violet(), pink(), red()];
            turns[field.options.iter().position(|o| o == words).unwrap_or(0) % turns.len()]
        }
    }
}

/// A choice on its own tint, cut short where it doesn't fit.
pub fn chip(words: &str, color: Color) -> El {
    el().h(24.0).px(8.0).items_center().radius(7.0).fill(bengkel_kit::chip_fill(color)).max_w_full().min_w(0.0)
        .child(text(words.to_string()).font(SMALL).color(color).truncate().shrink())
}

pub fn table(s: &State, k: &Kit, layer: &mut Vec<El>, [w, h]: [f32; 2], narrow: bool) -> El {
    let Some(sheet) = &s.look.sheet else { return el() };
    let content = match sheet.view().layout {
        _ if sheet.shown.is_empty() && sheet.view().layout != Layout::Calendar && sheet.columns.len() < 2 => nothing(sheet),
        Layout::Table => rows(sheet, w),
        Layout::List => list(sheet),
        Layout::Board => board(sheet, s.over),
        Layout::Calendar => calendar(s, sheet, w, h, narrow),
    };
    col().key("database").w_full().h_full().child(top(s, sheet, k, layer, narrow)).child(content.grow(1.0).min_h(0.0))
}

/// The name, the views, and a field to search in.
fn top(s: &State, sheet: &Sheet, k: &Kit, layer: &mut Vec<El>, narrow: bool) -> El {
    let slot = |slot: Slot| s.lines.get(&slot).map(|l| &l.edit);
    let name = slot(Slot::TableName).map(|edit| {
        text_input(edit, TABLE_TITLE).key(Slot::TableName.key()).label("Name of the database").placeholder("Name", muted())
            .color(ink()).caret(green(), green().alpha(0.3)).single_line().h(44.0).px(4.0).py(8.0).radius(10.0)
            .hover_fill(panel()).grow(1.0).min_w(0.0)
            .on_edit_opt(|s: &mut State| s.line(Slot::TableName))
            .on_input_change(|s: &mut State, tx| s.typed(Slot::TableName, tx))
            .on_submit(|_: &mut State, tx| tx.focus("database", false))
    });
    let search = slot(Slot::Search).map(|edit| {
        let field = text_input(edit, WORDS).key(Slot::Search.key()).label("Search in this database")
            .placeholder("Search", muted()).color(ink()).caret(green(), green().alpha(0.3)).single_line()
            .h(44.0).py(12.0).grow(1.0).min_w(0.0)
            .on_edit_opt(|s: &mut State| s.line(Slot::Search))
            .on_input_change(|s: &mut State, tx| s.typed(Slot::Search, tx));
        row().h(44.0).px(12.0).gap(8.0).items_center().radius(10.0).fill(panel()).border(1.0, line_2())
            .w(if narrow { 132.0 } else { 220.0 })
            .child(icon(&icons::SEARCH, 18.0).color(muted())).child(field)
    });
    let tabs = sheet.table.views.iter().map(|v| {
        let (id, on) = (v.id, v.id == sheet.view);
        row().key(format!("view-{id}")).role("tab").label(named(&v.name)).checked(on).focusable(true).h(44.0).px(12.0)
            .gap(8.0).items_center().radius(10.0).fill(if on { raised() } else { Color::TRANSPARENT }).hover_fill(raised())
            .cursor(Cursor::Pointer).motion(SNAPPY).press_on_return()
            .on_press(move |s: &mut State, tx: &mut Tx| s.show_view(id, tx))
            .child(icon(layout_icon(v.layout), 18.0).color(if on { green() } else { muted() }))
            .child(text(named(&v.name)).font(CARD_TITLE).color(if on { ink() } else { ink_2() }))
    });
    let mut add = Menu::new("add-view").label("Another view of these records").min_width(200.0)
        .open_state(&s.view_menu, |s: &mut State| &mut s.view_menu)
        .trigger(icon_tool("add-view-button", "Another view of these records", &icons::PLUS).fill(Color::TRANSPARENT));
    for layout in Layout::ALL {
        add = add.item(MenuItem::new(layout.name()).lead(icon(layout_icon(layout), 20.0).color(green()))
            .on_select_tx(move |s: &mut State, tx: &mut Tx| s.add_view(layout, tx)));
    }
    let add = add.build(k, layer);
    col().key("table-top").w_full().px(PAD).pb(8.0).gap(4.0)
        .child(row().w_full().gap(10.0).items_center().children(name).children(search))
        .child(row().key("views").role("tablist").label("Views").w_full().scroll_x()
            .child(row().gap(4.0).items_center().children(tabs).child(add)))
}

fn nothing(sheet: &Sheet) -> El {
    let (words, more) = if sheet.table.records.is_empty() {
        ("Nothing here yet", "Add a record to begin.")
    } else {
        ("Nothing found", "No record fits this view and what you search for.")
    };
    col().key("no-records").w_full().center().gap(6.0).pb(120.0)
        .child(text(words).font(TITLE).color(ink())).child(text(more).font(WORDS).color(ink_2()))
}

/// A record as a screen reader says it.
fn spoken(table: &Table, record: &Record, fields: &[&Field]) -> String {
    let rest = fields.iter().filter(|f| !record.get(f.id).is_empty())
        .map(|f| if f.kind == Kind::Tick { format!(" {}.", f.name) } else { format!(" {}: {}.", f.name, shown_as(f, record.get(f.id))) });
    let _ = table;
    format!("{}.{}", named(record.name()), rest.collect::<String>())
}

/// Up and Down go from record to record.
fn step(sheet_key: &'static str) -> impl Fn(&mut State, Id, &Key, &mut Tx) -> bool + Copy {
    move |s, id, key, tx| {
        let Some(sheet) = &s.look.sheet else { return false };
        let by = match key {
            Key::Up => -1,
            Key::Down => 1,
            _ => return false,
        };
        let at = sheet.shown.iter().position(|i| sheet.table.records[*i].id == id).map_or(0, |i| i as isize + by);
        if let Some(next) = usize::try_from(at).ok().and_then(|i| sheet.record(i)) {
            tx.scroll_into_view_in(sheet_key, format!("record-{}", next.id));
            tx.focus_when_shown(format!("record-{}", next.id), true);
        }
        true
    }
}

fn record_key(s: &State, i: usize) -> std::borrow::Cow<'_, str> {
    s.look.sheet.as_ref().and_then(|sheet| sheet.record(i)).map_or("gone".into(), |r| format!("record-{}", r.id).into())
}

/// Anything of a record that opens it.
fn opens(e: El, record: &Record, words: String, sheet_key: &'static str) -> El {
    let id = record.id;
    let step = step(sheet_key);
    e.key(format!("record-{id}")).role("button").label(words).focusable(true).cursor(Cursor::Pointer).motion(SNAPPY)
        .press_on_return().focus_ring(2.0, -2.0, green_bright())
        .on_press(move |s: &mut State, tx: &mut Tx| s.open_record(id, None, tx))
        .on_key(move |s: &mut State, e, tx| step(s, id, &e.key, tx))
}

// ---- Table -------------------------------------------------------------------------------------

fn width(kind: Kind) -> f32 {
    match kind {
        Kind::Name => 240.0,
        Kind::Text | Kind::Link => 190.0,
        Kind::Choice => 150.0,
        Kind::Date => 128.0,
        Kind::Number => 116.0,
        Kind::Tick => 104.0,
    }
}

fn rows(sheet: &Sheet, room: f32) -> El {
    let view = sheet.view();
    let fields: Vec<&Field> = sheet.table.shown(view).collect();
    let rest: f32 = fields.iter().map(|f| width(f.kind)).sum();
    // The names get what is left over, and on a phone no more than leaves room for the rest.
    let first = (room - rest - 2.0 * PAD).max(if room < 560.0 { 172.0 } else { width(Kind::Name) }).min(560.0);
    let all = first + rest + 2.0 * PAD;
    let head = |f: &Field, w: f32| {
        let (id, sort) = (f.id, view.sort.iter().find(|s| s.field == f.id));
        let sign = sort.map(|s| icon(&icons::OPENED, 14.0).color(green()).rotate(if s.down { 0.0 } else { std::f32::consts::PI }));
        let order = sort.map_or("", |s| if s.down { ", last first" } else { ", first first" });
        let e = row().key(format!("head-{id}"));
        let e = if f.kind == Kind::Number { e.justify_end() } else { e };
        e.role("button").label(format!("Put in order of {}{order}", f.name)).focusable(true)
            .w(w).h(40.0).px(10.0).gap(4.0).items_center().fill(bg()).hover_fill(panel_2()).cursor(Cursor::Pointer)
            .focus_ring(2.0, -2.0, green_bright()).press_on_return()
            .on_press(move |s: &mut State, tx: &mut Tx| s.sort_by(id, tx))
            .child(text(f.name.clone()).font(SMALL).color(if sort.is_some() { ink() } else { muted() }).truncate().shrink()).children(sign)
    };
    let name = &sheet.table.fields[0];
    let head = row().key("heads").w(all).px(PAD).fill(bg()).sticky_top(0.0)
        .child(head(name, first).sticky_left(0.0)).children(fields.iter().map(|f| head(f, width(f.kind))));
    let count = sheet.shown.len();
    let body = col().key("rows").w(all).virtual_rows(count, ROW, record_key, move |s: &State, i| table_row(s, i, first))
        .virtual_rows_version((sheet.table.id, sheet.turn));
    col().key("table").w_full().scroll_xy().scroll_margin_sides([44.0, 12.0, 112.0, 0.0])
        .child(col().w(all).pb(120.0).child(head).child(body))
}

fn table_row(s: &State, i: usize, first: f32) -> El {
    let Some((sheet, record)) = s.look.sheet.as_ref().and_then(|sheet| Some((sheet, sheet.record(i)?))) else { return el().h(ROW) };
    let open = s.here.side == Some(Side::Record(record.id));
    let fields: Vec<&Field> = sheet.table.shown(sheet.view()).collect();
    memo(format!("record-{}", record.id), (record, &fields, first.to_bits(), open, look()), || {
        let id = record.id;
        let ground = if open { raised() } else { bg() };
        let name = record.name().trim();
        // The name stays in place above the rest, so it has a part of the line of its own.
        let under = |from: f32| el().pin(Some(from), None, Some(0.0), Some(0.0)).h(1.0).fill(line()).inert();
        let lead = row().w(first + PAD).h(ROW).pl(PAD + 10.0).pr(10.0).items_center().fill(ground).sticky_left(0.0)
            .child(text(named(name)).font(CARD_TITLE).color(if name.is_empty() { muted() } else { ink() }).truncate().shrink())
            .child(under(PAD));
        let cells = fields.iter().map(|f| {
            el().w(width(f.kind)).h(ROW).px(10.0).items_center().child(cell(id, f, record.get(f.id)))
        });
        let ticks = fields.iter().any(|f| f.kind == Kind::Tick);
        let line = row().w_full().h(ROW).items_center().fill(ground).hover_fill(panel_2());
        opens(line, record, spoken(&sheet.table, record, &fields), "table")
            .role(if ticks { "group" } else { "button" })
            .child(lead).children(cells)
            .child(under(0.0))
    })
}

fn cell(record: Id, f: &Field, held: &str) -> El {
    match f.kind {
        Kind::Tick => {
            let (id, on) = (f.id, !held.is_empty());
            el().key(format!("tick-{record}-{id}")).role("checkbox").label(f.name.clone()).checked(on).focusable(true)
                .size(44.0, 44.0).ml(-10.0).center().radius(10.0).hover_fill(raised()).cursor(Cursor::Pointer).press_on_return()
                .on_press(move |s: &mut State, tx: &mut Tx| s.tick_cell(record, id, tx)).child(tick_box(on))
        }
        _ if held.is_empty() => el(),
        Kind::Choice => chip(held, tone(f, held)),
        Kind::Number => text(held.to_string()).font(NUMBER).color(ink()).truncate().w_full().align(Align::End),
        Kind::Date => text(shown_as(f, held)).font(NUMBER).color(ink_2()).truncate().shrink(),
        Kind::Link => match words::web(held) {
            Some(address) => text(held.to_string()).font(WORDS).color(blue()).truncate().shrink()
                .link(Link::new(0..held.len(), address)).on_link(State::follow_link),
            None => text(held.to_string()).font(WORDS).color(ink_2()).truncate().shrink(),
        },
        _ => text(held.lines().next().unwrap_or_default().to_string()).font(WORDS).color(ink_2()).truncate().shrink(),
    }
}

// ---- List --------------------------------------------------------------------------------------

fn list(sheet: &Sheet) -> El {
    col().key("list").w_full().scroll(Default::default()).scroll_margin_sides([8.0, 0.0, 112.0, 0.0])
        .child(col().w_full().items_center().pb(120.0).child(
            col().key("list-rows").w_full().max_w(860.0).px(PAD).virtual_rows(sheet.shown.len(), 66.0, record_key, list_row)
                .virtual_rows_version((sheet.table.id, sheet.turn))))
}

fn list_row(s: &State, i: usize) -> El {
    let Some((sheet, record)) = s.look.sheet.as_ref().and_then(|sheet| Some((sheet, sheet.record(i)?))) else { return el() };
    let fields: Vec<&Field> = sheet.table.shown(sheet.view()).collect();
    let open = s.here.side == Some(Side::Record(record.id));
    let line = col().w_full().min_h(56.0).px(14.0).py(10.0).gap(5.0).justify_center().radius(12.0)
        .fill(if open { raised() } else { panel() }).hover_fill(raised());
    el().w_full().pb(8.0).child(opens(line, record, spoken(&sheet.table, record, &fields), "list").children(summary(record, &fields)))
}

/// A record in a few words: its name, then what else is known.
fn summary(record: &Rc<Record>, fields: &[&Field]) -> Vec<El> {
    let name = record.name().trim();
    let title = text(named(name)).font(CARD_TITLE).color(if name.is_empty() { muted() } else { ink() }).w_full().max_lines(2);
    let more = fields.iter().filter(|f| !record.get(f.id).is_empty()).map(|f| {
        let held = record.get(f.id);
        match f.kind {
            Kind::Choice => chip(held, tone(f, held)),
            Kind::Tick => row().gap(4.0).items_center().child(icon(&icons::CHECK, 14.0).color(green()))
                .child(text(f.name.clone()).font(SMALL).color(ink_2())),
            _ => text(shown_as(f, held.lines().next().unwrap_or_default())).font(SMALL).color(ink_2()).truncate().max_w(240.0),
        }
    });
    let more: Vec<El> = more.collect();
    let more = (!more.is_empty()).then(|| row().w_full().flex_wrap().gap(8.0).items_center().children(more));
    [Some(title), more].into_iter().flatten().collect()
}

// ---- Board -------------------------------------------------------------------------------------

/// A record on its way to another column.
#[derive(Clone, Copy)]
struct Carried(Id);

/// `over`: the column someone holds a record above.
fn board(sheet: &Sheet, over: Option<usize>) -> El {
    let Some(by) = sheet.table.by(sheet.view()) else { return no_field("a choice or a checkbox", "columns") };
    let columns = sheet.columns.iter().enumerate()
        // Nobody misses a column for what has no choice while everything has one.
        .filter(|(_, (name, all))| !(name.is_empty() && all.is_empty() && by.kind != Kind::Tick))
        .map(|(i, (name, all))| {
            let (field, value) = (by.id, name.clone());
            let color = if name.is_empty() { muted() } else { tone(by, name) };
            let title = match (by.kind, name.as_str()) {
                (Kind::Tick, "") => format!("Not {}", by.name.to_lowercase()),
                (Kind::Tick, _) => by.name.clone(),
                (_, "") => format!("No {}", by.name.to_lowercase()),
                (_, name) => name.to_string(),
            };
            let head = row().w_full().h(44.0).pl(4.0).gap(8.0).items_center()
                .child(chip(&title, color)).child(text(all.len().to_string()).font(NUMBER).color(muted()))
                .child(el().grow(1.0))
                .child(icon_tool(format!("add-to-{i}"), format!("Add a record to {title}"), &icons::PLUS).fill(Color::TRANSPARENT)
                    .on_press({
                        let value = value.clone();
                        move |s: &mut State, tx: &mut Tx| s.add_record(vec![(field, value.clone())], tx)
                    }));
            let cards = col().key(format!("cards-{i}")).w_full().virtual_rows(all.len(), 74.0,
                    move |s: &State, n| column_record(s, i, n).map_or("gone".into(), |r| format!("record-{}", r.id).into()),
                    move |s: &State, n| card(s, i, n))
                .virtual_rows_version((sheet.table.id, sheet.turn));
            let drop = value.clone();
            let over = over == Some(i);
            col().key(format!("column-{i}")).role("group").label(format!("{title}, {}", all.len())).w(272.0).h_full()
                .px(8.0).pb(4.0).radius(RADIUS).motion(SNAPPY).fill(if over { panel().mix(green(), 0.03) } else { panel() })
                .border(1.0, if over { green() } else { line() })
                .on_payload_hover(move |s: &mut State, h: &PayloadHover, tx| {
                    let now = match h.phase() {
                        PayloadHoverPhase::Leave => s.over.filter(|c| *c != i),
                        _ => Some(i),
                    };
                    if now == s.over { tx.live_only() } else { s.over = now }
                })
                .on_payload_drop_as(move |s: &mut State, Carried(id): &Carried, _, tx| {
                    s.over = None;
                    s.set_cell(*id, field, &drop, tx);
                })
                .child(head)
                .child(col().w_full().grow(1.0).min_h(0.0).scroll(Default::default()).child(cards))
        });
    el().key("columns").w_full().pb(84.0).child(
        el().w_full().h_full().scroll_x().scroll_x_wheel(true)
            .child(row().h_full().px(PAD).gap(12.0).children(columns)))
}

fn column_record(s: &State, column: usize, n: usize) -> Option<&Rc<Record>> {
    let sheet = s.look.sheet.as_ref()?;
    sheet.table.records.get(*sheet.columns.get(column)?.1.get(n)?)
}

fn card(s: &State, column: usize, n: usize) -> El {
    let (Some(sheet), Some(record)) = (&s.look.sheet, column_record(s, column, n)) else { return el() };
    let by = sheet.table.by(sheet.view()).map(|f| f.id);
    let fields: Vec<&Field> = sheet.table.shown(sheet.view()).filter(|f| Some(f.id) != by).collect();
    let open = s.here.side == Some(Side::Record(record.id));
    let (id, name) = (record.id, named(record.name()));
    let box_ = col().w_full().px(12.0).py(10.0).gap(6.0).radius(10.0).fill(if open { raised() } else { panel_2() })
        .border(1.0, if open { green() } else { line_2() }).hover_border(muted());
    el().w_full().pb(8.0).child(opens(box_, record, spoken(&sheet.table, record, &fields), "columns")
        .drag_payload(Carried(id)).drag_preview(move |_: &State| carried(&name))
        .children(summary(record, &fields)))
}

/// What follows the pointer while a record is dragged.
fn carried(name: &str) -> El {
    bengkel_kit::over(row(), raised()).h(44.0).px(14.0).items_center().radius(10.0).border(1.0, green())
        .child(text(name.to_string()).font(CARD_TITLE).color(ink()).truncate().max_w(220.0))
}

/// A view that has nothing to go by yet.
fn no_field(what: &str, of: &str) -> El {
    col().key("no-field").w_full().center().gap(12.0).px(24.0).pb(120.0)
        .child(text("One field is missing").font(TITLE).color(ink()))
        .child(text(format!("This view has its {of} from {what}. Add a field like that to see your records here."))
            .font(WORDS).color(ink_2()).align(Align::Center).wrap().max_w(360.0))
        .child(main_tool("missing-field", "Add a field").child(text("Add a field").font(CARD_TITLE).color(on_green()))
            .on_press(|s: &mut State, tx: &mut Tx| s.beside(Some(Side::Fields), tx)))
}

// ---- Calendar ----------------------------------------------------------------------------------

fn calendar(s: &State, sheet: &Sheet, w: f32, h: f32, narrow: bool) -> El {
    let Some(by) = sheet.table.by(sheet.view()) else { return no_field("a date", "days") };
    let (year, month) = s.month();
    let today = device::today();
    let turn = |key: &'static str, name: &'static str, i, by: i32| {
        icon_tool(key, name, i).fill(Color::TRANSPARENT).on_press(move |s: &mut State| s.turn_month(by))
    };
    let head = row().w_full().h(44.0).items_center().gap(4.0)
        .child(text(format!("{} {year}", MONTHS[month as usize - 1])).key("month").font(CARD_TITLE).color(ink()).pl(6.0).grow(1.0))
        .child(turn("month-before", "The month before", &icons::LEFT, -1))
        .child(quiet("month-today", "Today", &icons::CALENDAR).on_press(|s: &mut State| {
            s.month = None;
            s.day = Some(device::today());
        }))
        .child(turn("month-after", "The month after", &icons::RIGHT, 1));
    let cell_w = ((w - 2.0 * PAD) / 7.0).floor();
    let before = Day::new(year, month, 1).map_or(0, Day::weekday);
    let days = days_in(year, month);
    let weeks = (before + days).div_ceil(7);
    let cell_h = if narrow { 52.0 } else { ((h - 300.0) / weeks as f32).clamp(92.0, 150.0).floor() };
    let names = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].map(|n| {
        text(n).font(SMALL).color(muted()).w(cell_w).align(Align::Center)
    });
    let week = |n: u32| {
        row().children((0..7).map(|i| {
            let day = (n * 7 + i + 1).checked_sub(before).and_then(|d| Day::new(year, month, d));
            el().size(cell_w, cell_h).center().children(day.map(|d| day_cell(s, sheet, d, d == today, [cell_w, cell_h], narrow)))
        }))
    };
    let grid = col().key("month-grid").role("grid").label(format!("{} {year}", MONTHS[month as usize - 1]))
        .children((0..weeks).map(week));
    let without = sheet.shown.iter().filter(|i| Day::read(sheet.table.records[**i].get(by.id)).is_none()).count();
    let without = (without > 0).then(|| {
        let words = format!("{without} without a date {} not shown here", if without == 1 { "is" } else { "are" });
        text(words).font(SMALL).color(muted()).pt(12.0).pl(6.0)
    });
    col().key("calendar").w_full().scroll(Default::default()).scroll_margin_sides([16.0, 0.0, 112.0, 0.0]).child(
        col().w_full().px(PAD).pb(120.0).child(head).child(row().h(28.0).items_center().children(names)).child(grid)
            .children(s.day.filter(|d| (d.year, d.month) == (year, month)).map(|d| on_day(sheet, by, d))).children(without))
}

fn day_cell(s: &State, sheet: &Sheet, day: Day, today: bool, [w, h]: [f32; 2], narrow: bool) -> El {
    let all = sheet.days.get(&day).map_or(&[][..], Vec::as_slice);
    let on = s.day == Some(day);
    let number = el().size(26.0, 26.0).center().radius(13.0).fill(if today { green() } else { Color::TRANSPARENT })
        .child(text(day.day.to_string()).font(NUMBER).color(if today { on_green() } else { ink_2() }));
    let count = match all.len() {
        0 => "nothing".into(),
        1 => "1 record".into(),
        n => format!("{n} records"),
    };
    let e = col().key(format!("day-{}", day.day)).role("gridcell").label(format!("{} {}, {count}", day.day, MONTHS[day.month as usize - 1]))
        .checked(on).focusable(true).size(w - 4.0, h - 4.0).padding(if narrow { 3.0 } else { 6.0 }).gap(3.0).radius(10.0)
        .fill(if on { raised() } else { panel() }).border(1.0, if on { green() } else { Color::TRANSPARENT })
        .hover_fill(raised()).cursor(Cursor::Pointer).motion(SNAPPY).press_on_return().clip_soft(0.0)
        .focus_ring(2.0, -2.0, green_bright())
        .on_press(move |s: &mut State, tx: &mut Tx| {
            s.day = if s.day == Some(day) { None } else { Some(day) };
            if s.day.is_some() {
                // What is on it opens under the month, which is often further down than the screen.
                tx.scroll_into_view("on-day");
            }
        });
    if narrow {
        let dots = all.iter().take(4).map(|_| el().size(5.0, 5.0).radius(2.5).fill(green()));
        return e.items_center().child(number).child(row().gap(3.0).h(6.0).children(dots));
    }
    let room = (((h - 42.0) / 25.0).floor() as usize).max(1);
    let shown = if all.len() > room { room - 1 } else { all.len() };
    let names = all[..shown].iter().map(|i| {
        let r = &sheet.table.records[*i];
        let id = r.id;
        el().key(format!("on-{id}")).role("button").label(named(r.name())).focusable(true).w_full().h(22.0).px(7.0).items_center()
            .radius(6.0).fill(green().alpha(0.14)).hover_fill(green().alpha(0.26)).cursor(Cursor::Pointer).press_on_return()
            .on_press(move |s: &mut State, tx: &mut Tx| s.open_record(id, None, tx))
            .child(text(named(r.name())).font(SMALL).color(ink()).truncate().shrink())
    });
    let more = (shown < all.len()).then(|| text(format!("{} more", all.len() - shown)).font(SMALL).color(muted()).pl(7.0));
    e.child(number).children(names).children(more)
}

/// Everything on the day someone pressed.
fn on_day(sheet: &Sheet, by: &Field, day: Day) -> El {
    let names = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
    let title = format!("{} {} {}", names[day.weekday() as usize], day.day, MONTHS[day.month as usize - 1]);
    let field = by.id;
    let rows = sheet.days.get(&day).into_iter().flatten().map(|i| {
        let r = &sheet.table.records[*i];
        let id = r.id;
        link_row(format!("day-record-{id}"), &icons::ROWS, &named(r.name()))
            .on_press(move |s: &mut State, tx: &mut Tx| s.open_record(id, None, tx))
    });
    bengkel_kit::over(col().key("on-day"), panel()).role("group").label(title.clone()).w_full().mt(12.0).px(10.0).py(8.0).radius(RADIUS)
        .child(row().w_full().items_center().gap(8.0)
            .child(text(title).font(CARD_TITLE).color(ink()).pl(10.0).grow(1.0))
            .child(quiet("add-on-day", "Add", &icons::PLUS)
                .on_press(move |s: &mut State, tx: &mut Tx| s.add_record(vec![(field, day.write())], tx))))
        .children(rows)
}

// ---- The bar under it --------------------------------------------------------------------------

pub fn table_bar(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let conditions = s.look.sheet.as_ref().map_or(0, |sheet| sheet.view().filters.len());
    let view = icon_tool("this-view", "This view: conditions, order and fields", &icons::SLIDERS)
        .on_press(|s: &mut State, tx: &mut Tx| {
            let side = if s.here.side == Some(Side::View) { None } else { Some(Side::View) };
            s.beside(side, tx);
        });
    let view = if conditions == 0 { view } else {
        view.child(text(conditions.to_string()).font(NUMBER).color(green()))
    };
    let more = Menu::new("table-more").label("More about this database").placement(Placement::TopEnd).min_width(240.0)
        .open_state(&s.place_menu, |s: &mut State| &mut s.place_menu)
        .trigger(icon_tool("table-more-button", "More about this database", &icons::MORE))
        .item(MenuItem::new("Fields").lead(icon(&icons::TABLE, 20.0).color(ink_2()))
            .on_select_tx(|s: &mut State, tx: &mut Tx| s.beside(Some(Side::Fields), tx)))
        .item(MenuItem::new("Download for a spreadsheet").lead(icon(&icons::DOWN, 20.0).color(ink_2()))
            .on_select(State::download_view))
        .separator()
        .item(MenuItem::new("Remove this database").danger(true).lead(icon(&icons::BIN, 20.0).color(red()))
            .on_select_tx(State::remove_table))
        .build(k, layer);
    bar("table-tools", "Database tools")
        .child(faded(icon_tool("undo", "Undo", &icons::UNDO), s.board.can_undo()).on_press(State::undo))
        .child(faded(icon_tool("redo", "Do again", &icons::REDO), s.board.can_redo()).on_press(State::redo))
        .child(view).child(more)
        .child(main_tool("add-record", "Add a record").child(icon(&icons::PLUS, 20.0).color(on_green()))
            .child(text("New").font(CARD_TITLE).color(on_green()))
            .on_press(|s: &mut State, tx: &mut Tx| {
                // On a calendar it lies on the day that was pressed.
                let on = s.look.sheet.as_ref().filter(|sheet| sheet.view().layout == Layout::Calendar)
                    .and_then(|sheet| Some((sheet.table.by(sheet.view())?.id, s.day?.write())));
                s.add_record(on.into_iter().collect(), tx);
            }))
}
