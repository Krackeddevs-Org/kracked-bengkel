//! What widgets look like: from afar, close by, and while being changed.

use std::f32::consts::{PI, TAU};

use bengkel_kit::{chip_fill, glow, icon_tool, icons, main_tool, soft, soft_hover, theme::*, tool};
use bengkel_model::{Amount, Day, Field, Habit, Id, Item, Kind, Record, Run, WEEKDAYS, Web, What};
use rune::{
    Align, Color, Cursor, El, Icon, InputMode, LineCap, Shape, Tx, canvas, col, el, icon, row, text,
};
use rune_kit::{DateField, DateValue, Kit};

use crate::controls::{pick, quiet};
use crate::device;
use crate::pages::named;
use crate::side::labelled;
use crate::state::{Part, State, Writing};
use crate::table_view::{chip, tone};
use crate::tables::day_of;
use crate::things::{PAD, TASK, one_line, soft_line, tick_box};
use crate::widgets::{Rows, counted, name_of, row_key, title_of, week};

/// How wide a day of a habit is.
const DAY: f32 = 44.0;
/// A habit: its name, its days, and the space beneath.
const HABIT: f32 = 74.0;
const RING: f32 = 128.0;

pub fn kind_icon(what: &What) -> &'static Icon {
    match what {
        What::Card { .. } => &icons::CARD,
        What::Note { .. } => &icons::NOTE,
        What::List { .. } => &icons::LIST,
        What::Records { .. } => &icons::ROWS,
        What::Timer { .. } => &icons::TIMER,
        What::Countdown { .. } => &icons::FLAG,
        What::Goal { .. } => &icons::GOAL,
        What::Habits { .. } => &icons::HABITS,
        What::Links { .. } => &icons::LINK,
        What::Words { .. } => &icons::WORDS,
        What::Shape { .. } => &icons::SHAPES,
        What::Arrow { .. } => &icons::ARROW,
        What::Frame { .. } => &icons::FRAME,
        What::Stroke { .. } => &icons::PEN,
        What::File { natural: Some(_), .. } => &icons::PICTURE,
        What::File { .. } => &icons::FILE,
    }
}

pub fn kind_color(what: &What) -> Color {
    match what {
        What::Records { .. } | What::Links { .. } => blue(),
        What::Timer { .. } => amber(),
        What::Countdown { .. } => violet(),
        _ => green(),
    }
}

/// What a widget shows besides what is written on the board. It is drawn again when any of this changes.
#[derive(Hash)]
pub struct Besides {
    today: Option<Day>,
    turn: u64,
    titles: Vec<Option<String>>,
    run: u8,
    tables: bool,
}

pub fn besides(s: &State, item: &Item) -> Besides {
    let mut b = Besides { today: None, turn: 0, titles: Vec::new(), run: 0, tables: false };
    match &item.what {
        What::Records { .. } => {
            b.today = Some(s.today);
            b.turn = s.look.lists.get(&item.id).map_or(0, |rows| rows.turn);
            b.tables = !s.board.desk().tables.is_empty();
        }
        What::Countdown { .. } | What::Habits { .. } => b.today = Some(s.today),
        What::Timer { run, .. } => b.run = state_of(*run, device::now()) as u8,
        What::Links { links, .. } => {
            b.titles = links.iter().map(|l| title_of(s.board.desk(), &l.address)).collect();
        }
        _ => {}
    }
    b
}

#[derive(Clone, Copy, PartialEq)]
enum Timer {
    Still,
    Going,
    Paused,
    Over,
}

fn state_of(run: Run, now: u64) -> Timer {
    match run {
        Run::Still => Timer::Still,
        Run::Left(_) => Timer::Paused,
        _ if run.is_over(now) => Timer::Over,
        Run::Until(_) => Timer::Going,
    }
}

/// What a screen reader says after its name.
pub fn spoken(s: &State, item: &Item) -> String {
    match &item.what {
        What::Records { .. } => match s.look.lists.get(&item.id) {
            Some(rows) => format!("{} of {}", rows.shown.len(), named(&rows.table.name)),
            None => "No database chosen".into(),
        },
        What::Timer { minutes, run, .. } => match state_of(*run, device::now()) {
            Timer::Still => format!("{minutes} minutes"),
            Timer::Going => "Running".into(),
            Timer::Paused => "Paused".into(),
            Timer::Over => "Time’s up".into(),
        },
        What::Countdown { day: Some(day), .. } => {
            let (n, words) = days_to(*day, s.today);
            format!("{n} {words}. {}", day.long()).trim_start().to_string()
        }
        What::Countdown { day: None, .. } => "No day chosen".into(),
        What::Goal { now, target, unit, .. } => format!("{} of {}", counted(*now, unit), counted(*target, unit)),
        What::Habits { habits, .. } => {
            let done = habits.iter().filter(|h| h.days.contains(&s.today)).count();
            format!("{done} of {} done today", habits.len())
        }
        What::Links { links, .. } => format!("{} link{}", links.len(), if links.len() == 1 { "" } else { "s" }),
        _ => String::new(),
    }
}

/// Small text, or a line in its place while it would be too small to read.
fn small(words: String, font: rune::TextStyle, color: Color, full: bool) -> El {
    if full {
        return text(words).font(font).color(color).truncate().min_w(0.0).shrink();
    }
    let long = (words.chars().count() as f32 * 7.0).clamp(20.0, 220.0);
    canvas(soft_line(Shape::new(), [0.0, 6.0], long, 8.0, color.alpha(0.3))).size(long, 20.0)
}

fn head(s: &State, item: &Item, right: Option<El>) -> El {
    row().key("head").w_full().h(24.0).gap(9.0).items_center()
        .child(icon(kind_icon(&item.what), 18.0).color(kind_color(&item.what)))
        .child(text(name_of(s, item)).font(TITLE).color(ink()).truncate().grow(1.0).min_w(0.0)).children(right)
}

/// A line of a widget to press, with a mark in front.
fn line_button(key: String, name: &str, i: &'static Icon) -> El {
    row().key(key).role("button").label(name.to_string()).focusable(true).h(TASK).min_w(0.0).px(8.0).gap(12.0)
        .items_center().radius(10.0).hover_fill(soft()).cursor(Cursor::Pointer).motion(SNAPPY).press_on_return()
        .child(el().size(22.0, 22.0).center().child(icon(i, 18.0).color(green())))
        .child(text(name.to_string()).font(WORDS).color(ink_2()).truncate().min_w(0.0).shrink())
}

fn nothing(words: &str) -> El {
    col().key("nothing").w_full().grow(1.0).min_h(0.0).center()
        .child(text(words.to_string()).font(WORDS.lh(20.0)).color(ink_2()).wrap().align(Align::Center).max_w(250.0))
}

pub fn inside(s: &State, item: &Item, full: bool) -> Vec<El> {
    let [w, h] = [item.size[0] - 2.0 * PAD, item.size[1] - 2.0 * PAD];
    let id = item.id;
    match &item.what {
        What::Records { .. } => match s.look.lists.get(&id) {
            Some(rows) => records(s, item, rows, h, full),
            None => vec![
                head(s, item, None),
                nothing("Shows what’s next in one of your databases."),
                line_button(format!("choose-{id}"), "Choose a database", &icons::TABLE).w_full()
                    .on_press(move |s: &mut State, tx: &mut Tx| s.write(id, None, tx)),
            ],
        },
        What::Timer { run, .. } => timer(s, item, *run, h),
        What::Countdown { day, .. } => countdown(s, item, *day, full),
        What::Goal { now, target, step, unit, .. } => goal(s, item, [*now, *target, *step], unit, w, full),
        What::Habits { habits, .. } => all_habits(s, item, habits, h, full),
        What::Links { links, .. } => all_links(s, item, links, [w, h], full),
        _ => Vec::new(),
    }
}

/// How many lines of `each` fit, leaving one for how many more there are.
fn how_many_fit(count: usize, room: f32, each: f32) -> usize {
    let room = ((room / each).floor() as usize).max(1);
    if count > room { room.saturating_sub(1).max(1) } else { count }
}

fn more(hidden: usize) -> Option<El> {
    (hidden > 0).then(|| {
        row().key("more").h(TASK).px(8.0).items_center().child(text(format!("{hidden} more")).font(WORDS).color(muted()))
    })
}

// ---- Records of a database ---------------------------------------------------------------------

fn records(s: &State, item: &Item, rows: &Rows, h: f32, full: bool) -> Vec<El> {
    let (id, table) = (item.id, &*rows.table);
    let Some(view) = table.view(rows.view) else { return Vec::new() };
    let (done, date) = (table.done(), table.date_of(view));
    let label = table.shown(view).find(|f| f.kind == Kind::Choice);
    let shown = how_many_fit(rows.shown.len(), h - 24.0 - TASK - 16.0, TASK);
    let lines = rows.shown[..shown].iter().map(|i| {
        let record = &table.records[*i];
        let of = record.id;
        let is_done = done.as_ref().is_some_and(|d| record.get(d.field) == d.value);
        let tick = done.as_ref().map(|_| {
            el().key(format!("done-{id}-{of}")).role("checkbox").label(format!("{} is done", named(record.name())))
                .checked(is_done).focusable(true).size(TASK, TASK).center().radius(10.0).hover_fill(soft())
                .cursor(Cursor::Pointer).press_on_return().focus_ring(2.0, -2.0, green_bright())
                .on_press(move |s: &mut State, tx: &mut Tx| s.tick_row(id, of, tx)).child(tick_box(is_done))
        });
        let day = date.and_then(|d| Day::read(record.get(d)));
        let (when, late) = day.map_or_else(Default::default, |d| when(d, s.today, done.is_some() && !is_done));
        let side = match label.filter(|f| when.is_empty() && !record.get(f.id).is_empty()) {
            Some(f) if full => Some(chip(record.get(f.id), tone(f, record.get(f.id)))),
            _ if when.is_empty() => None,
            _ => Some(small(when.clone(), NUMBER, if late { red() } else { ink_2() }, full).shrink_by(0.0)),
        };
        let words = named(record.name());
        let name = small(words.clone(), WORDS, if is_done || record.name().trim().is_empty() { muted() } else { ink() }, full);
        let name = if is_done && full { name.strike(0, words.len(), Some(muted())) } else { name };
        let line = row().key(row_key(id, of)).role("button").label(row_spoken(record, label, &when)).focusable(true)
            .h(TASK).grow(1.0).min_w(0.0).px(8.0).gap(10.0).items_center().radius(10.0).hover_fill(soft())
            .cursor(Cursor::Pointer).motion(SNAPPY).press_on_return().focus_ring(2.0, -2.0, green_bright())
            .on_press(move |s: &mut State, tx: &mut Tx| s.open_row(id, of, tx))
            .child(el().grow(1.0).min_w(0.0).child(name)).children(side);
        row().key(format!("line-{of}")).w_full().h(TASK).items_center().children(tick).child(line)
    });
    let body = if rows.shown.is_empty() {
        nothing(if table.records.is_empty() { "Nothing here yet." } else { "Nothing left in this list." })
    } else {
        col().key("records").w_full().grow(1.0).min_h(0.0).children(lines).children(more(rows.shown.len() - shown))
    };
    let whole = icon_tool(format!("open-{id}"), format!("Open {}", named(&table.name)), &icons::TABLE)
        .fill(Color::TRANSPARENT).hover_fill(soft()).on_press(move |s: &mut State, tx: &mut Tx| s.open_rows(id, tx));
    let foot = row().key("foot").w_full().items_center()
        .child(line_button(format!("add-row-{id}"), "Add a record", &icons::PLUS).grow(1.0)
            .on_press(move |s: &mut State, tx: &mut Tx| s.add_row(id, tx)))
        .child(whole);
    let count = text(rows.shown.len().to_string()).font(NUMBER).color(muted());
    vec![head(s, item, Some(count)), body, foot]
}

fn row_spoken(record: &Record, label: Option<&Field>, when: &str) -> String {
    let more = [label.map_or("", |f| record.get(f.id)), when].into_iter().filter(|w| !w.is_empty());
    format!("{}.{}", named(record.name()), more.map(|w| format!(" {w}.")).collect::<String>())
}

/// A day as it is seen from today, and whether it is too late for it.
fn when(day: Day, today: Day, due: bool) -> (String, bool) {
    let away = day.number() - today.number();
    let words = match away {
        0 => "Today".into(),
        1 => "Tomorrow".into(),
        -1 if !due => "Yesterday".into(),
        -1 => "1 day late".into(),
        2..=6 => WEEKDAYS[day.weekday() as usize].into(),
        _ if away < 0 && due => format!("{} days late", -away),
        _ if day.year == today.year => day.short().rsplit_once(' ').map_or_else(String::new, |(day, _)| day.into()),
        _ => day.short(),
    };
    (words, due && away < 0)
}

// ---- Focus timer -------------------------------------------------------------------------------

fn circle(size: f32, wide: f32, color: Color) -> Shape {
    let (middle, r) = (size / 2.0, (size - wide) / 2.0);
    let points = (0..=96).map(|i| {
        // From the top, the way a clock goes.
        let (sin, cos) = (TAU * i as f32 / 96.0 - PI / 2.0).sin_cos();
        [middle + r * cos, middle + r * sin]
    });
    Shape::new().stroke_with(points.collect::<Vec<_>>(), false, wide, LineCap::Round, color)
}

fn timer(s: &State, item: &Item, run: Run, h: f32) -> Vec<El> {
    let id = item.id;
    let state = state_of(run, device::now());
    let Some(clock) = s.clocks.get(&id) else { return vec![head(s, item, None)] };
    let size = (h - 24.0 - TASK - 24.0).clamp(RING, 240.0);
    let color = if state == Timer::Paused { muted() } else { amber() };
    let under = match state {
        Timer::Still => "minutes",
        Timer::Going => "left",
        Timer::Paused => "paused",
        Timer::Over => "Time’s up",
    };
    let long = matches!(item.what, What::Timer { minutes: 100.., .. });
    let figure = text("000:00").font(if long { LONG_FIGURE } else { FIGURE }).color(ink()).w(116.0).align(Align::Center).live_text(&clock.digits);
    let ring = el().key("ring").size(size, size).role("timer").label(spoken(s, item))
        // Burns while it runs, where there is light.
        .children((state == Timer::Going).then(|| {
            glow(el().key("burning").absolute(4.0, 4.0).size(size - 8.0, size - 8.0).radius(size / 2.0), amber(), 30.0)
        }))
        .child(canvas(circle(size, 6.0, line())).absolute(0.0, 0.0).size(size, size))
        .children((state != Timer::Over).then(|| {
            canvas(circle(size, 6.0, color)).key("left").absolute(0.0, 0.0).size(size, size)
                .live_trim(clock.ring.smooth(SMOOTH))
        }))
        .child(col().absolute(0.0, 0.0).size(size, size).center().child(figure)
            .child(text(under).font(SMALL).color(if state == Timer::Over { amber() } else { ink_2() })));
    let step = |more: bool, words: &'static str, name: &'static str| {
        tool(format!("{}-{id}", if more { "longer" } else { "shorter" }), name).fill(soft()).hover_fill(soft_hover()).w(52.0).px(0.0)
            .child(text(words).font(CARD_TITLE).color(ink()))
            .on_press(move |s: &mut State, tx: &mut Tx| s.step_minutes(id, more, tx))
    };
    let (name, i): (&str, &'static Icon) = match state {
        Timer::Still => ("Start", &icons::PLAY),
        Timer::Going => ("Pause", &icons::PAUSE),
        Timer::Paused => ("Go on", &icons::PLAY),
        Timer::Over => ("Again", &icons::PLAY),
    };
    let going = state == Timer::Going;
    // The same button throughout, so that the keyboard stays on it.
    let go = if going { tool(format!("go-{id}"), name).fill(soft()).hover_fill(soft_hover()) } else { main_tool(format!("go-{id}"), name) };
    let color = if going { ink() } else { on_green() };
    let go = go.px(8.0).grow(1.0).child(icon(i, 18.0).color(color)).child(text(name).font(CARD_TITLE).color(color))
        .on_press(move |s: &mut State, tx: &mut Tx| if going { s.pause_timer(id, tx) } else { s.start_timer(id, tx) });
    let buttons = row().key("buttons").w_full().gap(6.0).items_center();
    let buttons = if state == Timer::Still {
        buttons.child(step(false, "−5", "Five minutes less")).child(go).child(step(true, "+5", "Five minutes more"))
    } else {
        buttons.child(icon_tool(format!("reset-{id}"), "Back to the start", &icons::AGAIN).fill(soft()).hover_fill(soft_hover())
            .on_press(move |s: &mut State, tx: &mut Tx| s.reset_timer(id, tx))).child(go)
    };
    vec![head(s, item, None), col().key("face").w_full().grow(1.0).min_h(0.0).center().child(ring), buttons]
}

// ---- Countdown ---------------------------------------------------------------------------------

/// The number of days to a day, or since it, and what they are.
fn days_to(day: Day, today: Day) -> (String, &'static str) {
    match day.number() - today.number() {
        0 => (String::new(), "Today"),
        1 => ("1".into(), "day to go"),
        -1 => ("1".into(), "day ago"),
        n if n > 0 => (Amount::whole(n.unsigned_abs()).grouped(), "days to go"),
        n => (Amount::whole(n.unsigned_abs()).grouped(), "days ago"),
    }
}

fn countdown(s: &State, item: &Item, day: Option<Day>, full: bool) -> Vec<El> {
    let id = item.id;
    let Some(day) = day else {
        return vec![
            head(s, item, None),
            nothing("Counts the days to a date, or since it."),
            line_button(format!("choose-{id}"), "Choose a day", &icons::CALENDAR).w_full()
                .on_press(move |s: &mut State, tx: &mut Tx| s.write(id, None, tx)),
        ];
    };
    let (n, words) = days_to(day, s.today);
    let today = n.is_empty();
    let figure = row().key("figure").w_full().gap(10.0).items_baseline()
        .children((!today).then(|| text(n).font(BIG_FIGURE).color(ink())))
        .child(text(words).font(if today { FIGURE } else { FIELD }).color(if today { violet() } else { ink_2() }));
    vec![
        head(s, item, None),
        col().key("days").w_full().grow(1.0).min_h(0.0).justify_center().child(figure),
        row().key("day").h(20.0).items_center().child(small(day.long(), WORDS, muted(), full)),
    ]
}

// ---- Goal --------------------------------------------------------------------------------------

fn goal(s: &State, item: &Item, [now, target, step]: [Amount; 3], unit: &str, w: f32, full: bool) -> Vec<El> {
    let id = item.id;
    let part = now.part_of(target).unwrap_or(0.0);
    // "3 of 10 customers", and not the word twice.
    let figure = counted(now, unit);
    let figure = if figure.ends_with(char::is_alphabetic) { now.grouped() } else { figure };
    let reached = part >= 1.0;
    // Never a whole one before it is: 99.6 % is not there yet.
    let percent = format!("{}%", if reached { (part * 100.0).round() } else { (part * 100.0).floor() });
    let percent = row().key("percent").gap(4.0).items_center()
        .children(reached.then(|| icon(&icons::CHECK, 16.0).color(green())))
        .child(text(percent).font(NUMBER).color(if reached { green() } else { ink_2() }));
    let bar = el().key("bar").w_full().h(10.0).radius(5.0).fill(bg()).border(1.0, line())
        .child(glow(el().key("part").h(10.0).w((w * part.min(1.0)).max(if now > Amount::ZERO { 10.0 } else { 0.0 })).radius(5.0)
            .fill(green()).motion(SMOOTH), green(), 12.0));
    let press = |up: bool| {
        let by = counted(step, unit);
        let (key, name) = if up { ("more", format!("Add {by}")) } else { ("less", format!("Take away {by}")) };
        let e = tool(format!("{key}-{id}"), name).fill(soft()).hover_fill(soft_hover()).grow(1.0).flex_basis(0.0).min_w(0.0).px(8.0).gap(6.0)
            .on_press(move |s: &mut State, tx: &mut Tx| s.count(id, up, tx))
            .child(icon(if up { &icons::PLUS } else { &icons::MINUS }, 16.0).color(if up { green() } else { ink_2() }))
            .child(text(step.grouped()).font(CARD_TITLE).color(ink()).truncate().min_w(0.0).shrink());
        if up || now > Amount::ZERO { e } else { e.opacity(0.4).disabled(true) }
    };
    vec![
        head(s, item, Some(percent)),
        col().key("figure").w_full().grow(1.0).min_h(0.0).justify_center()
            .child(text(figure).font(FIGURE).color(ink()).truncate().w_full())
            .child(small(format!("of {}", counted(target, unit)), WORDS, ink_2(), full)),
        bar,
        row().key("buttons").w_full().gap(8.0).pt(4.0).child(press(false)).child(press(true)),
    ]
}

// ---- Habits ------------------------------------------------------------------------------------

fn all_habits(s: &State, item: &Item, habits: &[Habit], h: f32, full: bool) -> Vec<El> {
    let (id, days) = (item.id, week(s.today));
    let shown = how_many_fit(habits.len(), h - 48.0 - TASK - 16.0, HABIT);
    let letters = row().key("weekdays").w_full().justify_between().a11y_hidden().children(days.map(|d| {
        let words = &WEEKDAYS[d.weekday() as usize];
        el().w(DAY).h(18.0).center().child(text(*words).font(SMALL).color(if d == s.today { ink() } else { muted() }))
    }));
    let lines = habits[..shown].iter().map(|habit| {
        let of = habit.id;
        let run = habit.in_a_row(s.today);
        let name = named(&habit.name);
        let ticks = days.map(|day| {
            let (on, today) = (habit.days.contains(&day), day == s.today);
            let edge = if on { green() } else if today { ink_2() } else { muted().alpha(0.6) };
            let tick = el().size(28.0, 28.0).center().radius(9.0).motion(SNAPPY).fill(if on { green() } else { bg() })
                .border(1.5, edge).children(on.then(|| icon(&icons::CHECK, 18.0).color(on_green())));
            el().key(format!("day-{of}-{}", day.write())).role("checkbox")
                .label(format!("{name}, {}", if today { "today".into() } else { day.long() })).checked(on)
                .focusable(true).size(DAY, DAY).center().radius(12.0).cursor(Cursor::Pointer).press_on_return()
                .press_scale(0.9).motion(SNAPPY).focus_ring(2.0, -3.0, green_bright())
                .on_press(move |s: &mut State, tx: &mut Tx| s.tick_day(id, of, day, tx))
                .child(if on { glow(tick, green(), 12.0) } else { tick })
        });
        let row_of = (run > 0).then(|| {
            text(format!("{run} day{} in a row", if run == 1 { "" } else { "s" })).font(NUMBER)
                .color(if run > 1 { green() } else { muted() })
        });
        col().key(format!("habit-{of}")).role("group").label(name.clone()).w_full().h(HABIT)
            .child(row().w_full().h(22.0).px(8.0).gap(10.0).items_center()
                .child(el().grow(1.0).min_w(0.0).child(small(name, CARD_TITLE, ink(), full)))
                .children(row_of.filter(|_| full)))
            .child(row().w_full().justify_between().children(ticks))
    });
    let body = if habits.is_empty() {
        nothing("What do you want to do every day?")
    } else {
        col().key("habits").w_full().grow(1.0).min_h(0.0).child(letters).child(el().h(6.0)).children(lines)
            .children(more(habits.len() - shown).map(|e| e.h(28.0)))
    };
    let add = line_button(format!("add-line-{id}"), "Add a habit", &icons::PLUS).w_full()
        .on_press(move |s: &mut State, tx: &mut Tx| s.write(id, Some(Part::NewLine), tx));
    vec![head(s, item, None), body, add]
}

// ---- Links -------------------------------------------------------------------------------------

fn all_links(s: &State, item: &Item, links: &[Web], [w, h]: [f32; 2], full: bool) -> Vec<El> {
    let id = item.id;
    let shown = how_many_fit(links.len(), h - 24.0 - TASK - 16.0, TASK);
    let lines = links[..shown].iter().map(|link| {
        let (line, own) = (link.id, title_of(s.board.desk(), &link.address));
        let (name, where_to) = link_words(link, own.as_deref());
        let letter = name.chars().find(|c| c.is_alphanumeric()).map_or_else(|| "?".into(), |c| c.to_uppercase().to_string());
        let color = [blue(), amber(), green(), violet(), pink()][letter.chars().next().map_or(0, |c| c as usize) % 5];
        let tile = el().size(28.0, 28.0).center().radius(8.0).fill(chip_fill(color)).child(match link.is_own() {
            true if link.address.starts_with("#page") => icon(&icons::PAGE, 16.0).color(color),
            true => icon(&icons::TABLE, 16.0).color(color),
            false => text(letter).font(CARD_TITLE).color(color),
        });
        let opens = link.target().is_some();
        row().key(format!("link-{line}")).role("link").label(format!("{name}. {where_to}")).focusable(true).w_full()
            .h(TASK).px(8.0).gap(10.0).items_center().radius(10.0).hover_fill(soft()).cursor(Cursor::Pointer)
            .motion(SNAPPY).press_on_return().focus_ring(2.0, -2.0, green_bright())
            .on_press(move |s: &mut State, tx: &mut Tx| s.open_link(id, line, tx))
            .child(tile)
            .child(el().grow(1.0).min_w(0.0).child(small(name.clone(), WORDS, ink(), full)))
            // Its sign already says that it is a page, so in a narrow one the name gets that room.
            .children((where_to != name && full && (own.is_none() || w >= 260.0)).then(|| {
                text(where_to).font(SMALL).color(if opens { muted() } else { red() }).truncate().max_w(130.0)
            }))
    });
    let body = if links.is_empty() {
        nothing("Pages you open often, one tap away.")
    } else {
        col().key("links").w_full().grow(1.0).min_h(0.0).children(lines).children(more(links.len() - shown))
    };
    let add = line_button(format!("add-line-{id}"), "Add a link", &icons::PLUS).w_full()
        .on_press(move |s: &mut State, tx: &mut Tx| s.write(id, Some(Part::NewLine), tx));
    vec![head(s, item, None), body, add]
}

/// What a link is called, and where it leads.
fn link_words(link: &Web, own: Option<&str>) -> (String, String) {
    let name = link.name.trim();
    let either = |other: String| if name.is_empty() { other } else { name.to_string() };
    match own {
        Some(title) => (either(title.into()), if link.address.starts_with("#page") { "Page" } else { "Database" }.into()),
        None if link.is_own() => (either("Untitled".into()), "Not there any more".into()),
        None if link.target().is_none() => (either(link.address.trim().into()), "Not an address".into()),
        None => (link.shown(), link.site()),
    }
}

// ---- From afar ---------------------------------------------------------------------------------

/// What is in a widget as a few strokes, below its title. Packs are pictured with these too.
pub fn sketch(mut shape: Shape, item: &Item, [w, h]: [f32; 2]) -> Shape {
    let quiet = ink_2().alpha(0.3);
    let color = kind_color(&item.what);
    let rows = ((h - 40.0) / TASK).max(0.0) as usize;
    match &item.what {
        What::Records { .. } | What::Links { .. } => {
            let count = match &item.what {
                What::Links { links, .. } => links.len(),
                _ => rows,
            };
            for i in 0..rows.min(count) {
                let y = 46.0 + TASK * i as f32;
                shape = soft_line(shape, [0.0, y], 20.0, 20.0, color.alpha(0.4));
                shape = soft_line(shape, [34.0, y + 5.0], (w - 34.0) * [0.8, 0.6, 0.7][i % 3], 10.0, quiet);
            }
        }
        What::Timer { .. } => {
            let size = (h - 90.0).max(40.0);
            let r = size / 2.0 - 5.0;
            let points = (0..=48).map(|i| {
                let (sin, cos) = (TAU * i as f32 / 48.0).sin_cos();
                [w / 2.0 + r * cos, 36.0 + size / 2.0 + r * sin]
            });
            shape = shape.stroke_with(points.collect::<Vec<_>>(), true, 10.0, LineCap::Round, color.alpha(0.5));
            shape = soft_line(shape, [0.0, h - 34.0], w, 34.0, green().alpha(0.3));
        }
        What::Countdown { .. } => {
            shape = soft_line(shape, [0.0, 50.0], 70.0, 44.0, color.alpha(0.4));
            shape = soft_line(shape, [0.0, h - 14.0], w * 0.5, 10.0, quiet);
        }
        What::Goal { now, target, .. } => {
            shape = soft_line(shape, [0.0, 44.0], w * 0.45, 28.0, ink().alpha(0.35));
            shape = soft_line(shape, [0.0, h - 66.0], w, 12.0, quiet);
            let part = now.part_of(*target).unwrap_or(0.0).min(1.0);
            shape = if part > 0.0 { soft_line(shape, [0.0, h - 66.0], w * part, 12.0, color) } else { shape };
            shape = soft_line(shape, [0.0, h - 36.0], w / 2.0 - 5.0, 36.0, quiet);
            shape = soft_line(shape, [w / 2.0 + 5.0, h - 36.0], w / 2.0 - 5.0, 36.0, quiet);
        }
        What::Habits { habits, .. } => {
            let room = ((h - 60.0) / HABIT).max(0.0) as usize;
            for i in 0..habits.len().min(room) {
                let y = 44.0 + HABIT * i as f32;
                shape = soft_line(shape, [0.0, y], w * 0.5, 10.0, quiet);
                for day in 0..7 {
                    shape = soft_line(shape, [day as f32 * (w - 28.0) / 6.0, y + 24.0], 28.0, 28.0, color.alpha(0.25));
                }
            }
        }
        _ => {}
    }
    shape
}

// ---- Being changed -----------------------------------------------------------------------------

/// How tall a widget is while it is being changed: with everything in reach, and at the least.
pub fn open_size(what: &What, no_tables: bool) -> (f32, f32) {
    match what {
        What::Records { .. } if no_tables => (276.0, 204.0),
        What::Records { .. } => (296.0, 248.0),
        What::Timer { .. } => (272.0, 248.0),
        What::Goal { .. } => (296.0, 248.0),
        What::Habits { habits, .. } => ((196.0 + 52.0 * habits.len() as f32).min(524.0), 248.0),
        What::Links { links, .. } => {
            let lines: f32 = links.iter().map(|l| if l.is_own() { 52.0 } else { 100.0 }).sum();
            ((256.0 + lines).min(564.0), 248.0)
        }
        _ => (216.0, 204.0),
    }
}

/// Everything about a widget that can be changed, besides its title. Scrolls where it doesn't fit.
pub fn form(s: &State, item: &Item, w: &Writing, k: &Kit, layer: &mut Vec<El>) -> Vec<El> {
    let id = item.id;
    let scrolls = |parts: Vec<El>| {
        col().key("write-parts").w_full().grow(1.0).min_h(0.0).scroll(Default::default())
            .child(col().w_full().gap(12.0).children(parts))
    };
    let field = |part: Part, name: &str, hint: &'static str| {
        let edit = w.edit(part)?;
        let wrong = w.is_wrong(part);
        Some(one_line(edit, part, name, hint).invalid(wrong).border(1.0, if wrong { red() } else { line_2() }))
    };
    let number = |part: Part, name: &str| {
        let next = [Part::Now, Part::Target, Part::Step, Part::Unit].into_iter().skip_while(|p| *p != part).nth(1);
        field(part, name, "0").map(|e| {
            labelled(name, e.input_mode(InputMode::Decimal).on_submit(move |s: &mut State, tx| match next {
                Some(next) => tx.focus(next.key(), false),
                None => { s.put_down(tx); }
            }))
        })
    };
    let half = |e: Option<El>| el().grow(1.0).flex_basis(0.0).min_w(0.0).children(e);
    match &item.what {
        What::Records { .. } if s.board.desk().tables.is_empty() => vec![scrolls(vec![
            text("You have no databases yet. This one keeps projects, with a status and a date for each.").font(WORDS.lh(20.0))
                .color(ink_2()).wrap(),
            row().child(quiet("first-database", "Add a projects database", &icons::PLUS).fill(panel())
                .on_press(move |s: &mut State, tx: &mut Tx| s.add_table_for(id, tx))),
        ])],
        What::Records { .. } => {
            let rows = s.look.lists.get(&id);
            let mut tables: Vec<(String, String)> = s.board.desk().tables.iter().map(|t| (t.id.to_string(), named(&t.name))).collect();
            if rows.is_none() {
                tables.insert(0, (String::new(), "Choose one".into()));
            }
            let now = rows.map_or(String::new(), |r| r.table.id.to_string());
            let which = pick(s, "write-table", "Database", tables, &now,
                move |s: &mut State, to, tx| s.choose_table(id, Id::read(to), tx), k, layer);
            let mut parts = vec![labelled("Database", which)];
            if let Some(rows) = rows {
                let views = rows.table.views.iter().map(|v| (v.id.to_string(), named(&v.name)));
                let view = pick(s, "write-view", "View", views, &rows.view.to_string(),
                    move |s: &mut State, to, tx| if let Some(to) = Id::read(to) { s.choose_view(id, to, tx) }, k, layer);
                parts.push(labelled("Shows the records of the view", view));
            }
            vec![scrolls(parts)]
        }
        What::Timer { minutes, .. } => {
            let choice = |n: u32| {
                let on = *minutes == n;
                el().key(format!("minutes-{n}")).role("radio").label(format!("{n} minutes")).checked(on).focusable(true)
                    .h(TASK).grow(1.0).flex_basis(0.0).center().radius(10.0).motion(SNAPPY).press_scale(0.96)
                    .cursor(Cursor::Pointer).press_on_return().fill(amber().alpha(if on { 0.24 } else { 0.08 }))
                    .border(1.5, if on { amber() } else { Color::TRANSPARENT })
                    .on_press(move |s: &mut State, tx: &mut Tx| s.set_minutes(id, n, None, tx))
                    .child(text(n.to_string()).font(CARD_TITLE).color(if on { ink() } else { amber() }))
            };
            let length = field(Part::Minutes, "Minutes", "25").map(|e| {
                labelled("Minutes", e.input_mode(InputMode::Numeric).on_submit(|s: &mut State, tx| { s.put_down(tx); }))
            });
            vec![scrolls(length.into_iter().chain([
                row().key("lengths").role("radiogroup").label("Common lengths").w_full().gap(6.0).children([15, 25, 50, 90].map(choice)),
            ]).collect())]
        }
        What::Countdown { .. } => {
            let day = DateField::new(&s.when).key("write-day").label("Day").width(None).height(42.0)
                .on_edit(|s: &mut State| &mut s.when)
                .on_change_tx(move |s: &mut State, date: Option<DateValue>, tx| s.choose_day(id, date.and_then(day_of), tx));
            let day = match DateValue::new(s.today.year, s.today.month as u8, s.today.day as u8) {
                Some(today) => day.today(today),
                None => day,
            };
            vec![scrolls(vec![labelled("Day", day.locale("en-GB").build(k, layer).radius(11.0).border(1.0, line_2()).padding(1.0))])]
        }
        What::Goal { .. } => {
            let unit = field(Part::Unit, "What you count", "RM, books, km").map(|e| {
                labelled("What you count", e.on_submit(|s: &mut State, tx| { s.put_down(tx); }))
            });
            vec![scrolls(vec![
                row().w_full().gap(10.0).child(half(number(Part::Now, "So far"))).child(half(number(Part::Target, "Goal"))),
                row().w_full().gap(10.0).child(half(number(Part::Step, "Each press adds"))).child(half(unit)),
            ])]
        }
        What::Habits { habits, .. } => {
            let lines = habits.iter().filter_map(|h| Some(field_of_line(id, h.id, w, "Habit", "What you do every day", &named(&h.name))?));
            vec![lines_of(lines.collect(), "Habits"), new_line(w, "New habit", "Add a habit", InputMode::Text)]
        }
        What::Links { links, .. } => {
            let lines = links.iter().filter_map(|l| {
                let own = title_of(s.board.desk(), &l.address);
                let (shown, _) = link_words(l, own.as_deref());
                let first = field_of_line(id, l.id, w, "Name", "Name", &shown)?;
                let edit = w.edit(Part::Address(l.id)).filter(|_| !l.is_own());
                let wrong = l.target().is_none() && !l.address.trim().is_empty();
                let address = edit.map(|edit| {
                    one_line(edit, Part::Address(l.id), "Address", "https://").input_mode(InputMode::Url).autocorrect(false)
                        .invalid(wrong).border(1.0, if wrong { red() } else { line_2() })
                });
                Some(col().key(format!("link-{}-parts", l.id)).w_full().gap(4.0).child(first).children(address))
            });
            let mut own: Vec<(String, String)> = vec![(String::new(), "Or one of your pages".into())];
            let desk = s.board.desk();
            own.extend(desk.tree().into_iter().map(|(_, p)| (format!("#page/{}", p.id), named(&p.title))));
            own.extend(desk.tables.iter().map(|t| (format!("#database/{}", t.id), named(&t.name))));
            let mine = (own.len() > 1).then(|| {
                pick(s, "write-own", "Add one of your pages or databases", own, "",
                    move |s: &mut State, to, tx| if !to.is_empty() { s.add_own_link(id, to, tx) }, k, layer)
            });
            let new = new_line(w, "New address", "Add an address", InputMode::Url);
            [lines_of(lines.collect(), "Links"), new].into_iter().chain(mine).collect()
        }
        _ => Vec::new(),
    }
}

fn lines_of(lines: Vec<El>, name: &'static str) -> El {
    col().key("write-tasks").role("group").label(name).w_full().grow(1.0).min_h(0.0).scroll(Default::default())
        .child(col().w_full().gap(8.0).children(lines))
}

/// A field for one of what is listed, with a button that removes it.
fn field_of_line(item: Id, id: Id, w: &Writing, name: &str, hint: &'static str, shown: &str) -> Option<El> {
    Some(row().key(format!("row-{id}")).w_full().gap(4.0).items_center()
        .child(one_line(w.edit(Part::Line(id))?, Part::Line(id), name, hint).grow(1.0).min_w(0.0)
            .on_submit(|_: &mut State, tx| tx.focus(Part::NewLine.key(), false)))
        .child(el().key(format!("remove-{id}")).role("button").label(format!("Remove {shown}")).focusable(true)
            .size(TASK, TASK).center().radius(10.0).hover_fill(panel_2()).cursor(Cursor::Pointer).motion(SNAPPY)
            .press_on_return().on_press(move |s: &mut State, tx: &mut Tx| s.remove_line(item, id, tx))
            .child(icon(&icons::CLOSE, 18.0).color(ink_2()))))
}

/// The field that adds one more, with its button.
pub fn new_line(w: &Writing, name: &'static str, hint: &'static str, mode: InputMode) -> El {
    let field = w.edit(Part::NewLine).map(|edit| {
        one_line(edit, Part::NewLine, name, hint).input_mode(mode).autocorrect(mode != InputMode::Url).grow(1.0)
            .on_submit(|s: &mut State, tx| s.add_line(tx))
    });
    row().key("add-row").w_full().gap(8.0).children(field)
        .child(icon_tool("add-new-line", name.replace("New", "Add"), &icons::PLUS)
            .on_press(|s: &mut State, tx: &mut Tx| s.add_line(tx)))
}

/// What stands beside Done: what isn't right yet, or nothing.
pub fn note(w: &Writing) -> Option<String> {
    let wrong = w.wrong()?;
    Some(if wrong.is_empty() { "A number is missing".into() } else { format!("“{wrong}” can’t be used") })
}

/// Where the title leads with Enter.
pub fn after_title(what: &What) -> Option<String> {
    Some(match what {
        What::Card { .. } | What::Note { .. } => Part::Text.key(),
        What::List { .. } | What::Habits { .. } | What::Links { .. } => Part::NewLine.key(),
        What::Records { .. } => "write-table-trigger".into(),
        What::Timer { .. } => Part::Minutes.key(),
        What::Goal { .. } => Part::Now.key(),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use bengkel_model::NAME;

    use super::*;

    #[test]
    fn days_read_as_seen_from_today() {
        let today = Day::read("2026-12-30").unwrap();
        let at = |by: i32, due| when(today.after(by), today, due);
        let all = [0, 1, 2, 6, 7, -1, -3, -400].map(|by| at(by, true).0);
        assert_eq!(all, ["Today", "Tomorrow", "Fri", "Tue", "6 Jan 2027", "1 day late", "3 days late", "400 days late"]);
        assert_eq!([-1, -3].map(|by| at(by, false).0), ["Yesterday", "27 Dec"]);
        assert!(at(-1, true).1 && !at(-1, false).1 && !at(0, true).1);
        assert_eq!(days_to(today.after(24), today), ("24".into(), "days to go"));
        assert_eq!(days_to(today.after(-1200), today), ("1,200".into(), "days ago"));
        assert_eq!(days_to(today, today), (String::new(), "Today"));
    }

    #[test]
    fn as_many_lines_as_fit_or_one_less_and_how_many_more() {
        assert_eq!([0, 3, 4, 9].map(|n| how_many_fit(n, 140.0, TASK)), [0, 3, 2, 2]);
        assert_eq!(how_many_fit(5, 10.0, TASK), 1);
    }

    #[test]
    fn a_link_says_where_it_leads() {
        let link = |name: &str, address: &str| Web { id: NAME, name: name.into(), address: address.into() };
        let words = |l: Web, own: Option<&str>| { let (a, b) = link_words(&l, own); format!("{a} | {b}") };
        assert_eq!(words(link("", "www.krackeddevs.com/labs"), None), "krackeddevs.com | krackeddevs.com");
        assert_eq!(words(link("KD", "krackeddevs.com"), None), "KD | krackeddevs.com");
        assert_eq!(words(link("", "not one"), None), "not one | Not an address");
        assert_eq!(words(link("", "#page/000000000000000a"), Some("Notes")), "Notes | Page");
        assert_eq!(words(link("", "#page/000000000000000a"), None), "Untitled | Not there any more");
    }
}
