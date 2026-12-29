//! Kracked Bengkel's board, drawn by Rune: 200 cards you can move, a note you type in and a task
//! list. It exists to answer one question, whether Rune is good enough to rebuild the app in.

#![forbid(unsafe_code)]

mod camera;
mod items;
#[cfg(feature = "kit")]
mod kit;
mod scene;
mod theme;

use rune::{
    App, AppSpec, Color, Cursor, Cx, Drag, El, Key, KeyEvent, LineCap, Live, LiveRegion,
    LiveShape, MagnifyEvent, Phase, Shadow, Shape, TextEdit, Tx, WheelEvent, canvas, canvas_live,
    col, el, memo, row, text, text_input,
};

use camera::{Camera, Rect};
use items::{CARD, CARDS, Card, NOTE, TAGS, TASKS, Task, Towards};
use scene::{Detail, Scene};
use theme::*;

pub struct State {
    camera: Camera,
    scene: Scene,
    dots: LiveShape,
    cards: Vec<Card>,
    selected: Option<usize>,
    /// The card Tab lands on; the arrow keys move it.
    current: usize,
    note: TextEdit,
    tasks: Vec<Task>,
    new_task: TextEdit,
    next_task: u32,
    #[cfg(feature = "kit")]
    kit: kit::Trial,
}

impl Default for State {
    fn default() -> Self {
        let tasks = items::tasks();
        Self {
            camera: Camera::default(),
            scene: Scene::default(),
            dots: LiveShape::new(Shape::new()),
            cards: items::cards(),
            selected: None,
            current: 0,
            note: items::note(),
            next_task: tasks.len() as u32 + 1,
            tasks,
            new_task: TextEdit::new(""),
            #[cfg(feature = "kit")]
            kit: kit::Trial::default(),
        }
    }
}

// ---- What happens ----------------------------------------------------------------------------

/// After moving or zooming the board: draws the next frame from the live values alone, unless
/// other cards have to be laid out first.
fn moved(s: &mut State, tx: &mut Tx) {
    if s.scene.follow(&s.camera) {
        tx.instant();
    } else {
        tx.live_only();
    }
}

/// The note and the tasks side by side, or only the note where both would be too small to read.
fn show_start(s: &State) {
    let both = [NOTE[0], NOTE[1], TASKS[0] + TASKS[2], NOTE[3]];
    let start = if s.camera.view()[0] >= both[2] + 48.0 { both } else { NOTE };
    s.camera.fit(start, 16.0, 1.0);
}

fn show_all(s: &mut State, tx: &mut Tx) {
    let mut all = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for [x, y, w, h] in s.cards.iter().map(Card::rect).chain([NOTE, TASKS]) {
        all = [all[0].min(x), all[1].min(y), all[2].max(x + w), all[3].max(y + h)];
    }
    s.camera.fit([all[0], all[1], all[2] - all[0], all[3] - all[1]], 24.0, 1.0);
    moved(s, tx);
}

fn drag_board(s: &mut State, d: &mut Drag, tx: &mut Tx) {
    match d.phase {
        Phase::Down => s.camera.hold(),
        Phase::Move => s.camera.follow(d.dx, d.dy),
        Phase::Up => {}
    }
    moved(s, tx);
}

/// A mouse drags any card. A finger first selects a card and then drags it, so that swiping
/// across a full board moves the board.
fn drag_card(s: &mut State, i: usize, d: &mut Drag, tx: &mut Tx) {
    if d.touch && s.selected != Some(i) {
        return drag_board(s, d, tx);
    }
    let zoom = s.camera.zoom.get();
    let Some(card) = s.cards.get_mut(i) else { return };
    match d.phase {
        Phase::Down => tx.live_only(),
        Phase::Move => {
            card.nudge.set([d.dx / zoom, d.dy / zoom]);
            // The first move selects the card, which draws it above the others.
            if s.selected == Some(i) {
                tx.live_only();
            } else {
                s.selected = Some(i);
                s.current = i;
                tx.instant();
            }
        }
        Phase::Up => {
            let [x, y] = card.nudge.get();
            card.nudge.snap([0.0; 2]);
            if d.cancelled() || (x == 0.0 && y == 0.0) {
                tx.live_only();
            } else {
                card.at = [card.at[0] + x, card.at[1] + y];
                tx.instant();
            }
        }
    }
}

fn wheel(s: &mut State, e: WheelEvent, tx: &mut Tx) -> bool {
    let (dx, dy) = if e.mods.shift && e.dx == 0.0 { (e.dy, 0.0) } else { (e.dx, e.dy) };
    s.camera.pan_by(dx, dy);
    moved(s, tx);
    true
}

fn pinch(s: &mut State, e: MagnifyEvent, tx: &mut Tx) -> bool {
    let factor = match e.ticks {
        Some(ticks) => 1.2f32.powf(ticks),
        None => (1.0 + e.delta).max(0.01),
    };
    s.camera.zoom_at(factor, [e.x, e.y]);
    moved(s, tx);
    true
}

fn towards(key: &Key) -> Option<Towards> {
    Some(match key {
        Key::Left => Towards::Left,
        Key::Right => Towards::Right,
        Key::Up => Towards::Up,
        Key::Down => Towards::Down,
        _ => return None,
    })
}

fn step(way: Towards, by: f32) -> [f32; 2] {
    match way {
        Towards::Left => [-by, 0.0],
        Towards::Right => [by, 0.0],
        Towards::Up => [0.0, -by],
        Towards::Down => [0.0, by],
    }
}

/// Zoom keys work anywhere on the board outside a text field.
fn zoom_key(s: &mut State, key: &Key, tx: &mut Tx) -> bool {
    let Key::Text(t) = key else { return false };
    match t.as_str() {
        "+" | "=" => s.camera.zoom_middle(1.25),
        "-" | "_" => s.camera.zoom_middle(0.8),
        "0" => show_all(s, tx),
        _ => return false,
    }
    moved(s, tx);
    true
}

fn board_key(s: &mut State, e: &KeyEvent, tx: &mut Tx) -> bool {
    if let Some(way) = towards(&e.key) {
        let [dx, dy] = step(way, 80.0);
        s.camera.pan_by(-dx, -dy);
        moved(s, tx);
        return true;
    }
    zoom_key(s, &e.key, tx)
}

fn card_key(s: &mut State, i: usize, e: &KeyEvent, tx: &mut Tx) -> bool {
    if let Some(way) = towards(&e.key) {
        if e.mods.shift {
            let [dx, dy] = step(way, 20.0);
            let card = &mut s.cards[i];
            card.at = [card.at[0] + dx, card.at[1] + dy];
            s.camera.reveal(card.rect());
        } else if let Some(next) = items::nearest(&s.cards, i, way) {
            s.current = next;
            s.camera.reveal(s.cards[next].rect());
            tx.focus(card_name(next), true);
        }
        s.scene.follow(&s.camera);
        tx.instant();
        return true;
    }
    if e.key == Key::Escape && s.selected.take().is_some() {
        return true;
    }
    zoom_key(s, &e.key, tx)
}

fn select(s: &mut State, i: usize) {
    s.current = i;
    s.selected = if s.selected == Some(i) { None } else { Some(i) };
}

fn add_card(s: &mut State, tx: &mut Tx) {
    let ([w, h], [x, y], zoom) = (s.camera.view(), s.camera.pan.get(), s.camera.zoom.get());
    let i = s.cards.len();
    s.cards.push(Card {
        title: format!("New card {}", i + 1 - CARDS),
        body: "Drag it anywhere, or press Shift and an arrow key.",
        tag: 3,
        progress: 0.0,
        at: [(w / 2.0 - x) / zoom - CARD[0] / 2.0, (h / 2.0 - y) / zoom - CARD[1] / 2.0],
        nudge: Live::new([0.0; 2]),
    });
    s.selected = Some(i);
    s.current = i;
    tx.focus(card_name(i), false);
    tx.announce("Card added", LiveRegion::Polite);
}

fn add_task(s: &mut State, tx: &mut Tx) {
    let words = s.new_task.text.trim().to_string();
    if words.is_empty() {
        return;
    }
    tx.announce(format!("Added {words}"), LiveRegion::Polite);
    s.tasks.push(Task { id: s.next_task, text: words, done: false });
    s.next_task += 1;
    s.new_task.clear();
    tx.scroll_to_bottom("tasks-list");
}

// ---- What it looks like ----------------------------------------------------------------------

fn card_name(i: usize) -> String {
    format!("card-{i}")
}

fn tag_color(tag: usize) -> Color {
    [green(), blue(), red(), amber(), ink_2()][tag % 5]
}

fn lift(e: El) -> El {
    e.box_shadow(Shadow {
        x: 0.0,
        y: 8.0,
        blur: 20.0,
        spread: -12.0,
        color: shade(),
        inset: false,
    })
}

fn chip(label: &str, color: Color) -> El {
    el().h(22.0).px(8.0).center().radius(6.0).fill(color.alpha(0.14))
        .child(text(label.to_string()).font(SMALL).color(color))
}

fn button(key: &'static str, name: &'static str, inside: El) -> El {
    el().key(key).role("button").label(name).focusable(true).h(44.0).min_w(44.0).px(12.0).center()
        .radius(10.0).fill(panel_2()).hover_fill(raised()).press_scale(0.96).motion(SNAPPY)
        .cursor(Cursor::Pointer).press_on_return().child(inside)
}

/// A soft line where text would be too small to read.
fn blur_line(shape: Shape, [x, y]: [f32; 2], w: f32, thick: f32, color: Color) -> Shape {
    let r = thick / 2.0;
    shape.line([x + r, y + r], [x + w.max(thick) - r, y + r], thick, LineCap::Round, color)
}

/// What a card shows while at least its title can be read.
fn card_words(c: &Card, tag: usize, percent: &str, detail: Detail) -> [El; 4] {
    let bar = el().size(56.0, 6.0).radius(3.0).fill(line())
        .child(el().size(56.0 * c.progress, 6.0).radius(3.0).fill(tag_color(tag)));
    let foot = row().w_full().items_center().gap(8.0).child(chip(TAGS[tag], tag_color(tag)))
        .child(el().grow(1.0)).child(bar)
        .child(text(percent.to_string()).font(NUMBER).color(muted()));
    let body = if detail == Detail::Full {
        text(c.body).font(BODY).color(ink_2()).w_full().max_lines(2)
    } else {
        let w = CARD[0] - 28.0;
        let lines = blur_line(Shape::new(), [0.0, 4.0], w, 7.0, ink_2().alpha(0.28));
        canvas(blur_line(lines, [0.0, 20.0], w * 0.7, 7.0, ink_2().alpha(0.28))).size(w, 32.0)
    };
    [
        text(c.title.clone()).font(CARD_TITLE).color(ink()).truncate(),
        body,
        el().grow(1.0),
        foot,
    ]
}

/// The same card from far away: a line for its title and one for its tag.
fn card_shape(c: &Card, tag: usize) -> El {
    let [w, h] = [CARD[0] - 28.0, CARD[1] - 28.0];
    let title = (c.title.chars().count() as f32 * 9.0).min(w);
    let shape = blur_line(Shape::new(), [0.0, 0.0], title, 18.0, ink().alpha(0.55));
    canvas(blur_line(shape, [0.0, h - 22.0], 72.0, 22.0, tag_color(tag).alpha(0.8))).size(w, h)
}

fn card(s: &State, i: usize) -> El {
    let c = &s.cards[i];
    let (selected, current, detail) = (s.selected == Some(i), s.current == i, s.scene.detail);
    let version = (selected, current, detail as u8, c.at.map(f32::to_bits), s.cards.len());
    memo(card_name(i), version, || {
        let tag = c.tag % TAGS.len();
        let percent = format!("{:.0}%", c.progress * 100.0);
        let edge = if selected { green() } else { line() };
        let shell = col().key(card_name(i)).absolute(c.at[0], c.at[1]).size(CARD[0], CARD[1])
            .padding(14.0).gap(6.0).radius(RADIUS)
            .live_offset(&c.nudge)
            .cursor(Cursor::Pointer)
            .role("option").checked(selected).position_in_set(i + 1, s.cards.len())
            .label(format!("{}. {}, {percent} done", c.title, TAGS[tag]))
            .description(c.body)
            .focusable(true).tab_index(if current { 0 } else { -1 })
            .press_on_return().on_press(move |s: &mut State| select(s, i))
            .on_drag(move |s: &mut State, d, tx| drag_card(s, i, d, tx))
            .on_key(move |s: &mut State, e, tx| card_key(s, i, e, tx));
        match detail {
            Detail::Full | Detail::Titles => lift(shell).fill(if selected { raised() } else { panel() })
                .border(if selected { 2.0 } else { 1.0 }, edge)
                .hover_border(if selected { green() } else { line_2() })
                .children(card_words(c, tag, &percent, detail)),
            // Its tag's colour tints the whole block, so the board still reads from afar.
            Detail::Blocks => shell.fill(panel_2().mix(tag_color(tag), 0.07))
                .border(if selected { 10.0 } else { 0.0 }, edge)
                .child(card_shape(c, tag)),
        }
    })
}

/// A panel on the board: the note, the task list.
fn sheet(key: &'static str, name: &'static str, [x, y, w, h]: Rect) -> El {
    lift(col().key(key).absolute(x, y).size(w, h)).role("group").label(name).padding(16.0)
        .gap(12.0).radius(RADIUS).fill(panel_2()).border(1.0, line_2())
        .on_focus_within_change(move |s: &mut State, inside: bool, tx| {
            if inside {
                s.camera.reveal([x, y, w, h]);
            }
            moved(s, tx);
        })
}

fn note(s: &State) -> El {
    let words = s.note.text.split_whitespace().count();
    sheet("note", "Note", NOTE)
        .child(row().w_full().items_center()
            .child(text("Note").font(TITLE).color(ink()).role("heading").level(2).grow(1.0))
            .child(text(format!("{words} words")).key("words").font(NUMBER).color(muted())))
        .child(text_input(&s.note, FIELD).key("note-text").label("Note text")
            .placeholder("Write something", muted()).color(ink()).caret(green(), green().alpha(0.3))
            .w_full().grow(1.0).min_h(0.0).padding(12.0).radius(10.0).fill(bg())
            .border(1.0, line()).autocorrect(true).return_inserts_newline(true)
            .on_edit(|s: &mut State| &mut s.note))
}

fn task(t: &Task) -> El {
    let id = t.id;
    let tick = canvas(Shape::new().stroke_with_round(t.done))
        .size(22.0, 22.0);
    let words = text(t.text.clone()).font(FIELD).color(if t.done { muted() } else { ink() }).truncate();
    row().key(format!("task-{id}")).role("checkbox").label(t.text.clone()).checked(t.done)
        .focusable(true).w_full().h(44.0).px(8.0).gap(12.0).items_center().radius(10.0)
        .hover_fill(raised()).cursor(Cursor::Pointer).motion(SNAPPY)
        .press_on_return().on_press(move |s: &mut State| {
            if let Some(t) = s.tasks.iter_mut().find(|t| t.id == id) {
                t.done = !t.done;
            }
        })
        .child(el().size(22.0, 22.0).radius(7.0).fill(if t.done { green() } else { bg() })
            .border(1.5, if t.done { green() } else { muted() }).child(tick))
        .child(if t.done { words.strike(0, t.text.len(), Some(muted())) } else { words })
}

/// The tick inside a done task's box.
trait Tick {
    fn stroke_with_round(self, on: bool) -> Self;
}

impl Tick for Shape {
    fn stroke_with_round(self, on: bool) -> Shape {
        if !on {
            return self;
        }
        self.line([6.0, 11.5], [9.7, 15.0], 2.2, LineCap::Round, on_green())
            .line([9.7, 15.0], [16.2, 7.6], 2.2, LineCap::Round, on_green())
    }
}

fn tasks(s: &State) -> El {
    let done = s.tasks.iter().filter(|t| t.done).count();
    let list = col().key("tasks-list").role("group").label("Tasks to do").w_full().grow(1.0)
        .min_h(0.0).scroll(Default::default())
        .child(col().w_full().children(s.tasks.iter().map(task)));
    let add = row().w_full().gap(8.0)
        .child(text_input(&s.new_task, FIELD).key("new-task").label("New task")
            .placeholder("Add a task", muted()).color(ink()).caret(green(), green().alpha(0.3))
            .single_line().grow(1.0).h(44.0).padding(12.0).radius(10.0).fill(bg()).border(1.0, line())
            .on_edit(|s: &mut State| &mut s.new_task).on_submit(add_task))
        .child(button("add-task", "Add task", text("Add").font(CARD_TITLE).color(on_green()))
            .fill(green()).hover_fill(green_bright()).on_press(add_task));
    sheet("tasks", "Task list", TASKS)
        .child(row().w_full().items_center()
            .child(text("Tasks").font(TITLE).color(ink()).role("heading").level(2).grow(1.0))
            .child(text(format!("{done} of {} done", s.tasks.len())).key("tasks-count")
                .font(NUMBER).color(muted())))
        .child(list)
        .child(add)
}

/// One screenful of dots, wide enough for the largest gap between them.
fn draw_dots([w, h]: [f32; 2]) -> Shape {
    let gap = Camera::dot_gap();
    let (columns, rows) = ((w / gap) as usize + 3, (h / gap) as usize + 3);
    let mut shape = Shape::new();
    for i in 0..columns * rows {
        let (x, y) = ((i % columns) as f32 * gap, (i / columns) as f32 * gap);
        shape = shape.rect([x - 0.75, y - 0.75, 1.5, 1.5], dot());
    }
    shape
}

fn board(s: &State) -> El {
    let dots = canvas_live(&s.dots).key("dots").absolute(0.0, 0.0).size(4096.0, 4096.0)
        .origin(0.0, 0.0).live_scale(&s.camera.dots_zoom).live_offset(&s.camera.dots_pan)
        .a11y_hidden().inert();
    let cards = el().key("cards").role("listbox").label("Cards").absolute(0.0, 0.0).size(1.0, 1.0)
        .children((0..s.cards.len())
            .filter(|i| s.selected != Some(*i))
            .filter(|i| s.current == *i || s.scene.shows(s.cards[*i].rect()))
            .chain(s.selected)
            .map(|i| card(s, i)));
    let world = el().key("world").absolute(0.0, 0.0).size(1.0, 1.0).origin(0.0, 0.0)
        .live_scale(&s.camera.zoom).live_offset(&s.camera.pan)
        .child(note(s)).child(tasks(s)).child(cards);
    el().key("board").role("group").label("Board")
        .description("Arrow keys move the board. Plus and minus zoom. Zero shows everything.")
        .absolute(0.0, 0.0).w_full().h_full().clip_soft(0.0).focusable(true)
        .focus_ring(2.0, -3.0, green_bright()).cursor(Cursor::Grab)
        .on_layout_tx(|s: &mut State, [_, _, w, h], tx| {
            let first = s.camera.resize([w, h]);
            s.dots.set(draw_dots([w, h]));
            if first {
                show_start(s);
            }
            moved(s, tx);
        })
        .on_drag(drag_board).on_wheel(wheel).on_magnify(pinch).on_key(board_key)
        .child(dots).child(world)
}

fn toolbar(s: &State) -> El {
    let word = |t: &'static str| text(t).font(CARD_TITLE).color(ink());
    let percent = text("100%").key("percent").font(NUMBER).color(ink()).w(44.0)
        .align(rune::Align::Center).live_text(&s.camera.percent);
    lift(row().key("toolbar").role("toolbar").label("Board tools")).padding(6.0).gap(4.0)
        .items_center().radius(RADIUS + 2.0).fill(panel()).border(1.0, line_2())
        .child(button("zoom-out", "Zoom out", word("\u{2212}")).on_press(
            |s: &mut State, tx: &mut Tx| { s.camera.zoom_middle(0.8); moved(s, tx); }))
        .child(button("zoom-reset", "Back to the note", percent).px(2.0).on_press(
            |s: &mut State, tx: &mut Tx| { show_start(s); moved(s, tx); }))
        .child(button("zoom-in", "Zoom in", word("+")).on_press(
            |s: &mut State, tx: &mut Tx| { s.camera.zoom_middle(1.25); moved(s, tx); }))
        .child(button("show-all", "Show everything", word("All")).on_press(show_all))
        .child(button("add-card", "Add a card", text("Add card").font(CARD_TITLE).color(on_green()))
            .fill(green()).hover_fill(green_bright()).on_press(add_card))
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    cx.focus_ring(2.0, 2.0, green_bright());
    let [top, _, bottom, left] = cx.safe_area();
    let brand = row().key("brand").gap(8.0).items_center().px(12.0).h(36.0).radius(10.0)
        .fill(panel()).border(1.0, line())
        .child(text("Kracked Bengkel").font(BRAND).color(ink()).role("heading").level(1))
        .child(text("Rune test").font(SMALL).color(green()));
    let page = el().w_full().h_full().fill(bg())
        .child(board(s))
        .child(row().pin(Some(12.0 + left), Some(12.0 + top), None, None).child(brand))
        .child(row().pin(Some(0.0), None, Some(0.0), Some(16.0 + bottom)).justify_center()
            .child(toolbar(s)));
    #[cfg(feature = "kit")]
    let page = {
        let (k, mut layer) = (kit::kit(), Vec::new());
        let panel = kit::panel(s, &k, &mut layer);
        rune_kit::root(page.child(el().pin(None, Some(60.0 + top), Some(12.0), None).child(panel)), layer)
    };
    page
}

// ---- Starting it -----------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(inline_js = "
export function frameDrawn(ms) { window.__boardFrames?.push(ms); }
")]
extern "C" {
    /// Tells a measuring script, when one is listening, that a frame was drawn.
    #[wasm_bindgen(js_name = frameDrawn)]
    fn frame_drawn(ms: f64);
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen(start))]
pub fn start() {
    let app = App::new(AppSpec::new("Kracked Bengkel, Rune test", (1280.0, 800.0), State::default, view))
        .font_url("fonts/space-grotesk.woff2");
    #[cfg(target_arch = "wasm32")]
    let app = {
        let begun = rune::time::now();
        app.on_frame_drawn(move |_| frame_drawn(begun.elapsed().as_secs_f64() * 1000.0))
    };
    app.run();
}
