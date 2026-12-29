//! What the app knows, and what happens when someone does something.

use std::time::Duration;

use bengkel_model::{Board, Desk, Id, Ids, Item, Keeper, Opened, Task, Topic, Trouble, Unreadable, What};
use rune::{Drag, Key, KeyEvent, LiveRegion, Live, LiveShape, MagnifyEvent, Phase, Shape, TextEdit, Tx, WakeKey, WheelEvent};
use rune_kit::MenuState;

use crate::camera::{Camera, Glide, Place, Rect};
use crate::device::{self, Device};
use crate::scene::Scene;
use crate::starter::starter;

const SAVE: WakeKey = WakeKey::new(1);
const MOVE: WakeKey = WakeKey::new(2);
const TOLD: WakeKey = WakeKey::new(3);

/// How long a change waits to be saved, so that typing isn't slowed down by it.
const SAVE_AFTER: Duration = Duration::from_millis(400);
const TELL_FOR: f64 = 7.0;

/// Screens narrower than this have a phone's layout.
pub const NARROW: f32 = 560.0;

pub struct State {
    pub board: Board,
    pub keeper: Keeper<Device>,
    /// Why nothing is being saved.
    pub trouble: Option<Trouble>,
    /// When the last change is saved, in seconds since the start.
    save_at: Option<f64>,
    pub camera: Camera,
    pub scene: Scene,
    pub dots: LiveShape,
    glide: Option<Glide>,
    pub picked: Option<Id>,
    /// The thing Tab lands on; the arrow keys change it.
    pub current: Option<Id>,
    pub writing: Option<Writing>,
    pub dragged: Option<Id>,
    /// Where a drag in progress has taken it.
    pub nudge: Live<[f32; 2]>,
    held_size: [f32; 2],
    pub add_menu: MenuState,
    pub more_menu: MenuState,
    pub told: Option<Told>,
    /// For pages with a file still to be chosen: set once at the start.
    pub handle: Option<rune::AppHandle<State>>,
}

/// A word about what just happened, at the bottom of the screen for a while.
pub struct Told {
    pub words: String,
    pub can_undo: bool,
    until: f64,
}

/// The thing being written in, and its text fields.
pub struct Writing {
    pub id: Id,
    pub title: TextEdit,
    pub text: TextEdit,
    pub tasks: Vec<(Id, TextEdit)>,
    pub new_task: TextEdit,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Title,
    Text,
    Task(Id),
    NewTask,
}

impl Part {
    pub fn key(self) -> String {
        match self {
            Part::Title => "write-title".into(),
            Part::Text => "write-text".into(),
            Part::Task(id) => format!("write-task-{id}"),
            Part::NewTask => "write-new-task".into(),
        }
    }
}

pub fn item_key(id: Id) -> String {
    format!("item-{id}")
}

/// A field with its caret at the end.
fn field(words: &str) -> TextEdit {
    let mut edit = TextEdit::new("");
    edit.replace_text(words);
    edit
}

/// Shows what the board says now, leaving a field that already says it alone, caret and all.
fn refresh(edit: &mut TextEdit, words: &str) {
    if edit.text != words {
        edit.replace_text(words);
    }
}

impl Writing {
    fn new(item: &Item) -> Writing {
        Writing {
            id: item.id,
            title: field(item.title()),
            text: field(item.text().unwrap_or_default()),
            tasks: item.tasks().iter().map(|t| (t.id, field(&t.text))).collect(),
            new_task: TextEdit::new(""),
        }
    }

    fn follow(&mut self, item: &Item) {
        refresh(&mut self.title, item.title());
        refresh(&mut self.text, item.text().unwrap_or_default());
        let mut had = std::mem::take(&mut self.tasks);
        self.tasks = item.tasks().iter()
            .map(|t| match had.iter().position(|(id, _)| *id == t.id) {
                Some(i) => {
                    let (id, mut edit) = had.swap_remove(i);
                    refresh(&mut edit, &t.text);
                    (id, edit)
                }
                None => (t.id, field(&t.text)),
            })
            .collect();
    }

    pub fn part(&mut self, part: Part) -> Option<&mut TextEdit> {
        match part {
            Part::Title => Some(&mut self.title),
            Part::Text => Some(&mut self.text),
            Part::Task(id) => self.tasks.iter_mut().find(|(t, _)| *t == id).map(|(_, edit)| edit),
            Part::NewTask => Some(&mut self.new_task),
        }
    }
}

impl State {
    pub fn open() -> State {
        let first = starter();
        let (keeper, opened) = Keeper::open(Device, &first);
        let mut told = None;
        let mut trouble = None;
        let desk = match opened {
            Opened::Board(desk) => desk,
            Opened::New => first,
            Opened::Earlier(desk) => {
                told = Some("Your newest board couldn’t be read, so this is the one from last time. The other is kept: see More.");
                desk
            }
            Opened::Unreadable => {
                told = Some("Your board couldn’t be read. It’s kept: you can download it from More.");
                first
            }
            Opened::Trouble(t) => {
                trouble = Some(t);
                first
            }
        };
        State {
            current: desk.items.first().map(|i| i.id),
            board: Board::new(desk, Ids::new(device::seed())),
            keeper,
            trouble,
            save_at: None,
            camera: Camera::default(),
            scene: Scene::default(),
            dots: LiveShape::new(Shape::new()),
            glide: None,
            picked: None,
            writing: None,
            dragged: None,
            nudge: Live::new([0.0; 2]),
            held_size: [0.0; 2],
            add_menu: MenuState::default(),
            more_menu: MenuState::default(),
            // It has to be read at leisure: it stays until it is closed.
            told: told.map(|words| Told { words: words.into(), can_undo: false, until: f64::MAX }),
            handle: None,
        }
    }

    pub fn narrow(&self) -> bool {
        self.camera.view()[0] < NARROW
    }

    pub fn writes_in(&self, id: Id) -> bool {
        self.writing.as_ref().is_some_and(|w| w.id == id)
    }

    /// Where a thing is on the board: larger while it is being written in.
    pub fn rect_of(&self, item: &Item) -> Rect {
        let [x, y, w, h] = item.rect();
        if !self.writes_in(item.id) {
            return [x, y, w, h];
        }
        let widest = (self.camera.view()[0] - 24.0).max(260.0);
        let least = match &item.what {
            What::Card { .. } => 348.0,
            What::Note { .. } => 376.0,
            What::List { tasks, .. } => (192.0 + 52.0 * tasks.len() as f32).min(520.0),
        };
        [x, y, w.max(360.0).min(widest), h.max(least)]
    }

    // ---- Moving around -----------------------------------------------------------------------

    /// After moving or zooming the board: draws the next frame from the live values alone,
    /// unless other things have to be laid out first.
    pub fn moved(&mut self, tx: &mut Tx) {
        if self.scene.follow(&self.camera) {
            tx.instant();
        } else {
            tx.live_only();
        }
    }

    fn stop(&mut self) {
        self.glide = None;
    }

    pub fn go(&mut self, to: Place, tx: &mut Tx) {
        if to == self.camera.place() {
            return;
        }
        if device::calm() {
            self.camera.set(to.zoom, to.pan);
            self.scene.follow(&self.camera);
            return;
        }
        self.glide = Some(Glide::new(&self.camera, to, tx.clock()));
        tx.wake_after_key(MOVE, Duration::ZERO);
    }

    /// The first two things side by side where they fit, else only the first.
    pub fn start_place(&self) -> Place {
        let items = &self.board.desk().items;
        let Some(first) = items.first().map(|i| i.rect()) else {
            return Place { zoom: 1.0, pan: [0.0; 2] };
        };
        let all = self.board.desk().bounds().unwrap_or(first);
        let whole = self.camera.fitted(all, 24.0, 1.0);
        if whole.zoom >= 0.7 { whole } else { self.camera.fitted(first, 12.0, 1.0) }
    }

    pub fn show_all(&mut self, tx: &mut Tx) {
        if let Some(all) = self.board.desk().bounds() {
            self.go(self.camera.fitted(all, 24.0, 1.0), tx);
        }
    }

    pub fn zoom_by(&mut self, factor: f32, tx: &mut Tx) {
        self.go(self.camera.zoomed_middle(factor), tx);
    }

    pub fn full_size(&mut self, tx: &mut Tx) {
        self.zoom_by(1.0 / self.camera.zoom.get(), tx);
    }

    fn reveal(&mut self, id: Id, tx: &mut Tx) {
        let Some(item) = self.board.get(id) else { return };
        let rect = self.rect_of(item);
        let zoom = self.camera.zoom.get();
        self.go(self.camera.revealed(rect, zoom, 0.0), tx);
    }

    fn pan(&mut self, d: &mut Drag, tx: &mut Tx) {
        match d.phase {
            Phase::Down => {
                self.stop();
                self.camera.hold();
            }
            Phase::Move => self.camera.follow(d.dx, d.dy),
            Phase::Up => {}
        }
        self.moved(tx);
    }

    pub fn drag_board(&mut self, d: &mut Drag, tx: &mut Tx) {
        let tapped = d.phase == Phase::Up && !d.cancelled() && d.dx.hypot(d.dy) < 6.0;
        if tapped && (self.picked.is_some() || self.writing.is_some()) {
            self.put_down(tx);
        } else {
            self.pan(d, tx);
        }
    }

    pub fn wheel(&mut self, e: WheelEvent, tx: &mut Tx) -> bool {
        self.stop();
        let (dx, dy) = if e.mods.shift && e.dx == 0.0 { (e.dy, 0.0) } else { (e.dx, e.dy) };
        self.camera.pan_by(dx, dy);
        self.moved(tx);
        true
    }

    pub fn pinch(&mut self, e: MagnifyEvent, tx: &mut Tx) -> bool {
        self.stop();
        let factor = match e.ticks {
            Some(ticks) => 1.2f32.powf(ticks),
            None => (1.0 + e.delta).max(0.01),
        };
        self.camera.zoom_at(factor, [e.x, e.y]);
        self.moved(tx);
        true
    }

    // ---- Saving ------------------------------------------------------------------------------

    /// After every change to the board.
    fn changed(&mut self, tx: &mut Tx) {
        if self.picked.is_some_and(|id| self.board.get(id).is_none()) {
            self.picked = None;
        }
        if self.current.is_none_or(|id| self.board.get(id).is_none()) {
            self.current = self.board.desk().items.first().map(|i| i.id);
        }
        if let Some(w) = &mut self.writing {
            match self.board.get(w.id) {
                Some(item) => w.follow(item),
                None => self.writing = None,
            }
        }
        if self.save_at.is_none() && !self.keeper.is_saved(self.board.desk()) {
            self.save_at = Some(tx.clock() + SAVE_AFTER.as_secs_f64());
            tx.wake_after_key(SAVE, SAVE_AFTER);
        }
    }

    pub fn save(&mut self, tx: &mut Tx) {
        self.save_at = None;
        if self.keeper.is_saved(self.board.desk()) {
            return;
        }
        let desk = self.board.desk().clone();
        match self.keeper.save(&desk, &mut self.board.ids) {
            Ok(merged) => {
                self.trouble = None;
                self.take(merged, tx);
            }
            Err(trouble) => self.trouble = Some(trouble),
        }
        tx.set_confirm_leave(self.trouble.is_some());
    }

    /// Another window saved.
    #[cfg_attr(not(any(test, target_arch = "wasm32")), expect(dead_code))]
    pub fn heard(&mut self, tx: &mut Tx) {
        let desk = self.board.desk().clone();
        match self.keeper.catch_up(&desk, &mut self.board.ids) {
            Ok(merged) => self.take(merged, tx),
            Err(trouble) => self.trouble = Some(trouble),
        }
    }

    fn take(&mut self, merged: Option<Desk>, tx: &mut Tx) {
        if let Some(desk) = merged {
            self.board.take(desk);
        }
        self.changed(tx);
    }

    /// Timers. True when something on screen changed.
    pub fn poll(&mut self, now: f64, tx: &mut Tx) -> bool {
        let mut redraw = false;
        if self.save_at.is_some_and(|at| now >= at) {
            self.save(tx);
            redraw = true;
        }
        if let Some(glide) = self.glide {
            if glide.step(&self.camera, now) {
                tx.wake_after_key(MOVE, Duration::ZERO);
            } else {
                self.glide = None;
            }
            if self.scene.follow(&self.camera) {
                tx.instant();
                redraw = true;
            }
        }
        if self.told.as_ref().is_some_and(|t| now >= t.until) {
            self.told = None;
            redraw = true;
        }
        redraw
    }

    pub fn download(&mut self) {
        device::download("kracked-bengkel", &bengkel_model::write(self.board.desk()));
    }

    pub fn download_unreadable(&mut self) {
        if let Some(text) = self.keeper.unreadable().last() {
            device::download("kracked-bengkel-unreadable", text);
        }
    }

    pub fn choose_file(&mut self) {
        let Some(handle) = self.handle.clone() else { return };
        device::pick(move |text| {
            handle.update(move |s: &mut State, tx: &mut Tx| s.open_file(&text, tx));
        });
    }

    /// Shows the board in a file instead of this one. Undo brings this one back.
    pub fn open_file(&mut self, text: &str, tx: &mut Tx) {
        let words = match bengkel_model::read(text) {
            Ok(desk) => {
                let n = desk.items.len();
                self.finish(tx);
                self.board.change(None, |now, _| *now = desk);
                self.changed(tx);
                self.show_all(tx);
                self.tell(format!("Opened a board with {n} thing{}", if n == 1 { "" } else { "s" }), true, tx);
                return;
            }
            Err(Unreadable::Newer) => "That file is from a newer Kracked Bengkel. Reload the page, then open it again.",
            Err(Unreadable::Damaged) => "That file is damaged, so it can’t be opened. Your board is as it was.",
            Err(Unreadable::NotABoard) if text.contains("\"bengkel.") => {
                "That’s a backup from the older Bengkel. This one can’t open those yet."
            }
            Err(Unreadable::NotABoard) => "That file isn’t a Kracked Bengkel board.",
        };
        self.tell(words, false, tx);
    }

    pub fn tell(&mut self, words: impl Into<String>, can_undo: bool, tx: &mut Tx) {
        let words = words.into();
        tx.announce(words.clone(), LiveRegion::Polite);
        self.told = Some(Told { words, can_undo, until: tx.clock() + TELL_FOR });
        tx.wake_after_key(TOLD, Duration::from_secs_f64(TELL_FOR));
    }

    // ---- Picking up, writing, putting down ----------------------------------------------------

    pub fn pick(&mut self, id: Id) {
        self.current = Some(id);
        self.picked = Some(id);
    }

    /// Pressed once it is picked up; pressed again it can be written in.
    pub fn press(&mut self, id: Id, tx: &mut Tx) {
        if self.writes_in(id) {
            return;
        }
        if self.picked == Some(id) {
            self.write(id, None, tx);
        } else {
            self.finish(tx);
            self.pick(id);
        }
    }

    /// Opens a thing for writing, in `part` or else where writing most likely goes on.
    pub fn write(&mut self, id: Id, part: Option<Part>, tx: &mut Tx) {
        self.finish(tx);
        let Some(item) = self.board.get(id).cloned() else { return };
        let part = part.unwrap_or(match &item.what {
            What::Card { title, .. } if title.is_empty() => Part::Title,
            What::List { title, tasks } if title.is_empty() && tasks.is_empty() => Part::Title,
            What::List { .. } => Part::NewTask,
            _ => Part::Text,
        });
        self.pick(id);
        self.writing = Some(Writing::new(&item));
        // Close enough to read, with the lower part of a phone left to its keyboard.
        let zoom = if self.narrow() { 1.0 } else { self.camera.zoom.get().max(1.0) };
        let below = if self.narrow() { self.camera.view()[1] * 0.38 } else { 0.0 };
        let to = self.camera.revealed(self.rect_of(&item), zoom, below);
        self.go(to, tx);
        tx.focus_when_shown(part.key(), false);
    }

    /// Done writing. What was left empty goes; a task still being typed stays.
    pub fn finish(&mut self, tx: &mut Tx) {
        let Some(mut w) = self.writing.take() else { return };
        self.add_task_to(&mut w);
        self.board.settle();
        if let Some(item) = self.board.get(w.id) {
            if item.is_empty() {
                self.board.remove(w.id);
            } else if item.tasks().iter().any(|t| t.text.trim().is_empty()) {
                self.board.update(w.id, None, |i| {
                    i.tasks_mut().into_iter().for_each(|t| t.retain(|t| !t.text.trim().is_empty()));
                });
            }
        }
        self.changed(tx);
    }

    /// Escape, or a press beside everything: first out of writing, then nothing is picked up.
    pub fn put_down(&mut self, tx: &mut Tx) -> bool {
        if let Some(id) = self.writing.as_ref().map(|w| w.id) {
            self.finish(tx);
            if self.board.get(id).is_some() {
                tx.focus(item_key(id), false);
            } else {
                tx.focus("board", false);
            }
            true
        } else {
            self.picked.take().is_some()
        }
    }

    /// After every letter.
    pub fn wrote(&mut self, part: Part, tx: &mut Tx) {
        let Some(w) = &mut self.writing else { return };
        let id = w.id;
        let Some(words) = w.part(part).map(|edit| edit.text.clone()) else { return };
        match part {
            Part::Title => self.board.update(id, Some(Topic::Title(id)), |i| i.set_title(&words)),
            Part::Text => self.board.update(id, Some(Topic::Text(id)), |i| i.set_text(&words)),
            Part::Task(task) => self.board.update(id, Some(Topic::Task(task)), |i| {
                if let Some(t) = i.tasks_mut().and_then(|all| all.iter_mut().find(|t| t.id == task)) {
                    t.text = words;
                }
            }),
            Part::NewTask => return,
        };
        self.changed(tx);
    }

    // ---- Changing things ---------------------------------------------------------------------

    pub fn add(&mut self, make: fn(Id, [f32; 2]) -> Item, tx: &mut Tx) {
        self.finish(tx);
        let (middle, desk) = (self.camera.middle(), self.board.desk().clone());
        let id = self.board.add(|id| {
            let mut item = make(id, middle);
            item.at = desk.free_place(item.size, middle);
            item
        });
        self.changed(tx);
        self.write(id, Some(Part::Title), tx);
    }

    pub fn copy(&mut self, id: Id, tx: &mut Tx) {
        self.finish(tx);
        if let Some(copy) = self.board.copy(id) {
            self.pick(copy);
            self.changed(tx);
            self.reveal(copy, tx);
            tx.focus_when_shown(item_key(copy), false);
            tx.announce("Copied", LiveRegion::Polite);
        }
    }

    pub fn remove(&mut self, id: Id, tx: &mut Tx) {
        let Some(item) = self.board.get(id).cloned() else { return };
        // The keyboard goes on from the nearest thing left.
        let next = [Towards::Right, Towards::Left, Towards::Down, Towards::Up].into_iter()
            .find_map(|way| nearest(self.board.desk(), id, way));
        self.writing = None;
        self.picked = None;
        self.board.remove(id);
        self.current = next;
        self.changed(tx);
        tx.focus(self.current.map_or("board".into(), item_key), false);
        self.tell(format!("{} removed", kind_of(&item)), true, tx);
    }

    pub fn clear(&mut self, tx: &mut Tx) {
        self.writing = None;
        if self.board.change(None, |desk, _| desk.items.clear()) {
            self.changed(tx);
            self.tell("The board is empty", true, tx);
        }
    }

    pub fn undo(&mut self, tx: &mut Tx) {
        self.step(Board::undo, "Undone", tx);
    }

    pub fn redo(&mut self, tx: &mut Tx) {
        self.step(Board::redo, "Done again", tx);
    }

    fn step(&mut self, f: fn(&mut Board) -> bool, words: &str, tx: &mut Tx) {
        if f(&mut self.board) {
            self.told = None;
            self.changed(tx);
            tx.announce(words, LiveRegion::Polite);
        }
    }

    pub fn set_label(&mut self, id: Id, to: &str, tx: &mut Tx) {
        self.board.update(id, None, |i| {
            if let What::Card { label, .. } = &mut i.what {
                *label = to.into();
            }
        });
        self.changed(tx);
    }

    pub fn tick(&mut self, id: Id, task: Id, tx: &mut Tx) {
        self.board.update(id, None, |i| {
            if let Some(t) = i.tasks_mut().and_then(|all| all.iter_mut().find(|t| t.id == task)) {
                t.done = !t.done;
            }
        });
        self.changed(tx);
    }

    fn add_task_to(&mut self, w: &mut Writing) -> Option<Id> {
        let words = w.new_task.text.trim().to_string();
        if words.is_empty() {
            return None;
        }
        w.new_task.clear();
        let task = self.board.ids.next();
        self.board.update(w.id, None, |i| {
            i.tasks_mut().into_iter().for_each(|all| {
                all.push(Task { id: task, text: words.clone(), done: false });
            });
        });
        Some(task)
    }

    pub fn add_task(&mut self, tx: &mut Tx) {
        let Some(mut w) = self.writing.take() else { return };
        let added = self.add_task_to(&mut w);
        self.writing = Some(w);
        if added.is_some() {
            self.changed(tx);
            tx.scroll_to_bottom("write-tasks");
            tx.announce("Task added", LiveRegion::Polite);
        }
        tx.focus(Part::NewTask.key(), false);
    }

    pub fn remove_task(&mut self, id: Id, task: Id, tx: &mut Tx) {
        self.board.update(id, None, |i| {
            i.tasks_mut().into_iter().for_each(|all| all.retain(|t| t.id != task));
        });
        self.changed(tx);
        tx.focus(Part::NewTask.key(), false);
        self.tell("Task removed", true, tx);
    }

    /// A mouse drags anything. A finger first picks a thing up and then drags it, so that swiping
    /// across a full board moves the board.
    pub fn drag_item(&mut self, id: Id, d: &mut Drag, tx: &mut Tx) {
        if d.touch && self.picked != Some(id) {
            return self.pan(d, tx);
        }
        let zoom = self.camera.zoom.get();
        match d.phase {
            Phase::Down => {
                self.stop();
                tx.live_only();
            }
            Phase::Move => {
                self.nudge.set([d.dx / zoom, d.dy / zoom]);
                // The first move picks it up, which draws it above the others.
                if self.dragged == Some(id) {
                    tx.live_only();
                } else {
                    if !self.writes_in(id) {
                        self.finish(tx);
                    }
                    self.dragged = Some(id);
                    self.pick(id);
                    tx.instant();
                }
            }
            Phase::Up => {
                let [dx, dy] = self.nudge.get();
                self.nudge.snap([0.0; 2]);
                if self.dragged.take().is_none() {
                    return tx.live_only();
                }
                if !d.cancelled() && let Some([x, y]) = self.board.get(id).map(|i| i.at) {
                    self.board.place(id, [x + dx, y + dy], None);
                    self.changed(tx);
                }
                tx.instant();
            }
        }
    }

    pub fn resize_item(&mut self, id: Id, d: &mut Drag, tx: &mut Tx) {
        let zoom = self.camera.zoom.get();
        match d.phase {
            Phase::Down => {
                self.stop();
                self.held_size = self.board.get(id).map_or([0.0; 2], |i| i.size);
                tx.live_only();
            }
            Phase::Move => {
                let [w, h] = self.held_size;
                let size = [w + d.dx / zoom, h + d.dy / zoom];
                self.board.update(id, Some(Topic::Size(id)), |i| i.size = size);
                self.changed(tx);
                tx.instant();
            }
            Phase::Up => {
                self.board.settle();
                tx.instant();
            }
        }
    }

    // ---- Keys --------------------------------------------------------------------------------

    /// Keys no text field took, anywhere in the app.
    pub fn any_key(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        if e.is_command('y') || e.is_command('z') && e.mods.shift {
            self.redo(tx);
            return true;
        }
        if e.is_command('z') {
            self.undo(tx);
            return true;
        }
        if e.key == Key::Escape {
            return self.put_down(tx);
        }
        if self.writing.is_some() || e.mods.ctrl || e.mods.alt {
            return false;
        }
        let Key::Text(t) = &e.key else { return false };
        match t.as_str() {
            "+" | "=" => self.zoom_by(1.25, tx),
            "-" | "_" => self.zoom_by(0.8, tx),
            "0" => self.show_all(tx),
            "1" => self.full_size(tx),
            "c" | "C" => self.add(Item::card, tx),
            "n" | "N" => self.add(Item::note, tx),
            "t" | "T" => self.add(Item::list, tx),
            _ => return false,
        }
        true
    }

    pub fn board_key(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        let Some(way) = Towards::of(&e.key).filter(|_| self.writing.is_none()) else { return false };
        self.stop();
        let [dx, dy] = way.step(80.0);
        self.camera.pan_by(-dx, -dy);
        self.moved(tx);
        true
    }

    pub fn item_key(&mut self, id: Id, e: &KeyEvent, tx: &mut Tx) -> bool {
        if self.writing.is_some() {
            return false;
        }
        let Some([x, y]) = self.board.get(id).map(|i| i.at) else { return false };
        if let Some(way) = Towards::of(&e.key) {
            if e.mods.alt {
                let [dw, dh] = way.step(20.0);
                self.board.update(id, Some(Topic::Size(id)), |i| i.size = [i.size[0] + dw, i.size[1] + dh]);
                self.changed(tx);
            } else if e.mods.shift {
                let [dx, dy] = way.step(20.0);
                self.board.place(id, [x + dx, y + dy], Some(Topic::Place(id)));
                self.changed(tx);
                self.reveal(id, tx);
            } else if let Some(next) = nearest(self.board.desk(), id, way) {
                self.focus_on(next, tx);
            }
            return true;
        }
        match e.key {
            Key::Delete | Key::Backspace => self.remove(id, tx),
            Key::PageDown => self.focus_on(in_turn(self.board.desk(), id, 1), tx),
            Key::PageUp => self.focus_on(in_turn(self.board.desk(), id, -1), tx),
            _ if e.is_command('d') => self.copy(id, tx),
            _ => return false,
        }
        true
    }

    fn focus_on(&mut self, id: Id, tx: &mut Tx) {
        self.current = Some(id);
        if self.picked.is_some() {
            self.picked = Some(id);
        }
        self.reveal(id, tx);
        tx.focus_when_shown(item_key(id), true);
    }
}

pub fn kind_of(item: &Item) -> &'static str {
    match item.what {
        What::Card { .. } => "Card",
        What::Note { .. } => "Note",
        What::List { .. } => "Task list",
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Towards {
    Left,
    Right,
    Up,
    Down,
}

impl Towards {
    pub fn of(key: &Key) -> Option<Towards> {
        Some(match key {
            Key::Left => Towards::Left,
            Key::Right => Towards::Right,
            Key::Up => Towards::Up,
            Key::Down => Towards::Down,
            _ => return None,
        })
    }

    fn step(self, by: f32) -> [f32; 2] {
        match self {
            Towards::Left => [-by, 0.0],
            Towards::Right => [by, 0.0],
            Towards::Up => [0.0, -by],
            Towards::Down => [0.0, by],
        }
    }
}

/// The nearest thing in one direction, for the arrow keys.
pub fn nearest(desk: &Desk, from: Id, towards: Towards) -> Option<Id> {
    let middle = |i: &Item| [i.at[0] + i.size[0] / 2.0, i.at[1] + i.size[1] / 2.0];
    let [x, y] = middle(desk.get(from)?);
    let cost = |i: &Item| {
        let [ix, iy] = middle(i);
        let (dx, dy) = (ix - x, iy - y);
        let (ahead, aside) = match towards {
            Towards::Left => (-dx, dy),
            Towards::Right => (dx, dy),
            Towards::Up => (-dy, dx),
            Towards::Down => (dy, dx),
        };
        (ahead > 1.0).then(|| ahead + 2.0 * aside.abs())
    };
    desk.items.iter()
        .filter(|i| i.id != from)
        .filter_map(|i| cost(i).map(|cost| (i.id, cost)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

/// The next or the previous thing in reading order, so that every one can be reached.
pub fn in_turn(desk: &Desk, from: Id, by: isize) -> Id {
    let mut all: Vec<_> = desk.items.iter().map(|i| ((i.at[1] / 80.0).floor(), i.at[0], i.id)).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
    let now = all.iter().position(|(_, _, id)| *id == from).unwrap_or(0) as isize;
    all.get((now + by).rem_euclid(all.len().max(1) as isize) as usize).map_or(from, |(_, _, id)| *id)
}
