//! What cards, notes and task lists look like: from afar, close by, and while being written in.

use bengkel_kit::{chip, icons, lift, theme::*};
use bengkel_model::{Id, Item, Task, What};
use rune::{
    Color, Cursor, El, LineCap, Shape, TextEdit, TextStyle, Tx, canvas, col, el, icon, memo, row, text, text_input,
};

use crate::camera::Rect;
use crate::scene::Detail;
use crate::state::{Part, State, item_key, kind_of};

/// A card's label and its colour. The file keeps the word, so others can be added later.
const LABELS: [&str; 5] = ["Idea", "To do", "Doing", "Waiting", "Done"];

fn label_color(label: &str) -> Color {
    match label {
        "Idea" => amber(),
        "To do" => blue(),
        "Doing" => green(),
        "Waiting" => red(),
        _ => ink_2(),
    }
}

/// The colour a thing has from afar.
fn tint(item: &Item) -> Color {
    match &item.what {
        What::Card { label, .. } => label_color(label),
        What::Note { .. } => ink_2(),
        What::List { .. } => green(),
    }
}

const PAD: f32 = 16.0;
const TASK: f32 = 44.0;

/// One thing on the board, `n` of `of`.
pub fn thing(s: &State, item: &Item, n: usize, of: usize) -> El {
    if let Some(w) = s.writing.as_ref().filter(|w| w.id == item.id) {
        return open(s, item, w);
    }
    let picked = s.picked == Some(item.id);
    let current = s.current == Some(item.id);
    let dragged = s.dragged == Some(item.id);
    let detail = s.scene.detail;
    memo(item_key(item.id), (item, picked, current, dragged, detail as u8, n, of), || {
        let e = shell(item, item.rect(), current).position_in_set(n, of);
        let e = match &item.what {
            // Its ticks are for pressing too, so it is a group of things, not one button.
            What::List { .. } => e.role("group"),
            _ => e.role("button").checked(picked),
        };
        let e = if dragged { e.live_offset(&s.nudge) } else { e };
        if detail == Detail::Blocks {
            return e.fill(panel_2().mix(tint(item), 0.02))
                .border(if picked { 10.0 } else { 0.0 }, green())
                .child(from_afar(item));
        }
        let ground = match item.what {
            What::Card { .. } => panel(),
            _ => panel_2(),
        };
        let edge = if picked { green() } else { line_2() };
        let e = lift(e).fill(if picked { raised() } else { ground })
            .border(if picked { 2.0 } else { 1.0 }, edge)
            .hover_border(if picked { green() } else { muted() })
            .children(inside(item, detail == Detail::Full));
        if picked { e.child(corner(item)) } else { e }
    })
}

/// The part every thing shares, whatever is in it.
fn shell(item: &Item, [x, y, w, h]: Rect, current: bool) -> El {
    let id = item.id;
    col().key(item_key(id)).absolute(x, y).size(w, h).padding(PAD).gap(8.0).radius(RADIUS)
        .motion(SMOOTH).cursor(Cursor::Pointer).label(spoken(item))
        .focusable(true).tab_index(if current { 0 } else { -1 })
        .press_on_return()
        .on_press(move |s: &mut State, tx: &mut Tx| s.press(id, tx))
        .on_drag(move |s: &mut State, d, tx| s.drag_item(id, d, tx))
        .on_key(move |s: &mut State, e, tx| s.item_key(id, e, tx))
}

/// What a screen reader says for it.
fn spoken(item: &Item) -> String {
    let title = Some(item.title().trim()).filter(|t| !t.is_empty()).unwrap_or("Untitled");
    let kind = kind_of(item);
    match &item.what {
        What::Card { text, label, .. } => {
            let label = if label.is_empty() { String::new() } else { format!(" {label}.") };
            format!("{title}. {kind}.{label} {text}")
        }
        What::Note { text, .. } => format!("{title}. {kind}. {text}"),
        What::List { tasks, .. } => format!("{title}. {kind}. {}", so_far(tasks)),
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

fn inside(item: &Item, full: bool) -> Vec<El> {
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
fn soft_line(shape: Shape, [x, y]: [f32; 2], w: f32, thick: f32, color: Color) -> Shape {
    let r = thick / 2.0;
    shape.line([x + r, y + r], [x + w.max(thick) - r, y + r], thick, LineCap::Round, color)
}

/// The same thing from far away: a line for its title and a few for what is in it.
fn from_afar(item: &Item) -> El {
    let [w, h] = [item.size[0] - 2.0 * PAD, item.size[1] - 2.0 * PAD];
    let long = (item.title().chars().count() as f32 * 10.0).clamp(40.0, w);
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
    }
    canvas(shape).key("afar").size(w, h)
}

/// The box in front of a task.
fn tick_box(done: bool) -> El {
    el().size(22.0, 22.0).center().radius(7.0).fill(if done { green() } else { bg() })
        .border(1.5, if done { green() } else { muted() }).motion(SNAPPY)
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
        .hover_fill(raised()).cursor(Cursor::Pointer).motion(SNAPPY).press_on_return()
        .on_press(move |s: &mut State, tx: &mut Tx| s.tick(item, id, tx))
        .child(tick_box(t.done)).child(words)
}

fn add_task_row(item: Id) -> El {
    row().key("add-task").role("button").label("Add a task").focusable(true).w_full().h(TASK)
        .px(8.0).gap(12.0).items_center().radius(10.0).hover_fill(raised())
        .cursor(Cursor::Pointer).motion(SNAPPY).press_on_return()
        .on_press(move |s: &mut State, tx: &mut Tx| s.write(item, Some(Part::NewTask), tx))
        .child(el().size(22.0, 22.0).center().child(icon(&icons::PLUS, 18.0).color(green())))
        .child(text("Add a task").font(WORDS).color(ink_2()))
}

/// The corner a picked-up thing is made larger or smaller by.
fn corner(item: &Item) -> El {
    let (id, [w, h]) = (item.id, item.size);
    el().key("corner").absolute(w - 44.0, h - 44.0).size(44.0, 44.0).cursor(Cursor::ResizeNwse)
        .a11y_hidden().items_end().justify_end().padding(5.0)
        .on_drag(move |s: &mut State, d, tx| s.resize_item(id, d, tx))
        .child(icon(&icons::CORNER, 20.0).color(ink_2()))
}

// ---- Being written in ------------------------------------------------------------------------

fn field(edit: &TextEdit, part: Part, name: &str, hint: &'static str, font: TextStyle) -> El {
    text_input(edit, font).key(part.key()).label(name.to_string()).placeholder(hint, muted())
        .color(ink()).caret(green(), green().alpha(0.3)).w_full().radius(10.0).fill(bg())
        .border(1.0, line_2()).autocorrect(true)
        .on_edit_opt(move |s: &mut State| s.writing.as_mut()?.part(part))
        .on_input_change(move |s: &mut State, tx| s.wrote(part, tx))
}

fn one_line(edit: &TextEdit, part: Part, name: &str, hint: &'static str) -> El {
    field(edit, part, name, hint, FIELD).single_line().h(TASK).padding(12.0)
}

fn open(s: &State, item: &Item, w: &crate::state::Writing) -> El {
    let id = item.id;
    let e = lift(shell(item, s.rect_of(item), true)).role("group").cursor(Cursor::Grab).gap(12.0)
        .fill(raised()).border(2.0, green())
        .on_escape(|s: &mut State, tx| { s.put_down(tx); });
    let e = if s.dragged == Some(id) { e.live_offset(&s.nudge) } else { e };
    let kind = kind_of(item);
    let done = bengkel_kit::main_tool("done", "Done writing").h(40.0)
        .on_press(|s: &mut State, tx: &mut Tx| { s.put_down(tx); })
        .child(text("Done").font(CARD_TITLE).color(on_green()));
    let e = e.child(one_line(&w.title, Part::Title, &format!("{kind} title"), "Title")
        .on_submit(move |s: &mut State, tx| {
            let next = if s.board.get(id).is_some_and(|i| i.text().is_some()) { Part::Text } else { Part::NewTask };
            tx.focus(next.key(), false);
        }));
    let words = || {
        field(&w.text, Part::Text, &format!("{kind} text"), "Write something", FIELD.lh(24.0))
            .grow(1.0).min_h(0.0).padding(12.0).return_inserts_newline(true)
            .on_submit(|s: &mut State, tx| { s.put_down(tx); })
    };
    match &item.what {
        What::Card { label, .. } => e.child(words()).child(labels(id, label))
            .child(row().key("foot").w_full().justify_end().child(done)),
        What::Note { text: long, .. } => {
            let n = long.split_whitespace().count();
            let count = format!("{n} word{}", if n == 1 { "" } else { "s" });
            e.child(words()).child(row().key("foot").w_full().items_center()
                .child(text(count).font(NUMBER).color(muted()).grow(1.0)).child(done))
        }
        What::List { tasks, .. } => {
            let rows = tasks.iter().zip(&w.tasks).map(|(t, (_, edit))| open_task(id, t, edit));
            let list = col().key("write-tasks").role("group").label("Tasks").w_full().grow(1.0)
                .min_h(0.0).scroll(Default::default())
                .child(col().w_full().gap(8.0).children(rows));
            let add = row().key("add-row").w_full().gap(8.0)
                .child(one_line(&w.new_task, Part::NewTask, "New task", "Add a task").grow(1.0)
                    .on_submit(|s: &mut State, tx| s.add_task(tx)))
                .child(bengkel_kit::icon_tool("add-task", "Add task", &icons::PLUS)
                    .on_press(|s: &mut State, tx: &mut Tx| s.add_task(tx)));
            e.child(list).child(add).child(row().key("foot").w_full().items_center()
                .child(text(so_far(tasks)).font(NUMBER).color(muted()).grow(1.0)).child(done))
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
        .child(one_line(edit, Part::Task(id), "Task", "Task").grow(1.0).min_w(0.0)
            .on_submit(|_: &mut State, tx| tx.focus(Part::NewTask.key(), false)))
        .child(square(format!("remove-{id}")).role("button").label(format!("Remove {}", t.text))
            .on_press(move |s: &mut State, tx: &mut Tx| s.remove_task(item, id, tx))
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
