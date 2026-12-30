//! What opens beside a database: one record, how a view shows them, or the fields they have.

use bengkel_kit::{icon_tool, icons, theme::*, tool};
use bengkel_model::{Field, Id, Kind, Layout, NAME, Record, Sort, Table, View, words};
use rune::{Color, Cursor, El, InputMode, Tx, col, el, icon, row, text, text_input};
use rune_kit::{DateField, DateValue, Kit, SegmentedControl};

use crate::controls::{layout_icon, pick, quiet, small_heading, switch};
use crate::device;
use crate::pages::named;
use crate::places::Side;
use crate::state::State;
use crate::table_view::tone;
use crate::tables::{Slot, day_of};

pub fn side(s: &State, k: &Kit, layer: &mut Vec<El>) -> Option<El> {
    let sheet = s.look.sheet.as_ref()?;
    let (table, view) = (&*sheet.table, sheet.view());
    let (name, key, foot, parts): (&str, &str, Option<El>, Vec<El>) = match s.here.side? {
        Side::Record(id) => ("Record", "record", Some(record_foot(id)), record(s, table, table.record(id)?, k, layer)),
        Side::View => ("This view", "this-view-panel", None, view_parts(s, table, view, k, layer)),
        Side::Fields => ("Fields", "fields", None, fields(s, table, k, layer)),
    };
    let done = tool("side-done", format!("Close {name}")).fill(raised()).child(text("Done").font(CARD_TITLE).color(ink()))
        .on_press(|s: &mut State, tx: &mut Tx| s.beside(None, tx));
    let head = row().w_full().h(60.0).pl(18.0).pr(8.0).gap(8.0).items_center()
        .child(text(name.to_string()).font(TITLE).color(ink()).role("heading").level(2).grow(1.0))
        .children(foot).child(done);
    Some(bengkel_kit::over(col().key(format!("side-{key}")), panel()).role("group").label(name.to_string()).no_window_drag().w_full().h_full()
        .radius(RADIUS).clip_rounded(RADIUS)
        .on_escape(|s: &mut State, tx| { s.put_down(tx); })
        .child(head)
        .child(col().key(format!("side-{key}-parts")).w_full().grow(1.0).min_h(0.0).scroll(Default::default())
            .scroll_margin_sides([12.0, 0.0, 24.0, 0.0])
            .child(col().w_full().px(18.0).pt(2.0).pb(28.0).gap(18.0).children(parts))))
}

pub fn labelled(name: &str, control: El) -> El {
    col().w_full().gap(6.0).child(text(name.to_string()).font(SMALL).color(ink_2()).truncate()).child(control)
}

fn slot_field(s: &State, slot: Slot, label: &str, hint: &'static str) -> El {
    let Some(line) = s.lines.get(&slot) else { return el() };
    text_input(&line.edit, FIELD).key(slot.key()).label(label.to_string()).placeholder(hint, muted()).color(ink())
        .caret(green(), green().alpha(0.3)).w_full().radius(10.0).fill(bg()).border(1.0, line_2()).padding(11.0)
        .on_edit_opt(move |s: &mut State| s.line(slot))
        .on_input_change(move |s: &mut State, tx| s.typed(slot, tx))
        .on_focus_change(move |s: &mut State, on, tx| if !on { s.typed_all(slot, tx) })
}

fn one_line(s: &State, slot: Slot, label: &str, hint: &'static str) -> El {
    slot_field(s, slot, label, hint).single_line().h(44.0).on_submit(move |s: &mut State, tx| {
        s.typed_all(slot, tx);
        // The next choice right after this one.
        if matches!(slot, Slot::NewChoice(_)) {
            tx.focus_when_shown_and_reveal(slot.key(), false);
        }
    })
}

fn date(s: &State, slot: Slot, label: &str, k: &Kit, layer: &mut Vec<El>, set: impl Fn(&mut State, &str, &mut Tx) + 'static) -> El {
    let Some(state) = s.dates.get(&slot) else { return el() };
    let field = DateField::new(state).key(slot.key()).label(label).width(None).height(42.0)
        .on_edit(move |s: &mut State| s.dates.entry(slot).or_default())
        .on_change_tx(move |s: &mut State, date: Option<DateValue>, tx| {
            set(s, &date.and_then(day_of).map_or(String::new(), |d| d.write()), tx);
        });
    let today = device::today();
    let field = match DateValue::new(today.year, today.month as u8, today.day as u8) {
        Some(today) => field.today(today),
        None => field,
    };
    // Its own edge is too dark to see: this one goes around it.
    field.locale("en-GB").build(k, layer).radius(11.0).border(1.0, line_2()).padding(1.0)
}

// ---- A record ----------------------------------------------------------------------------------

fn record_foot(id: Id) -> El {
    row().gap(4.0)
        .child(icon_tool("copy-record", "Make a copy", &icons::COPY).fill(Color::TRANSPARENT)
            .on_press(move |s: &mut State, tx: &mut Tx| s.copy_record(id, tx)))
        .child(icon_tool("remove-record", "Remove this record", &icons::BIN).fill(Color::TRANSPARENT)
            .on_press(move |s: &mut State, tx: &mut Tx| s.remove_record(id, tx)))
}

fn record(s: &State, table: &Table, record: &Record, k: &Kit, layer: &mut Vec<El>) -> Vec<El> {
    let mut parts: Vec<El> = table.fields.iter().map(|f| {
        let held = record.get(f.id);
        let (id, of) = (f.id, record.id);
        let slot = Slot::Cell(f.id);
        let control = match f.kind {
            Kind::Name => one_line(s, slot, &f.name, "Name"),
            Kind::Text => slot_field(s, slot, &f.name, "Write something").min_h(44.0).return_inserts_newline(true),
            Kind::Number => {
                let wrong = s.is_wrong(slot);
                let field = one_line(s, slot, &f.name, "0").input_mode(InputMode::Decimal).invalid(wrong)
                    .border(1.0, if wrong { red() } else { line_2() });
                let note = wrong.then(|| text("This isn’t a number, so it isn’t kept.").font(SMALL).color(red()));
                col().w_full().gap(6.0).child(field).children(note)
            }
            Kind::Date => {
                let raw = (!held.is_empty() && s.dates.get(&slot).is_none_or(|d| d.value().is_none()))
                    .then(|| text(format!("It said “{held}”, which isn’t a day.")).font(SMALL).color(amber()).wrap());
                let field = date(s, slot, &f.name, k, layer, move |s, words, tx| s.set_cell(of, id, words, tx));
                col().w_full().gap(6.0).child(field).children(raw)
            }
            Kind::Choice => choices(f, held, of),
            Kind::Tick => {
                return switch(slot.key(), &f.name, !held.is_empty())
                    .on_press(move |s: &mut State, tx: &mut Tx| s.tick_cell(of, id, tx));
            }
            Kind::Link => {
                let field = one_line(s, slot, &f.name, "https://").input_mode(InputMode::Url).grow(1.0).min_w(0.0);
                let out = words::web(held).map(|address| {
                    icon_tool("open-link", format!("Open {held}"), &icons::OUT)
                        .on_press(move |_: &mut State, tx: &mut Tx| { let _ = tx.open_url(&address); })
                });
                row().w_full().gap(8.0).child(field).children(out)
            }
        };
        labelled(&f.name, control).key(format!("of-{id}"))
    }).collect();
    parts.push(row().child(quiet("to-fields", "Change the fields", &icons::TABLE)
        .on_press(|s: &mut State, tx: &mut Tx| s.beside(Some(Side::Fields), tx))));
    parts
}

/// Everything to choose from, one press away. Pressing the chosen one takes it back.
fn choices(f: &Field, held: &str, record: Id) -> El {
    let field = f.id;
    // Something kept from before, that is no choice any more, still shows.
    let gone = (!held.is_empty() && !f.options.iter().any(|o| o == held)).then(|| held.to_string());
    let all = f.options.iter().cloned().chain(gone).enumerate().map(|(i, name)| {
        let (on, color) = (name == held, tone(f, &name));
        let to = if on { String::new() } else { name.clone() };
        el().key(format!("choose-{field}-{i}")).role("radio").label(name.clone()).checked(on).focusable(true)
            .h(44.0).min_w(44.0).px(14.0).center().radius(10.0).motion(SNAPPY).press_scale(0.96).cursor(Cursor::Pointer)
            .press_on_return().fill(color.alpha(if on { 0.24 } else { 0.08 }))
            .border(1.5, if on { color } else { Color::TRANSPARENT })
            .on_press(move |s: &mut State, tx: &mut Tx| s.set_cell(record, field, &to, tx))
            .child(text(name).font(BODY).color(if on { ink() } else { color }))
    });
    let all: Vec<El> = all.collect();
    if all.is_empty() {
        return text("Nothing to choose from yet. Add choices under Fields.").font(WORDS).color(muted()).wrap();
    }
    row().role("radiogroup").label(f.name.clone()).w_full().flex_wrap().gap(8.0).children(all)
}

// ---- A view ------------------------------------------------------------------------------------

fn options<'a>(fields: impl Iterator<Item = &'a Field>) -> Vec<(String, String)> {
    fields.map(|f| (f.id.to_string(), f.name.clone())).collect()
}

fn view_parts(s: &State, table: &Table, view: &View, k: &Kit, layer: &mut Vec<El>) -> Vec<El> {
    let mut parts = vec![labelled("Name", one_line(s, Slot::ViewName, "Name of this view", "Name"))];
    let shapes = Layout::ALL.map(|layout| {
        let on = view.layout == layout;
        col().key(format!("layout-{}", layout.name())).role("radio").label(layout.name()).checked(on).focusable(true)
            .h(60.0).grow(1.0).flex_basis(0.0).min_w(0.0).center().gap(5.0).radius(10.0).motion(SNAPPY).press_scale(0.96)
            .cursor(Cursor::Pointer).press_on_return().fill(if on { green().alpha(0.16) } else { panel_2() })
            .border(1.5, if on { green() } else { Color::TRANSPARENT })
            .on_press(move |s: &mut State, tx: &mut Tx| s.on_view(None, |v| v.layout = layout, tx))
            .child(icon(layout_icon(layout), 20.0).color(if on { green() } else { ink_2() }))
            .child(text(layout.name()).font(SMALL).color(if on { ink() } else { ink_2() }))
    });
    parts.push(labelled("Looks like", row().role("radiogroup").label("Looks like").w_full().gap(6.0).children(shapes)));
    let by = options(table.could_be_by(view.layout));
    if by.len() > 1 {
        let now = table.by(view).map_or(String::new(), |f| f.id.to_string());
        let name = if view.layout == Layout::Board { "Columns from" } else { "Days from" };
        parts.push(labelled(name, pick(s, "view-by", name, by, &now,
            |s: &mut State, to, tx| { let to = Id::read(to); s.on_view(None, |v| v.by = to, tx) }, k, layer)));
    }

    let mut conditions = col().w_full().gap(10.0).child(small_heading("Show only records where"));
    if view.filters.len() > 1 {
        conditions = conditions.child(SegmentedControl::new(&["All of these fit", "Any of these fits"], Some(usize::from(view.any)))
            .key("any").label("How many have to fit")
            .on_pick(|s: &mut State, i, tx| s.on_view(None, |v| v.any = i == 1, tx)).build(k));
    }
    for (i, f) in view.filters.iter().enumerate() {
        let Some(field) = table.field(f.field) else { continue };
        let which = pick(s, &format!("filter-{i}-field"), "Field", options(table.fields.iter()), &f.field.to_string(),
            move |s: &mut State, to, tx| if let Some(to) = Id::read(to) { s.set_filter_field(i, to, tx) }, k, layer);
        let ops = field.kind.ops();
        let how = pick(s, &format!("filter-{i}-op"), "Condition", ops.iter().enumerate()
            .map(|(n, op)| (n.to_string(), op.name(field.kind).to_string())),
            &ops.iter().position(|op| *op == f.op).unwrap_or(0).to_string(),
            move |s: &mut State, to, tx| if let Some(op) = to.parse().ok().and_then(|n: usize| ops.get(n)) { s.set_filter_op(i, *op, tx) },
            k, layer);
        let value = f.op.needs_value().then(|| match field.kind {
            Kind::Choice => pick(s, &format!("filter-{i}-choice"), "Value",
                std::iter::once((String::new(), "Choose one".into())).chain(field.options.iter().map(|o| (o.clone(), o.clone()))), &f.value,
                move |s: &mut State, to, tx| s.set_filter_value(i, to, tx), k, layer),
            Kind::Date => date(s, Slot::Filter(i), "Day", k, layer, move |s, words, tx| s.set_filter_value(i, words, tx)),
            Kind::Number => one_line(s, Slot::Filter(i), "Value", "0").input_mode(InputMode::Decimal),
            _ => one_line(s, Slot::Filter(i), "Value", "Words"),
        });
        let gone = square(format!("filter-{i}-remove"), format!("Remove the condition on {}", field.name))
            .on_press(move |s: &mut State, tx: &mut Tx| s.on_view(None, |v| { v.filters.remove(i); }, tx));
        conditions = conditions.child(group(format!("filter-{i}"), format!("Condition {}", i + 1))
            .child(row().w_full().gap(6.0).child(half(which)).child(half(how)).child(gone)).children(value));
    }
    parts.push(conditions.child(row().child(quiet("add-filter", "Add a condition", &icons::PLUS).on_press(State::add_filter))));

    let mut order = col().w_full().gap(10.0).child(small_heading("In order of"));
    for (i, sort) in view.sort.iter().enumerate() {
        let which = pick(s, &format!("sort-{i}-field"), "Field", options(table.fields.iter()), &sort.field.to_string(),
            move |s: &mut State, to, tx| if let Some(to) = Id::read(to) {
                s.on_view(None, |v| if let Some(s) = v.sort.get_mut(i) { s.field = to }, tx)
            }, k, layer);
        let way = pick(s, &format!("sort-{i}-way"), "Direction",
            [("up".to_string(), way(table, sort, false).to_string()), ("down".to_string(), way(table, sort, true).to_string())],
            if sort.down { "down" } else { "up" },
            move |s: &mut State, to, tx| { let down = to == "down"; s.on_view(None, |v| if let Some(s) = v.sort.get_mut(i) { s.down = down }, tx) },
            k, layer);
        let gone = square(format!("sort-{i}-remove"), "Remove this order".into())
            .on_press(move |s: &mut State, tx: &mut Tx| s.on_view(None, |v| { v.sort.remove(i); }, tx));
        order = order.child(group(format!("sort-{i}"), format!("Order {}", i + 1))
            .child(row().w_full().gap(6.0).child(half(which)).child(half(way)).child(gone)));
    }
    let next = table.fields.iter().map(|f| f.id).find(|id| !view.sort.iter().any(|s| s.field == *id));
    parts.push(order.children(next.map(|field| {
        row().child(quiet("add-sort", "Add an order", &icons::PLUS)
            .on_press(move |s: &mut State, tx: &mut Tx| s.on_view(None, |v| v.sort.push(Sort { field, down: false }), tx)))
    })));

    if table.fields.len() > 1 {
        let shown = table.fields.iter().filter(|f| f.id != NAME).map(|f| {
            let id = f.id;
            switch(format!("shows-{id}"), &f.name, !view.hidden.contains(&id))
                .on_press(move |s: &mut State, tx: &mut Tx| s.on_view(None, |v| {
                    let had = v.hidden.len();
                    v.hidden.retain(|h| *h != id);
                    if v.hidden.len() == had {
                        v.hidden.push(id);
                    }
                }, tx))
        });
        parts.push(col().w_full().gap(4.0).child(small_heading("Fields to show")).children(shown));
    }
    if table.views.len() > 1 {
        parts.push(row().child(quiet("remove-view", "Remove this view", &icons::BIN).on_press(State::remove_view)));
    }
    parts
}

fn way(table: &Table, sort: &Sort, down: bool) -> &'static str {
    match (table.field(sort.field).map(|f| f.kind), down) {
        (Some(Kind::Number), false) => "Lowest first",
        (Some(Kind::Number), true) => "Highest first",
        (Some(Kind::Date), false) => "Earliest first",
        (Some(Kind::Date), true) => "Latest first",
        (Some(Kind::Tick), false) => "Ticked first",
        (Some(Kind::Tick), true) => "Ticked first, from the end",
        (Some(Kind::Choice), false) => "As in the choices",
        (Some(Kind::Choice), true) => "The other way round",
        (_, false) => "A to Z",
        (_, true) => "Z to A",
    }
}

fn half(e: El) -> El {
    el().grow(1.0).flex_basis(0.0).min_w(0.0).child(e)
}

fn group(key: String, name: String) -> El {
    col().key(key).role("group").label(name).w_full().padding(8.0).gap(6.0).radius(12.0).fill(panel_2())
}

fn square(key: String, name: String) -> El {
    el().key(key).role("button").label(name).focusable(true).size(44.0, 44.0).center().radius(10.0).hover_fill(raised())
        .cursor(Cursor::Pointer).motion(SNAPPY).press_on_return().child(icon(&icons::CLOSE, 18.0).color(ink_2()))
}

// ---- The fields --------------------------------------------------------------------------------

fn fields(s: &State, table: &Table, k: &Kit, layer: &mut Vec<El>) -> Vec<El> {
    let mut parts: Vec<El> = table.fields.iter().map(|f| {
        let id = f.id;
        let name = one_line(s, Slot::FieldName(id), "Name of the field", "Name");
        if id == NAME {
            return group(format!("field-{id}"), f.name.clone()).child(name)
                .child(text("Every record has this one.").font(SMALL).color(muted()).px(4.0));
        }
        let kind = pick(s, &format!("field-{id}-kind"), "What it holds", Kind::ALL.iter().enumerate().map(|(i, k)| (i.to_string(), k.name().to_string())),
            &Kind::ALL.iter().position(|k| *k == f.kind).unwrap_or(0).to_string(),
            move |s: &mut State, to, tx| if let Some(kind) = to.parse().ok().and_then(|n: usize| Kind::ALL.get(n)) {
                s.change_fields(|t| t.set_kind(id, *kind), tx)
            }, k, layer);
        let gone = square(format!("field-{id}-remove"), format!("Remove the field {}", f.name))
            .on_press(move |s: &mut State, tx: &mut Tx| s.remove_field(id, tx));
        let mut e = group(format!("field-{id}"), named(&f.name))
            .child(row().w_full().gap(6.0).child(half(name)).child(half(kind)).child(gone));
        if f.kind == Kind::Choice {
            // Each line has a key: without one the caret loses its field when a line comes before it.
            let choices = f.options.iter().enumerate().map(|(i, option)| {
                row().key(format!("choice-{id}-{i}-line")).w_full().gap(6.0).items_center()
                    .child(el().w(20.0).center().child(el().size(10.0, 10.0).radius(5.0).fill(tone(f, option))))
                    .child(one_line(s, Slot::Choice(id, i), "Choice", "Choice").grow(1.0).min_w(0.0))
                    .child(square(format!("choice-{id}-{i}-remove"), format!("Remove the choice {option}"))
                        .on_press(move |s: &mut State, tx: &mut Tx| s.change_fields(|t| {
                            t.fields.iter_mut().filter(|f| f.id == id && i < f.options.len()).for_each(|f| { f.options.remove(i); });
                        }, tx)))
            });
            e = e.children(choices).child(row().key(format!("new-choice-{id}-line")).w_full().gap(6.0).items_center()
                .child(el().w(20.0).center().child(icon(&icons::PLUS, 16.0).color(green())))
                .child(one_line(s, Slot::NewChoice(id), "New choice", "Add a choice").grow(1.0).min_w(0.0)));
        }
        e
    }).collect();
    parts.push(row().child(quiet("add-field", "Add a field", &icons::PLUS).on_press(State::add_field)));
    parts
}
