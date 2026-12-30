//! What cards, notes and task lists look like: from afar, close by, and while being written in. What is
//! inside a widget is in `widget_view.rs`.

use bengkel_kit::{chip, face, glow, icons, lift, rim, soft, theme::*};
use bengkel_model::{Id, Item, Task, What};
use rune::{
    Color, Cursor, El, InputMode, LineCap, Shape, TextEdit, TextStyle, Tx, canvas, col, el, icon, memo, row, text,
    text_input,
};
use rune_kit::Kit;

use crate::camera::Rect;
use crate::controls::faded;
use crate::draw::handles;
use crate::drawn::drawn;
use crate::hands;
use crate::menus;
use crate::pictures;
use crate::scene::Detail;
use crate::state::{Kept, LABELS_FIT, Part, State, item_key, kind_of};
use crate::widget_view;
use crate::widgets::name_of;

/// A card's label and its colour. The file keeps the word, so others can be added later.
pub const LABELS: [&str; 5] = ["Idea", "To do", "Doing", "Waiting", "Done"];

pub fn label_color(label: &str) -> Color {
    match label {
        "Idea" => amber(),
        "To do" => blue(),
        "Doing" => leaf(),
        "Waiting" => red(),
        _ => ink_2(),
    }
}

pub const PAD: f32 = 16.0;
pub const TASK: f32 = 44.0;
/// What an open thing needs besides its text: its edges, its title and its last row. Labels take 90 more.
const AROUND_WORDS: f32 = 144.0;

/// One thing on the board, `n` of `of`.
pub fn thing(s: &State, item: &Item, n: usize, of: usize, k: &Kit, layer: &mut Vec<El>) -> El {
    if item.what.is_drawn() {
        return drawn(s, item, n, of);
    }
    if matches!(item.what, What::File { .. }) {
        return pictures::file(s, item, n, of);
    }
    if let Some(w) = s.writing.as_ref().filter(|w| w.id == item.id) {
        return open(s, item, w, k, layer);
    }
    let picked = s.is_chosen(item.id);
    let current = s.current == Some(item.id);
    let dragged = s.draw.moving.contains(&item.id);
    let alone = s.picked == Some(item.id) && !item.locked;
    let detail = s.scene.detail;
    let besides = widget_view::besides(s, item);
    memo(item_key(item.id), (item, picked, alone, current, dragged, detail as u8, n, of, look(), hands::right_drags(), besides), || {
        let e = shell(s, item, item.rect(), current).position_in_set(n, of).pointer_buttons(hands::buttons());
        let e = menus::held(e, Some(item.id));
        let e = match &item.what {
            What::Card { .. } | What::Note { .. } => e.role("button").checked(picked),
            // Its ticks are for pressing too, so it is a group of things, not one button.
            _ => e.role("group"),
        };
        let e = if dragged { e.live_offset(&s.nudge) } else { e };
        if detail == Detail::Blocks {
            return e.fill(made_of(item))
                .border(if picked { 10.0 } else { 0.0 }, green())
                .child(from_afar(item));
        }
        let ground = if picked && !look().is_paper() { raised() } else { made_of(item) };
        let e = face(lift(e), ground);
        let e = if picked { glow(e.border(2.0, green()), green(), 34.0) } else { rim(e) };
        let e = e.hover_border(if picked { green() } else { muted() }).children(tape(item))
            .children(inside(s, item, detail == Detail::Full));
        if alone { e.children(handles(item.id, item.size)).child(corner(item)) } else { e }
    })
}

/// What a thing is made of: a label colours its card, and what it is for some widgets.
pub fn made_of(item: &Item) -> Color {
    let plain = match item.what {
        What::Card { .. } => panel(),
        _ => panel_2(),
    };
    let (label, tint) = match &item.what {
        What::Card { label, .. } if !label.is_empty() => (label.as_str(), Some(label_color(label))),
        What::Timer { .. } | What::Countdown { .. } | What::Goal { .. } => ("", Some(widget_view::kind_color(&item.what))),
        _ => ("", None),
    };
    match (look(), label) {
        (Look::Lamp, _) => tint.map_or(plain, |tint| plain.mix(tint, 0.02)),
        (Look::Glass, _) => tint.map_or(plain, |tint| Color { a: plain.a, ..plain.mix(tint, 0.04) }),
        (Look::Kracked, _) => tint.map_or(plain, |tint| plain.mix(tint, 0.025)),
        // Yellow on blue soon turns brown.
        (Look::Blueprint, _) => tint.map_or(plain, |tint| plain.mix(tint, 0.008)),
        (paper, _) => {
            // On the workbench, on a desk, and in a coffee shop.
            let [bench, desk, shop] = match (label, &item.what) {
                ("Idea", _) => [0xFFE27A, 0xFFF0B3, 0xFBDC8E],
                ("To do", _) => [0xBCE0FF, 0xD9EBFC, 0xCBE4E2],
                ("Doing", _) => [0xB7F0BE, 0xD8F3DE, 0xD5E8B8],
                ("Waiting", _) => [0xFFC7BD, 0xFFE0D9, 0xF8D0BC],
                ("Done", _) => [0xE4E0D3, 0xEAE8E1, 0xE6DBC7],
                (_, What::Card { .. }) => [0xFFF6D8, 0xFFFFFF, 0xFFF6E0],
                (_, What::Note { .. }) => [0xFFFDF7, 0xFFFFFF, 0xFFFBF1],
                (_, What::List { .. } | What::Records { .. } | What::Habits { .. }) => [0xF6F8FB, 0xFFFFFF, 0xFBF3E2],
                (_, What::Timer { .. }) => [0xFFEBC4, 0xFFF3DB, 0xFAE2B4],
                (_, What::Countdown { .. }) => [0xEFE9FF, 0xF2EDFF, 0xEFE2F0],
                (_, What::Goal { .. }) => [0xD9F5DC, 0xE4F6E8, 0xE1EDCF],
                (_, What::Links { .. }) => [0xE3F1FF, 0xE8F3FC, 0xDCEBE7],
                // Drawn ones say themselves what they are made of (`drawn.rs`).
                _ => [0xFFFFFF; 3],
            };
            Color::srgb(match paper {
                Look::Paper => desk,
                Look::Kopitiam => shop,
                _ => bench,
            })
        }
    }
}

/// What holds a note on the mat.
fn tape(item: &Item) -> Option<El> {
    (look() == Look::Bench && matches!(item.what, What::Note { .. })).then(|| {
        el().key("tape").absolute(item.size[0] / 2.0 - 40.0, -12.0).size(80.0, 24.0).radius(1.5).a11y_hidden().inert()
            .fill(Color::srgba(0xF2D98CB8)).shadow(1.0, 3.0, shade().alpha(0.25))
    })
}

/// Paper on the workbench has nearly square corners, and a drawing has sharp ones.
pub fn corners() -> f32 {
    match look() {
        Look::Bench => 5.0,
        Look::Blueprint => 3.0,
        Look::Kopitiam => 8.0,
        Look::Paper | Look::Kracked => 10.0,
        _ => RADIUS,
    }
}

/// The part every thing shares, whatever is in it.
fn shell(s: &State, item: &Item, [x, y, w, h]: Rect, current: bool) -> El {
    let id = item.id;
    col().key(item_key(id)).absolute(x, y).size(w, h).padding(PAD).gap(8.0).radius(corners())
        .motion(SMOOTH).cursor(Cursor::Pointer).label(spoken(s, item))
        .focusable(true).tab_index(if current { 0 } else { -1 })
        .press_on_return()
        .on_press(move |s: &mut State, tx: &mut Tx| s.press(id, tx))
        .on_drag(move |s: &mut State, d, tx| s.drag_item(id, d, tx))
        .on_key(move |s: &mut State, e, tx| s.item_key(id, e, tx))
        .on_secondary_press_local(move |s: &mut State, p, tx| s.click_menu(Some(id), p, tx))
}

/// What a screen reader says for it.
pub fn spoken(s: &State, item: &Item) -> String {
    let (title, kind) = (name_of(s, item), kind_of(item));
    let kind = if item.locked { format!("{kind}, locked") } else { kind.to_string() };
    match &item.what {
        What::Card { text, label, .. } => {
            let label = if label.is_empty() { String::new() } else { format!(" {label}.") };
            format!("{title}. {kind}.{label} {text}")
        }
        What::Note { text, .. } => format!("{title}. {kind}. {text}"),
        What::List { tasks, .. } => format!("{title}. {kind}. {}", so_far(tasks)),
        What::File { .. } => format!("{title}. {kind}. {}", pictures::spoken(s, item)),
        _ if item.what.is_drawn() => if title == kind_of(item) { kind } else { format!("{title}. {kind}") },
        _ if title == kind => format!("{kind}. {}", widget_view::spoken(s, item)),
        _ => format!("{title}. {kind}. {}", widget_view::spoken(s, item)),
    }
}

fn so_far(tasks: &[Task]) -> String {
    match tasks.len() {
        0 => "No tasks yet".into(),
        all => format!("{} of {all} done", tasks.iter().filter(|t| t.done).count()),
    }
}

fn title(words: &str, font: TextStyle) -> El {
    let empty = words.trim().is_empty();
    text(if empty { "Untitled".to_string() } else { words.to_string() })
        .font(font).color(if empty { muted() } else { ink() }).truncate()
}

fn inside(s: &State, item: &Item, full: bool) -> Vec<El> {
    let [w, h] = [item.size[0] - 2.0 * PAD, item.size[1] - 2.0 * PAD];
    match &item.what {
        What::Card { title: name, text: words, label } => {
            let mut all = Vec::new();
            let named = !name.trim().is_empty() || words.trim().is_empty();
            if named {
                all.push(title(name, CARD_TITLE).key("title"));
            }
            let used = if named { 28.0 } else { 0.0 } + if label.is_empty() { 0.0 } else { 30.0 };
            all.extend(long_text(words, BODY, 18.0, [w, h - used], full));
            if !label.is_empty() {
                all.push(el().key("space").grow(1.0));
                all.push(row().key("label").child(chip(label, label_color(label))));
            }
            all
        }
        What::Note { title: name, text: words } => {
            let mut all = Vec::new();
            let named = !name.trim().is_empty() || words.trim().is_empty();
            if named {
                all.push(title(name, TITLE).key("title"));
            }
            let used = if named { 32.0 } else { 0.0 };
            all.extend(long_text(words, WORDS, 21.0, [w, h - used], full));
            all
        }
        What::List { title: name, tasks } => {
            let head = row().key("head").w_full().gap(12.0).items_center()
                .child(title(name, TITLE).grow(1.0).min_w(0.0))
                .child(text(so_far(tasks)).font(NUMBER).color(muted()));
            // As many as fit, and how many more there are.
            let room = (((h - 32.0 - TASK - 8.0) / TASK).floor() as usize).max(1);
            let shown = if tasks.len() > room { room.saturating_sub(1).max(1) } else { tasks.len() };
            let mut rows: Vec<El> = tasks[..shown].iter().map(|t| task(item.id, t, full)).collect();
            if shown < tasks.len() {
                let more = format!("{} more", tasks.len() - shown);
                rows.push(row().h(TASK).px(8.0).items_center()
                    .child(text(more).font(WORDS).color(muted())));
            }
            vec![head, col().key("tasks").w_full().grow(1.0).min_h(0.0).children(rows), add_task_row(item.id)]
        }
        _ => widget_view::inside(s, item, full),
    }
}

/// The text, or lines in its place while it would be too small to read.
fn long_text(words: &str, font: TextStyle, line: f32, [w, h]: [f32; 2], full: bool) -> Option<El> {
    let words = words.trim();
    if words.is_empty() {
        return None;
    }
    let lines = ((h / line).floor() as usize).max(1);
    if full {
        let font = font.lh(line);
        return Some(text(words.to_string()).key("text").font(font).color(ink_2()).w_full().max_lines(lines));
    }
    let letters = words.chars().count() as f32 * line * 0.38;
    let needed = ((letters / w).ceil() as usize).clamp(1, lines);
    let mut shape = Shape::new();
    for i in 0..needed {
        let part = if i + 1 == needed { (letters / w - i as f32).clamp(0.25, 1.0) } else { 1.0 };
        shape = soft_line(shape, [0.0, i as f32 * line + 5.0], w * part, 7.0, ink_2().alpha(0.28));
    }
    Some(canvas(shape).key("lines").size(w, needed as f32 * line))
}

/// A soft line where text would be too small to read.
pub fn soft_line(shape: Shape, [x, y]: [f32; 2], w: f32, thick: f32, color: Color) -> Shape {
    let r = thick / 2.0;
    shape.line([x + r, y + r], [x + w.max(thick) - r, y + r], thick, LineCap::Round, color)
}

/// The same thing from far away: a line for its title and a few for what is in it.
pub fn from_afar(item: &Item) -> El {
    let [w, h] = [item.size[0] - 2.0 * PAD, item.size[1] - 2.0 * PAD];
    let named = Some(item.title()).filter(|t| !t.trim().is_empty() || !item.what.is_widget()).unwrap_or(kind_of(item));
    let long = (named.chars().count() as f32 * 10.0).clamp(40.0, w);
    let mut shape = soft_line(Shape::new(), [0.0, 0.0], long, 18.0, ink().alpha(0.55));
    match &item.what {
        What::Card { label, .. } if !label.is_empty() => {
            shape = soft_line(shape, [0.0, h - 22.0], 72.0, 22.0, label_color(label).alpha(0.8));
        }
        What::Card { .. } => {}
        What::Note { text, .. } => {
            let lines = (text.chars().count() as f32 * 8.0 / w).ceil().min((h - 40.0) / 28.0) as usize;
            for i in 0..lines {
                let part = if i + 1 == lines { 0.6 } else { 1.0 };
                shape = soft_line(shape, [0.0, 40.0 + 28.0 * i as f32], w * part, 10.0, ink_2().alpha(0.3));
            }
        }
        What::List { tasks, .. } => {
            let room = ((h - 40.0) / TASK).max(0.0) as usize;
            for (i, t) in tasks.iter().take(room).enumerate() {
                let y = 46.0 + TASK * i as f32;
                let color = if t.done { green() } else { ink_2().alpha(0.4) };
                shape = soft_line(shape, [0.0, y], 20.0, 20.0, color);
                let long = (t.text.chars().count() as f32 * 8.0).clamp(30.0, w - 34.0);
                shape = soft_line(shape, [34.0, y + 5.0], long, 10.0, ink_2().alpha(0.3));
            }
        }
        _ => shape = widget_view::sketch(shape, item, [w, h]),
    }
    canvas(shape).key("afar").size(w, h)
}

/// The box in front of a task.
pub fn tick_box(done: bool) -> El {
    let e = el().size(22.0, 22.0).center().radius(7.0).fill(if done { green() } else { bg() })
        .border(1.5, if done { green() } else { muted() }).motion(SNAPPY);
    if done { glow(e, green(), 12.0) } else { e }
        .children(done.then(|| icon(&icons::CHECK, 18.0).color(on_green())))
}

fn task(item: Id, t: &Task, full: bool) -> El {
    let id = t.id;
    let words = if full {
        let e = text(t.text.clone()).font(FIELD).color(if t.done { muted() } else { ink() }).truncate();
        if t.done { e.strike(0, t.text.len(), Some(muted())) } else { e }
    } else {
        let long = (t.text.chars().count() as f32 * 7.5).clamp(24.0, 240.0);
        canvas(soft_line(Shape::new(), [0.0, 7.0], long, 8.0, ink_2().alpha(0.3))).size(long, 22.0)
    };
    row().key(format!("task-{id}")).role("checkbox").label(t.text.clone()).checked(t.done)
        .focusable(true).w_full().h(TASK).px(8.0).gap(12.0).items_center().radius(10.0)
        .hover_fill(soft()).cursor(Cursor::Pointer).motion(SNAPPY).press_on_return()
        .on_press(move |s: &mut State, tx: &mut Tx| s.tick(item, id, tx))
        .child(tick_box(t.done)).child(words)
}

fn add_task_row(item: Id) -> El {
    row().key("add-task").role("button").label("Add a task").focusable(true).w_full().h(TASK)
        .px(8.0).gap(12.0).items_center().radius(10.0).hover_fill(soft())
        .cursor(Cursor::Pointer).motion(SNAPPY).press_on_return()
        .on_press(move |s: &mut State, tx: &mut Tx| s.write(item, Some(Part::NewLine), tx))
        .child(el().size(22.0, 22.0).center().child(icon(&icons::PLUS, 18.0).color(green())))
        .child(text("Add a task").font(WORDS).color(ink_2()))
}

/// The knob a picked-up thing is made larger or smaller by. It lies on the corner, half outside, so that it
/// covers none of a widget's buttons.
fn corner(item: &Item) -> El {
    let (id, [w, h]) = (item.id, item.size);
    el().key("corner").absolute(w - 23.0, h - 23.0).size(44.0, 44.0).cursor(Cursor::ResizeNwse)
        .a11y_hidden().center()
        .on_drag(move |s: &mut State, d, tx| s.resize_item(id, d, tx))
        .child(el().size(16.0, 16.0).radius(8.0).fill(raised()).border(2.0, green()))
}

// ---- Being written in ------------------------------------------------------------------------

fn field(edit: &TextEdit, part: Part, name: &str, hint: &'static str, font: TextStyle) -> El {
    text_input(edit, font).key(part.key()).label(name.to_string()).placeholder(hint, muted())
        .color(ink()).caret(green(), green().alpha(0.3)).w_full().radius(10.0).fill(bg())
        .border(1.0, line_2()).autocorrect(true)
        .on_edit_opt(move |s: &mut State| s.writing.as_mut()?.part(part))
        .on_input_change(move |s: &mut State, tx| s.wrote(part, tx))
}

pub fn one_line(edit: &TextEdit, part: Part, name: &str, hint: &'static str) -> El {
    field(edit, part, name, hint, FIELD).single_line().h(TASK).padding(12.0)
}

fn open(s: &State, item: &Item, w: &crate::state::Writing, k: &Kit, layer: &mut Vec<El>) -> El {
    let id = item.id;
    let rect = s.rect_of(item);
    let e = lift(shell(s, item, rect, true)).role("group").cursor(Cursor::Grab).gap(12.0)
        .fill(solid(raised())).border(2.0, green())
        .on_escape(|s: &mut State, tx| { s.put_down(tx); });
    let e = if s.draw.moving.contains(&id) { e.live_offset(&s.nudge) } else { e };
    let kind = kind_of(item);
    let done = bengkel_kit::main_tool("done", "Done writing").h(TASK)
        .on_press(|s: &mut State, tx: &mut Tx| { s.put_down(tx); })
        .child(text("Done").font(CARD_TITLE).color(on_green()));
    let title = w.edit(Part::Title).map(|edit| {
        let next = widget_view::after_title(&item.what);
        one_line(edit, Part::Title, &format!("{kind} title"), "Title").on_submit(move |s: &mut State, tx| match &next {
            Some(next) => tx.focus(next.clone(), false),
            None => { s.put_down(tx); }
        })
    });
    let e = e.children(title);
    // A long text scrolls inside its frame, with the line being written in sight. The field is at least
    // as tall as the frame, so a press anywhere in there writes.
    let words = |rest: f32| {
        let Some(edit) = w.edit(Part::Text) else { return el() };
        let input = field(edit, Part::Text, &format!("{kind} text"), "Write something", FIELD.lh(24.0))
            .fill(Color::TRANSPARENT).border(0.0, Color::TRANSPARENT).min_h(rect[3] - rest - 2.0)
            .focus_ring(2.0, -2.0, green_bright()).reveal_caret_on_focus(true)
            .padding(12.0).return_inserts_newline(true)
            .on_submit(|s: &mut State, tx| { s.put_down(tx); });
        col().key("write-words").w_full().grow(1.0).min_h(0.0).radius(10.0).fill(bg()).border(1.0, line_2())
            .scroll(Default::default()).child(input)
    };
    // With the bars out of the way, what can't wait is here: undo, and that nothing is saved.
    let tight = s.tight();
    let undo = tight.then(|| {
        faded(bengkel_kit::icon_tool("undo", "Undo", &icons::UNDO).h(TASK), s.board.can_undo()).on_press(State::undo)
    });
    let foot = |count: String| {
        let lost = tight && s.kept() == Kept::Nowhere;
        let (words, color) = if lost { ("Not saved".to_string(), red()) } else { (count, muted()) };
        row().key("foot").w_full().gap(10.0).items_center().children(undo)
            .child(text(words).font(NUMBER).color(color).grow(1.0)).child(done)
    };
    match &item.what {
        What::Card { label, .. } => {
            let labels = (rect[3] >= LABELS_FIT).then(|| labels(id, label));
            let rest = if labels.is_some() { AROUND_WORDS + 90.0 } else { AROUND_WORDS };
            e.child(words(rest)).children(labels).child(foot(String::new()))
        }
        What::Note { text: long, .. } => {
            let n = long.split_whitespace().count();
            let count = format!("{n} word{}", if n == 1 { "" } else { "s" });
            e.child(words(AROUND_WORDS)).child(foot(count))
        }
        What::List { tasks, .. } => {
            let rows = tasks.iter().filter_map(|t| Some(open_task(id, t, w.edit(Part::Line(t.id))?)));
            let list = col().key("write-tasks").role("group").label("Tasks").w_full().grow(1.0)
                .min_h(0.0).scroll(Default::default())
                .child(col().w_full().gap(8.0).children(rows));
            let add = widget_view::new_line(w, "New task", "Add a task", InputMode::Text);
            e.child(list).child(add).child(foot(so_far(tasks)))
        }
        _ => {
            let parts = widget_view::form(s, item, w, k, layer);
            e.children(parts).child(foot(widget_view::note(w).unwrap_or_default()))
        }
    }
}

fn open_task(item: Id, t: &Task, edit: &TextEdit) -> El {
    let id = t.id;
    let square = |key: String| {
        el().key(key).focusable(true).size(TASK, TASK).center().radius(10.0)
            .hover_fill(panel_2()).cursor(Cursor::Pointer).motion(SNAPPY).press_on_return()
    };
    row().key(format!("row-{id}")).w_full().gap(4.0).items_center()
        .child(square(format!("tick-{id}")).role("checkbox").label(t.text.clone()).checked(t.done)
            .on_press(move |s: &mut State, tx: &mut Tx| s.tick(item, id, tx)).child(tick_box(t.done)))
        .child(one_line(edit, Part::Line(id), "Task", "Task").grow(1.0).min_w(0.0)
            .on_submit(|_: &mut State, tx| tx.focus(Part::NewLine.key(), false)))
        .child(square(format!("remove-{id}")).role("button").label(format!("Remove {}", t.text))
            .on_press(move |s: &mut State, tx: &mut Tx| s.remove_line(item, id, tx))
            .child(icon(&icons::CLOSE, 18.0).color(ink_2())))
}

/// The labels, one press away.
fn labels(id: Id, now: &str) -> El {
    let choice = |name: &'static str, value: &'static str| {
        let on = now == value;
        let color = if value.is_empty() { ink_2() } else { label_color(value) };
        el().key(format!("label-{name}")).role("radio").label(name).checked(on).focusable(true)
            .h(36.0).grow(1.0).center().radius(9.0).motion(SNAPPY).press_scale(0.96)
            .cursor(Cursor::Pointer).press_on_return()
            .fill(color.alpha(if on { 0.24 } else { 0.08 }))
            .border(1.5, if on { color } else { Color::TRANSPARENT })
            .on_press(move |s: &mut State, tx: &mut Tx| s.set_label(id, value, tx))
            .child(text(name).font(SMALL).color(if on { ink() } else { color }))
    };
    let [idea, to_do, doing, waiting, done] = LABELS.map(|l| choice(l, l));
    col().key("labels").role("radiogroup").label("Label").w_full().gap(6.0)
        .child(row().w_full().gap(6.0).children([choice("None", ""), idea, to_do]))
        .child(row().w_full().gap(6.0).children([doing, waiting, done]))
}
