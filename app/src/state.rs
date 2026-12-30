//! What the app knows, and what happens when someone does something.

use std::cell::Cell;
use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use bengkel_model::{
    Amount, Board, Clash, Day, Desk, Id, Ids, Item, Keeper, LONGEST as LONGEST_TIMER, Opened, Topic, Trouble, Unreadable, What, is_own, merge,
};
use rune::{Drag, Key, KeyEvent, LiveRegion, Live, MagnifyEvent, Phase, PointerButton, LiveShape, TextEdit, Tx, WakeKey, WheelEvent};
use rune_kit::{DateFieldState, MenuState, SelectState};

use crate::camera::{Camera, Place, Rect};
use crate::device::{self, Device};
use crate::draw::{Doing, Draw, Tool};
use crate::hands;
use crate::menus::Clicked;
use crate::pictures::Files;
use crate::places::{At, Here, Look, Side};
use crate::present::Show;
use crate::scene::Scene;
use crate::settings::{LOWER, WIDE};
use crate::starter::starter;
use crate::tables::{Line, Slot};
use crate::widgets::Clock;

const SAVE: WakeKey = WakeKey::new(1);
pub const MOVE: WakeKey = WakeKey::new(2);
const TOLD: WakeKey = WakeKey::new(3);

/// How long a change waits to be saved, so that typing isn't slowed down by it.
const SAVE_AFTER: Duration = Duration::from_millis(400);
const TELL_FOR: f64 = 7.0;

/// Screens narrower than this have a phone's layout.
pub const NARROW: f32 = 560.0;
/// A window lower than this has no room for the bars and an open thing together: a phone with its
/// keyboard up, or on its side.
pub const LOW: f32 = 540.0;
/// What the bars take above and below the board.
const BARS: [f32; 2] = [76.0, 84.0];
/// What the bar for the thing in hand takes above the one below: as tall as that, and the gap.
const IN_HAND: f32 = 64.0;
/// What the drawing tools take at the left.
const TOOLS: f32 = 68.0;
/// Left free around an open thing that fills the rest of the window.
const AROUND: f32 = 12.0;
/// An open card lower than this has no room for its labels.
pub const LABELS_FIT: f32 = 282.0;

pub struct State {
    pub board: Board,
    pub keeper: Keeper<Device>,
    pub here: Here,
    /// Where someone was before the last step in the browser's history.
    pub before: Option<Here>,
    /// Where the address leads, while that isn't here yet: it may still come.
    pub wanted: Option<Here>,
    pub look: Look,
    /// The list stays open beside everything.
    pub list_open: bool,
    /// Why nothing is being saved.
    pub trouble: Option<Trouble>,
    /// When the last change is saved, in seconds since the start.
    save_at: Option<f64>,
    pub camera: Camera,
    /// What covers the board besides its bars, such as a phone's own edges or the list beside it:
    /// top, right, bottom, left.
    pub safe: Cell<[f32; 4]>,
    /// The window's size when nobody was writing last: what there is again once a phone's keyboard has gone.
    at_rest: [f32; 2],
    pub scene: Scene,
    /// Space is held down, and a hand moves the board: whether it did so since.
    pub space: Option<bool>,
    /// What was pressed with the right button, or held with a finger, and where: its menu is there.
    pub clicked: Option<Clicked>,
    pub click_menu: MenuState,
    /// The panel with the looks and the controls is open.
    pub settings: bool,
    pub picked: Option<Id>,
    /// Two or more things picked up together. `picked` is nothing then.
    pub many: Vec<Id>,
    /// Every press adds a thing to them: fingers have no Shift key.
    pub adding: bool,
    pub draw: Draw,
    pub files: Files,
    /// How tall words are with the letters of this device.
    pub tall: HashMap<Id, f32>,
    /// What is on screen, on the small map.
    pub map: LiveShape,
    pub show: Option<Show>,
    /// The browser gives the app the whole screen.
    pub full: Cell<bool>,
    pub menus: HashMap<&'static str, MenuState>,
    /// The thing Tab lands on; the arrow keys change it.
    pub current: Option<Id>,
    pub writing: Option<Writing>,
    /// The day of the countdown being written in.
    pub when: DateFieldState,
    /// What moves in each focus timer.
    pub clocks: HashMap<Id, Clock>,
    /// When a second is over next, while a timer runs.
    pub tick_at: Option<f64>,
    pub today: Day,
    /// When to ask next whether it is tomorrow.
    pub day_at: Option<f64>,
    /// The part of the board to show once there is a board on screen: a pack that was just added.
    pub show_next: Option<Rect>,
    pub dragged: Option<Id>,
    /// Where a drag in progress has taken it.
    pub nudge: Live<[f32; 2]>,
    held_size: [f32; 2],
    pub add_menu: MenuState,
    pub more_menu: MenuState,
    /// What can be done with the page or the database being shown.
    pub place_menu: MenuState,
    pub view_menu: MenuState,
    pub table_menu: MenuState,
    pub picks: HashMap<String, SelectState>,
    /// The fields of a database, and what they belong to.
    pub lines: HashMap<Slot, Line>,
    pub dates: HashMap<Slot, DateFieldState>,
    pub lines_of: Option<Side>,
    /// The view each database was last seen in.
    pub views: HashMap<Id, Id>,
    /// The month and the day someone chose in a calendar.
    pub month: Option<(i32, u32)>,
    pub day: Option<Day>,
    /// The column a record is held above.
    pub over: Option<usize>,
    /// A record just added, and what it held then.
    pub fresh: Option<(Id, BTreeMap<Id, String>)>,
    pub told: Option<Told>,
    /// For pages with a file still to be chosen: set once at the start.
    pub handle: Option<rune::AppHandle<State>>,
}

/// Where the board is safe.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kept {
    Nowhere,
    /// In this browser.
    Device,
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
    parts: Vec<(Part, Line)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Title,
    Text,
    /// One of what is listed: a task, a habit, or the name of a link.
    Line(Id),
    /// Where a link leads.
    Address(Id),
    Minutes,
    Now,
    Target,
    Step,
    Unit,
    /// What is being added to a list.
    NewLine,
}

impl Part {
    pub fn key(self) -> String {
        match self {
            Part::Title => "write-title".into(),
            Part::Text => "write-text".into(),
            Part::Line(id) => format!("write-task-{id}"),
            Part::Address(id) => format!("write-address-{id}"),
            Part::Minutes => "write-minutes".into(),
            Part::Now => "write-now".into(),
            Part::Target => "write-target".into(),
            Part::Step => "write-step".into(),
            Part::Unit => "write-unit".into(),
            Part::NewLine => "write-new-task".into(),
        }
    }

    /// Whether these words can be kept there. Half a number stays in its field until it is whole.
    pub fn takes(self, words: &str) -> bool {
        match self {
            Part::Minutes => words.trim().parse().is_ok_and(|m: u32| (1..=LONGEST_TIMER).contains(&m)),
            Part::Now => Amount::read(words).is_some(),
            Part::Target | Part::Step => Amount::read(words).is_some_and(|n| n > Amount::ZERO),
            _ => true,
        }
    }

    /// Every field a thing has, and what it says.
    fn all(item: &Item) -> Vec<(Part, String)> {
        let mut all = vec![(Part::Title, item.title().to_string())];
        all.extend(item.text().map(|words| (Part::Text, words.to_string())));
        all.extend(item.lines().into_iter().map(|(id, words)| (Part::Line(id), words.to_string())));
        match &item.what {
            What::Links { links, .. } => {
                all.extend(links.iter().filter(|l| !is_own(&l.address)).map(|l| (Part::Address(l.id), l.address.clone())));
            }
            What::Timer { minutes, .. } => all.push((Part::Minutes, minutes.to_string())),
            What::Goal { now, target, step, unit, .. } => all.extend([
                (Part::Now, now.to_string()), (Part::Target, target.to_string()), (Part::Step, step.to_string()),
                (Part::Unit, unit.clone()),
            ]),
            _ => {}
        }
        all.push((Part::NewLine, String::new()));
        all
    }
}

pub fn item_key(id: Id) -> String {
    format!("item-{id}")
}

/// A field with its caret at the end.
pub fn field(words: &str) -> TextEdit {
    let mut edit = TextEdit::new("");
    edit.replace_text(words);
    edit
}

/// Shows what the board says now, leaving a field that already says it alone. The caret stays at the
/// words it was at, wherever something was written before or after them.
pub fn refresh(edit: &mut TextEdit, words: &str) {
    if edit.text == words {
        return;
    }
    let same = |a: char, b: char| (a == b).then_some(a.len_utf8());
    let start: usize = edit.text.chars().zip(words.chars()).map_while(|(a, b)| same(a, b)).sum();
    let end: usize = edit.text[start..].chars().rev().zip(words[start..].chars().rev()).map_while(|(a, b)| same(a, b)).sum();
    let (old, new) = (edit.text.len(), words.len());
    let moved = |at: usize| if at <= start { at } else if at >= old - end { at + new - old } else { new - end };
    let (anchor, focus) = (moved(edit.anchor), moved(edit.focus));
    edit.replace_text(words);
    edit.set_selection(anchor, focus);
}

impl Writing {
    fn new(item: &Item) -> Writing {
        Writing { id: item.id, parts: Part::all(item).into_iter().map(|(part, words)| (part, Line::new(&words))).collect() }
    }

    fn follow(&mut self, item: &Item) {
        let mut had = std::mem::take(&mut self.parts);
        self.parts = Part::all(item).into_iter()
            .map(|(part, words)| match had.iter().position(|(p, _)| *p == part) {
                Some(i) => {
                    let (part, mut line) = had.swap_remove(i);
                    // What is still to be added is on no board.
                    if part != Part::NewLine {
                        line.follow(&words);
                    }
                    (part, line)
                }
                None => (part, Line::new(&words)),
            })
            .collect();
    }

    pub fn part(&mut self, part: Part) -> Option<&mut TextEdit> {
        self.parts.iter_mut().find(|(p, _)| *p == part).map(|(_, line)| &mut line.edit)
    }

    pub fn edit(&self, part: Part) -> Option<&TextEdit> {
        self.parts.iter().find(|(p, _)| *p == part).map(|(_, line)| &line.edit)
    }

    pub fn is_wrong(&self, part: Part) -> bool {
        self.edit(part).is_some_and(|edit| !part.takes(&edit.text))
    }

    /// The first field that holds what can't be kept, and what that is.
    pub fn wrong(&self) -> Option<&str> {
        self.parts.iter().find(|(part, line)| !part.takes(&line.edit.text)).map(|(_, line)| line.edit.text.trim())
    }
}

impl State {
    pub fn open() -> State {
        let first = starter();
        let (keeper, opened) = Keeper::open(Device::of(""), &first);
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
        let mut state = State {
            current: desk.items.first().map(|i| i.id),
            board: Board::new(desk, Ids::new(device::seed())),
            keeper,
            here: Here::default(),
            before: None,
            wanted: None,
            look: Look::default(),
            list_open: false,
            trouble,
            save_at: None,
            camera: Camera::default(),
            safe: Cell::default(),
            at_rest: [0.0; 2],
            scene: Scene::default(),
            space: None,
            clicked: None,
            click_menu: MenuState::default(),
            settings: false,
            picked: None,
            many: Vec::new(),
            adding: false,
            draw: Draw::default(),
            files: Files::default(),
            tall: HashMap::new(),
            map: crate::map::live(),
            show: None,
            full: Cell::new(false),
            menus: HashMap::new(),
            writing: None,
            when: DateFieldState::default(),
            clocks: HashMap::new(),
            tick_at: None,
            today: device::today(),
            day_at: None,
            show_next: None,
            dragged: None,
            nudge: Live::new([0.0; 2]),
            held_size: [0.0; 2],
            add_menu: MenuState::default(),
            more_menu: MenuState::default(),
            place_menu: MenuState::default(),
            view_menu: MenuState::default(),
            table_menu: MenuState::default(),
            picks: HashMap::new(),
            lines: HashMap::new(),
            dates: HashMap::new(),
            lines_of: None,
            views: HashMap::new(),
            month: None,
            day: None,
            over: None,
            fresh: None,
            // It has to be read at leisure: it stays until it is closed.
            told: told.map(|words| Told { words: words.into(), can_undo: false, until: f64::MAX }),
            handle: None,
        };
        state.list_open = state.list_was_open();
        state.begin(&device::address());
        state
    }

    pub fn narrow(&self) -> bool {
        self.camera.view()[0] < NARROW
    }

    /// Someone writes where the bars don't fit as well: these step aside until the writing is done.
    pub fn tight(&self) -> bool {
        self.writing.is_some() && self.camera.view()[1] < LOW
    }

    /// Tells the camera what is covered right now.
    pub fn cover(&self) {
        self.cover_with(0.0);
    }

    /// The same for a window that is `taller` than now.
    fn cover_with(&self, taller: f32) {
        let [top, right, bottom, left] = self.safe.get();
        let [above, below] = if self.tight() { [0.0; 2] } else { BARS };
        if self.show.is_some() {
            return self.camera.cover([0.0; 4]);
        }
        let in_hand = if self.second_bar() { IN_HAND } else { 0.0 };
        let left = left + if self.tight() || self.folds() { 0.0 } else { TOOLS };
        let [aside, under] = match (self.settings, self.narrow()) {
            (false, _) => [0.0; 2],
            (true, true) => [0.0, (self.camera.view()[1] * LOWER - below).max(0.0)],
            (true, false) => [WIDE + 12.0, 0.0],
        };
        self.camera.cover([top + above, right + aside, bottom + below + in_hand + under - taller, left]);
    }

    /// The thing whose own bar is there: picked up, and neither written in nor on its way.
    pub fn in_hand(&self) -> Option<&Item> {
        let id = self.picked.filter(|_| self.writing.is_none() && self.draw.doing == Doing::Nothing)?;
        self.board.get(id).map(|i| &**i)
    }

    /// There is a bar above the one below: for what is picked up, or for the tool in hand.
    fn second_bar(&self) -> bool {
        self.in_hand().is_some() || self.many_in_hand() || self.draw.tool != Tool::Select
    }

    pub fn many_in_hand(&self) -> bool {
        !self.many.is_empty() && self.draw.doing == Doing::Nothing
    }

    pub fn writes_in(&self, id: Id) -> bool {
        self.writing.as_ref().is_some_and(|w| w.id == id)
    }

    /// Where a thing is on the board: larger while it is being written in, and on a phone never
    /// taller than what can be seen, so that its last row stays in reach.
    pub fn rect_of(&self, item: &Item) -> Rect {
        if item.what.is_line() {
            return bengkel_model::around(&crate::drawn::line_of(self, item));
        }
        let [x, y, w, h] = item.rect();
        if matches!(item.what, What::Words { .. }) {
            return [x, y, w, self.tall.get(&item.id).copied().unwrap_or(h)];
        }
        if !self.writes_in(item.id) || item.what.keeps_size() {
            return [x, y, w, h];
        }
        let widest = (self.camera.view()[0] - 24.0).max(260.0);
        let (good, least) = match &item.what {
            What::Card { .. } => (352.0, 192.0),
            What::Note { .. } => (380.0, 192.0),
            What::List { tasks, .. } => ((196.0 + 52.0 * tasks.len() as f32).min(524.0), 248.0),
            what => crate::widget_view::open_size(what, self.board.desk().tables.is_empty()),
        };
        let h = h.max(good);
        let h = if self.narrow() || self.tight() {
            h.min((self.camera.room() - 2.0 * AROUND).max(least))
        } else {
            h
        };
        [x, y, w.max(360.0).min(widest), h]
    }

    // ---- Moving around -----------------------------------------------------------------------

    /// After moving or zooming the board: draws the next frame from the live values alone,
    /// unless other things have to be laid out first.
    pub fn moved(&mut self, tx: &mut Tx) {
        self.map_window();
        self.board_moves(tx);
        if self.draw.doing != Doing::Nothing {
            self.draw_live();
        }
        if self.scene.follow(&self.camera) {
            tx.instant();
        } else {
            tx.live_only();
        }
    }

    /// The window has another size: on a phone, its keyboard came or went.
    pub fn resized(&mut self, tx: &mut Tx) {
        self.cover();
        if self.show.is_some() {
            return self.fit_show(tx);
        }
        let size = self.camera.view();
        if self.writing.is_none() || size[0] != self.at_rest[0] {
            self.at_rest = size;
        }
        if self.writing.is_none() {
            return self.moved(tx);
        }
        self.scene.follow(&self.camera);
        self.show_open(tx);
    }

    /// Brings the thing that is open for writing to where all of it can be seen, close enough to read.
    pub fn show_open(&mut self, tx: &mut Tx) {
        let Some(item) = self.writing.as_ref().and_then(|w| self.board.get(w.id)) else { return };
        let (narrow, tight) = (self.narrow(), self.tight());
        let zoom = match item.what.keeps_size() {
            // What is written on the board itself is read from where it is.
            true => self.camera.zoom.get().max(crate::camera::READABLE),
            false if narrow || tight => 1.0,
            false => self.camera.zoom.get().max(1.0),
        };
        // A keyboard that is still to come takes the lower part of a phone.
        let below = if narrow && !tight { self.camera.view()[1] * 0.38 } else { 0.0 };
        let [x, y, w, h] = self.rect_of(item);
        // Of a frame and of a file only the name is written.
        let rect = match item.what {
            What::Frame { .. } => [x, y - 44.0, w.min(360.0), 60.0],
            What::File { .. } => [x, y - 54.0, w.clamp(220.0, 420.0), h.min(160.0) + 54.0],
            _ => [x, y, w, h],
        };
        self.go(self.camera.revealed(rect, zoom, below), tx);
    }

    fn stop(&mut self) {
        self.camera.stop();
    }

    /// The board is still on its way somewhere: `poll` takes it there, a frame at a time.
    fn on_its_way(&mut self, tx: &mut Tx) {
        if self.camera.is_on_its_way() {
            tx.wake_after_key(MOVE, Duration::ZERO);
        }
    }

    pub fn go(&mut self, to: Place, tx: &mut Tx) {
        // Before the board was ever shown there is no telling what fits: it finds its own place then.
        if to == self.camera.place() || self.camera.view() == [0.0; 2] {
            return;
        }
        self.camera.go(to, tx.clock());
        if device::calm() {
            self.camera.arrive();
            self.scene.follow(&self.camera);
        }
        self.on_its_way(tx);
    }

    /// The thing in hand, or else the first two side by side where they fit, or else only the first.
    pub fn start_place(&self) -> Place {
        if let Some(rect) = self.show_next {
            return self.place_of(rect);
        }
        if let Some(item) = self.picked.and_then(|id| self.board.get(id)) {
            return self.camera.fitted(self.rect_of(item), 12.0, 1.0);
        }
        let items = &self.board.desk().items;
        // A frame is no thing to begin with, and neither is a line.
        let solid = items.iter().find(|i| !i.what.is_line() && !matches!(i.what, What::Frame { .. })).or(items.first());
        let Some(first) = solid.map(|i| self.rect_of(i)) else {
            return Place { zoom: 1.0, pan: [0.0; 2] };
        };
        let all = self.board.desk().bounds().unwrap_or(first);
        let whole = self.camera.fitted(all, 24.0, 1.0);
        // A board with frames opens on the first one, as it would be presented.
        let desk = self.board.desk();
        let first = desk.frames().first().and_then(|id| desk.get(*id)).map_or(first, |i| {
            let [x, y, w, h] = i.rect();
            [x, y - 34.0, w, h + 34.0]
        });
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

    /// Brings all of a thing to where no bar lies on it, from a little farther away if it has to be.
    /// Does nothing, and says so, where it is too large for that.
    fn show_whole(&mut self, id: Id, tx: &mut Tx) -> bool {
        self.board.get(id).map(|item| self.rect_of(item)).is_some_and(|rect| self.show_rect(rect, tx))
    }

    fn show_rect(&mut self, rect: [f32; 4], tx: &mut Tx) -> bool {
        // Right after writing a phone's keyboard is still there, but on its way out.
        let ([w, h], [rest_w, rest_h]) = (self.camera.view(), self.at_rest);
        self.cover_with(if w == rest_w { (rest_h - h).max(0.0) } else { 0.0 });
        let to = self.camera.zoom_for(rect).map(|zoom| self.camera.revealed(rect, zoom, 0.0));
        self.cover();
        to.map(|to| self.go(to, tx)).is_some()
    }

    /// Something new, in hand: all of it, or as much as there is room for.
    pub fn show_new(&mut self, id: Id, tx: &mut Tx) {
        if !self.show_whole(id, tx) {
            self.reveal(id, tx);
        }
    }

    /// Several new ones, from as far away as it takes to see them all.
    pub fn show_new_ones(&mut self, ids: &[Id], tx: &mut Tx) {
        let mut desk = self.board.desk().clone();
        desk.items.retain(|i| ids.contains(&i.id));
        if let Some(all) = desk.bounds().filter(|all| !self.show_rect(*all, tx)) {
            self.go(self.camera.fitted(all, 24.0, 1.0), tx);
        }
    }

    pub fn reveal(&mut self, id: Id, tx: &mut Tx) {
        self.cover();
        let Some(item) = self.board.get(id) else { return };
        let rect = self.rect_of(item);
        let zoom = self.camera.zoom.get();
        self.go(self.camera.revealed(rect, zoom, 0.0), tx);
    }

    pub fn pan(&mut self, d: &mut Drag, tx: &mut Tx) {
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
        // The other buttons only ever move it.
        if tx.button() != PointerButton::Primary {
            return self.pan(d, tx);
        }
        let tapped = d.phase == Phase::Up && !d.cancelled() && d.dx.hypot(d.dy) < 6.0;
        if d.phase == Phase::Down {
            self.draw.held = self.line_at(d.window, None);
        }
        if let Some(line) = self.draw.held {
            return if tapped && self.dragged.is_none() { self.press_line(line, tx) } else { self.drag_item(line, d, tx) };
        }
        let shift = d.press_mods.shift;
        if tapped && !shift && (self.writing.is_some() || self.adding || !self.chosen().is_empty()) {
            self.put_down(tx);
        } else if !d.touch && (shift || hands::right_drags()) {
            // The other button moves the board, so this one is free to draw a box around things.
            self.drag_box(d, tx);
        } else {
            self.pan(d, tx);
        }
    }

    /// Everything on the board follows the hand, whatever it lies on, while Space is held.
    pub fn drag_by_hand(&mut self, d: &mut Drag, tx: &mut Tx) {
        if let Some(used) = &mut self.space {
            *used |= d.phase == Phase::Move;
        }
        self.pan(d, tx);
    }

    pub fn wheel(&mut self, e: WheelEvent, tx: &mut Tx) -> bool {
        hands::turned(&self.camera, &e, tx.clock());
        self.on_its_way(tx);
        self.moved(tx);
        true
    }

    pub fn pinch(&mut self, e: MagnifyEvent, tx: &mut Tx) -> bool {
        hands::pinched(&self.camera, &e, tx.clock());
        self.on_its_way(tx);
        self.moved(tx);
        true
    }

    // ---- Saving ------------------------------------------------------------------------------

    /// After every change to the board.
    pub fn changed(&mut self, tx: &mut Tx) {
        self.look(tx);
        self.look_at_pictures(tx);
        if self.chosen().iter().any(|id| self.board.get(*id).is_none()) {
            self.choose(self.chosen().into_iter().filter(|id| self.board.get(*id).is_some()).collect());
        }
        if self.show.is_some() {
            self.fit_show(tx);
        }
        if self.current.is_none_or(|id| self.board.get(id).is_none()) {
            self.current = self.board.desk().items.first().map(|i| i.id);
        }
        if let Some(w) = &mut self.writing {
            match self.board.get(w.id) {
                Some(item) => w.follow(item),
                None => self.writing = None,
            }
            self.follow_day();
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

    /// The page closes or goes to the back, and may never run again.
    pub fn leave(&mut self, tx: &mut Tx) {
        self.save(tx);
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

    pub fn kept(&self) -> Kept {
        if self.trouble.is_some() { Kept::Nowhere } else { Kept::Device }
    }

    /// Timers. True when something on screen changed.
    pub fn poll(&mut self, now: f64, tx: &mut Tx) -> bool {
        let mut redraw = false;
        if self.save_at.is_some_and(|at| now >= at) {
            self.save(tx);
            redraw = true;
        }
        if self.look.net.as_ref().is_some_and(|net| net.camera.travel(now)) {
            tx.wake_after_key(MOVE, Duration::ZERO);
        }
        if self.camera.is_on_its_way() {
            self.camera.travel(now);
            self.on_its_way(tx);
            self.map_window();
            self.board_moves(tx);
            if self.show.is_some() {
                self.draw_window(now);
            } else if self.draw.doing != Doing::Nothing {
                self.draw_live();
            }
            if self.scene.follow(&self.camera) {
                tx.instant();
                redraw = true;
            }
        }
        if self.bar_leaves(now) {
            redraw = true;
        }
        if self.told.as_ref().is_some_and(|t| now >= t.until) {
            self.told = None;
            redraw = true;
        }
        self.pictures_pass(now, tx);
        self.time_passes(now, tx) || redraw
    }

    pub fn download(&mut self) {
        let files: Vec<_> = self.board.desk().items.iter().filter_map(|i| match &i.what {
            What::File { file, .. } => Some((*file, i.file_name()?)),
            _ => None,
        }).collect();
        if !files.is_empty() {
            return device::files(device::Files::Copy(bengkel_model::write(self.board.desk()), files));
        }
        device::download("kracked-bengkel", "json", &bengkel_model::write(self.board.desk()));
    }

    pub fn download_unreadable(&mut self) {
        if let Some(text) = self.keeper.unreadable().last() {
            device::download("kracked-bengkel-unreadable", "json", text);
        }
    }

    pub fn choose_file(&mut self) {
        let Some(handle) = self.handle.clone() else { return };
        device::pick(move |text| {
            handle.update(move |s: &mut State, tx: &mut Tx| s.open_file(&text, tx));
        });
    }

    /// Shows the board in a file instead of this one. What is in a backup of the Bengkel before this one
    /// comes next to what is here. Undo brings back what was.
    pub fn open_file(&mut self, text: &str, tx: &mut Tx) {
        let old = bengkel_model::is_old(text);
        let words = match if old { bengkel_model::read_old(text) } else { bengkel_model::read(text) } {
            Ok(desk) => {
                let held = holds(&desk);
                let first = desk.pages.first().map(|p| At::Page(p.id)).or(desk.tables.first().map(|t| At::Table(t.id)));
                self.finish(tx);
                if old {
                    // Opened a second time it brings back what was removed, and leaves the rest as it is now.
                    self.board.change(None, |now, ids| *now = merge(&Desk::default(), now, &desk, Clash::KeepMine, ids));
                } else {
                    self.board.change(None, |now, _| *now = desk);
                }
                self.changed(tx);
                self.look_for_missing(tx);
                if !old {
                    self.go_to(At::Board, tx);
                    self.show_all(tx);
                    return self.tell(format!("Opened a board with {held}"), true, tx);
                }
                let Some(first) = first else {
                    return self.tell("There are no pages or databases in that backup.", false, tx);
                };
                self.go_to(first, tx);
                self.list_open = true;
                return self.tell(format!("Added {held} from your older Bengkel. What you wrote in widgets is on pages too."), true, tx);
            }
            Err(Unreadable::Newer) => "That file is from a newer Kracked Bengkel. Reload the page, then open it again.",
            Err(Unreadable::Damaged) => "That file is damaged, so it can’t be opened. Your board is as it was.",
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

    /// What was just told stays until it is closed: nobody may be looking right now.
    pub fn tell_until_closed(&mut self) {
        self.told.iter_mut().for_each(|told| told.until = f64::MAX);
    }

    // ---- Picking up, writing, putting down ----------------------------------------------------

    pub fn pick(&mut self, id: Id) {
        self.choose(vec![id]);
        self.adding = false;
    }

    /// Pressed once it is picked up; pressed again it can be written in.
    pub fn press(&mut self, id: Id, tx: &mut Tx) {
        // A line that lies over it was meant.
        let line = tx.press_point().filter(|_| !tx.by_keys()).and_then(|p| self.line_at([p.window().x, p.window().y], Some(id)));
        self.press_line(line.unwrap_or(id), tx);
    }

    /// The same, for what is known to be meant.
    fn press_line(&mut self, id: Id, tx: &mut Tx) {
        if self.writes_in(id) {
            return;
        }
        if tx.mods().shift || self.adding {
            self.toggle(id, tx);
        } else if self.picked == Some(id) {
            match self.board.get(id).map(|i| &i.what) {
                Some(What::File { natural: Some(_), .. }) => self.show_large(id, tx),
                _ => self.write(id, None, tx),
            }
        } else {
            self.finish(tx);
            self.pick(id);
        }
    }

    /// Opens a thing for writing, in `part` or else where writing most likely goes on.
    pub fn write(&mut self, id: Id, part: Option<Part>, tx: &mut Tx) {
        self.finish(tx);
        let Some(item) = self.board.get(id).cloned() else { return };
        if item.locked {
            self.pick(id);
            return self.tell("It’s locked. Unlock it to change what it says.", false, tx);
        }
        if matches!(item.what, What::Stroke { .. }) {
            return self.pick(id);
        }
        let first = part.map_or_else(|| self.first_field(&item), Part::key);
        self.pick(id);
        self.writing = Some(Writing::new(&item));
        self.when = DateFieldState::default();
        self.follow_day();
        self.cover();
        self.show_open(tx);
        tx.focus_when_shown(first, false);
    }

    /// Done writing, wherever that was. What was left empty goes; a task still being typed stays.
    pub fn finish(&mut self, tx: &mut Tx) {
        self.finish_page(tx);
        self.finish_record(tx);
        let Some(mut w) = self.writing.take() else { return };
        self.cover();
        self.add_line_to(&mut w);
        if !self.board.get(w.id).is_some_and(|i| matches!(i.what, What::Words { .. })) {
            self.board.settle();
        }
        if let Some(item) = self.board.get(w.id) {
            let tall = self.tall.get(&w.id).copied().filter(|_| matches!(item.what, What::Words { .. }));
            if item.is_empty() {
                self.board.remove(w.id);
            } else if let Some(tall) = tall {
                // For devices that never showed them. It belongs to what was written, so to the same step.
                self.board.update(w.id, Some(Topic::Text(w.id)), |i| i.size[1] = tall);
                self.board.settle();
            } else if item.has_blank_lines() {
                self.board.update(w.id, None, Item::drop_blank_lines);
            }
        }
        self.changed(tx);
    }

    /// Escape, or a press beside everything: first out of writing, then what is open closes, then nothing
    /// is picked up.
    pub fn put_down(&mut self, tx: &mut Tx) -> bool {
        if self.is_writing_page() {
            self.finish(tx);
            tx.focus_when_shown("write-page", false);
            return true;
        }
        if self.draw.tool != Tool::Select {
            self.take_tool(Tool::Select, tx);
            return true;
        }
        if self.settings {
            self.show_settings(false, tx);
            return true;
        }
        if self.here.list {
            self.close(Here { list: false, ..self.here }, tx);
            return true;
        }
        if let Some(last) = self.here.side {
            self.beside(None, tx);
            if let (Side::Record(id), At::Table(_)) = (last, self.here.at) {
                tx.focus_when_shown(format!("record-{id}"), false);
            }
            return true;
        }
        if let Some(id) = self.writing.as_ref().map(|w| w.id) {
            let tight = self.tight();
            self.finish(tx);
            if self.board.get(id).is_some() {
                // Its own bar is back, and on a low screen the others are too: none may lie on it.
                if !self.show_whole(id, tx) && tight {
                    self.reveal(id, tx);
                }
                tx.focus(item_key(id), false);
            } else {
                tx.focus("board", false);
            }
            true
        } else {
            let had = !self.chosen().is_empty() || self.adding;
            self.choose(Vec::new());
            self.adding = false;
            had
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
            Part::Line(line) => self.board.update(id, Some(Topic::Task(line)), |i| i.set_line(line, &words)),
            Part::NewLine => return,
            _ => return self.wrote_part(id, part, &words, tx),
        };
        self.changed(tx);
    }

    // ---- Changing things ---------------------------------------------------------------------

    pub fn add(&mut self, make: fn(Id, [f32; 2]) -> Item, tx: &mut Tx) {
        self.go_to(At::Board, tx);
        self.finish(tx);
        self.add_near(make, self.camera.middle(), [0.5; 2], tx);
    }

    /// Something new as close to `near` as there is room. `corner` says which part of it goes there: its
    /// middle, or its upper left corner.
    pub fn add_near(&mut self, make: fn(Id, [f32; 2]) -> Item, near: [f32; 2], corner: [f32; 2], tx: &mut Tx) {
        let desk = self.board.desk().clone();
        // Drawn things look the way the tools are set.
        let mut plain = make(Id::default(), near);
        self.dress(&mut plain);
        let dressed = move |item: &mut Item| if item.what.is_drawn() {
            (item.what, item.size) = (plain.what.clone(), plain.size);
        };
        let id = self.board.add(|id| {
            let mut item = make(id, near);
            let middle = [0, 1].map(|i| near[i] + (0.5 - corner[i]) * item.size[i]);
            item.at = desk.free_place(item.size, middle);
            dressed(&mut item);
            // A list shows the newest database at once, and any other after a press.
            if let (What::Records { table, view, .. }, Some(newest)) = (&mut item.what, desk.tables.last()) {
                (*table, *view) = (Some(newest.id), Some(newest.views[0].id));
            }
            item
        });
        self.changed(tx);
        match self.board.get(id).map(|i| &i.what) {
            // It can start as it is.
            Some(What::Timer { .. } | What::Shape { .. } | What::Frame { .. }) => {
                self.pick(id);
                self.show_new(id, tx);
                tx.focus_when_shown(item_key(id), false);
            }
            Some(what) if what.is_widget() || what.is_drawn() => self.write(id, None, tx),
            _ => self.write(id, Some(Part::Title), tx),
        }
    }

    pub fn copy(&mut self, id: Id, tx: &mut Tx) {
        self.finish(tx);
        if let Some(copy) = self.board.copy(id) {
            self.pick(copy);
            self.changed(tx);
            self.show_new(copy, tx);
            tx.focus_when_shown(item_key(copy), false);
            tx.announce("Copied", LiveRegion::Polite);
        }
    }

    pub fn remove(&mut self, id: Id, tx: &mut Tx) {
        let Some(item) = self.board.get(id).cloned().filter(|i| !i.locked) else { return };
        // The keyboard goes on from the nearest thing left.
        let next = [Towards::Right, Towards::Left, Towards::Down, Towards::Up].into_iter()
            .find_map(|way| nearest(self.board.desk(), id, way));
        self.writing = None;
        self.choose(Vec::new());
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
        let before = self.board.desk().clone();
        if f(&mut self.board) {
            self.told = None;
            self.changed(tx);
            self.show_change(&before, tx);
            // What was in view may be gone, a whole pack at once, with no more than the edge of something left.
            let [x, y, w, h] = self.camera.seen();
            let seen = |i: &Item| {
                let [ix, iy, iw, ih] = i.rect();
                let part = ((ix + iw).min(x + w) - ix.max(x)).max(0.0) * ((iy + ih).min(y + h) - iy.max(y)).max(0.0);
                part * 2.0 >= (iw * ih).min(w * h)
            };
            let now = self.board.desk();
            if self.here.at == At::Board && before.items.iter().any(|i| seen(i) && now.get(i.id).is_none()) && !now.items.iter().any(|i| seen(i)) {
                self.go(self.start_place(), tx);
            }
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

    fn add_line_to(&mut self, w: &mut Writing) -> bool {
        let Some(edit) = w.part(Part::NewLine) else { return false };
        let words = edit.text.trim().to_string();
        if words.is_empty() {
            return false;
        }
        edit.clear();
        let line = self.board.ids.next();
        self.board.update(w.id, None, |i| i.add_line(line, &words))
    }

    /// Adds the task, the habit or the link that was typed.
    pub fn add_line(&mut self, tx: &mut Tx) {
        let Some(mut w) = self.writing.take() else { return };
        let (id, added) = (w.id, self.add_line_to(&mut w));
        self.writing = Some(w);
        if added {
            self.changed(tx);
            // It grew by a line, and Done moved down with it.
            self.show_open(tx);
            tx.scroll_to_bottom("write-tasks");
            tx.announce(format!("{} added", self.kind_of_line(id)), LiveRegion::Polite);
        }
        tx.focus(Part::NewLine.key(), false);
    }

    pub fn remove_line(&mut self, id: Id, line: Id, tx: &mut Tx) {
        self.board.update(id, None, |i| i.remove_line(line));
        self.changed(tx);
        tx.focus(Part::NewLine.key(), false);
        self.tell(format!("{} removed", self.kind_of_line(id)), true, tx);
    }

    fn kind_of_line(&self, id: Id) -> &'static str {
        match self.board.get(id).map(|i| &i.what) {
            Some(What::Habits { .. }) => "Habit",
            Some(What::Links { .. }) => "Link",
            _ => "Task",
        }
    }

    /// A mouse drags anything. A finger first picks a thing up and then drags it, so that swiping
    /// across a full board moves the board.
    pub fn drag_item(&mut self, id: Id, d: &mut Drag, tx: &mut Tx) {
        if d.phase == Phase::Down {
            // A line that lies over it was meant.
            self.draw.held = self.line_at(d.window, Some(id)).or(Some(id));
        }
        let id = self.draw.held.unwrap_or(id);
        let locked = self.is_locked(id);
        if tx.button() != PointerButton::Primary || d.touch && (locked || !self.is_chosen(id)) {
            return self.pan(d, tx);
        }
        if d.press_mods.shift || locked {
            return self.drag_box(d, tx);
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
                    if !self.draw.pulled.is_empty() {
                        self.draw_live();
                    }
                    tx.live_only();
                } else {
                    if !self.writes_in(id) {
                        self.finish(tx);
                    }
                    self.dragged = Some(id);
                    if !self.many.contains(&id) {
                        self.pick(id);
                    }
                    self.set_off(&self.chosen());
                    self.draw_live();
                    tx.instant();
                }
            }
            Phase::Up => {
                let [dx, dy] = self.nudge.get();
                self.nudge.snap([0.0; 2]);
                if self.dragged.take().is_none() {
                    return tx.live_only();
                }
                if d.cancelled() {
                    self.arrived();
                } else {
                    self.set_down([dx, dy], tx);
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
                let mut size = [w + d.dx / zoom, h + d.dy / zoom];
                let what = self.board.get(id).map(|i| &i.what);
                if matches!(what, Some(What::Stroke { .. })) || tx.mods().shift && matches!(what, Some(What::Shape { .. })) {
                    // It keeps its form.
                    let grown = (size[0] / w).max(size[1] / h).max(0.05);
                    size = [w * grown, h * grown];
                }
                if matches!(what, Some(What::File { natural: Some(_), .. })) {
                    let grown = (size[0] / w).max(size[1] / h);
                    let grown = grown.max(24.0 / w.min(h)).min(6000.0 / w.max(h));
                    size = [w * grown, h * grown];
                }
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
        if self.show.is_some() {
            return self.show_key(e, tx);
        }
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
        if self.writing.is_some() || self.is_writing_page() {
            return false;
        }
        if self.here.at == At::Board {
            if e.is_command('a') {
                self.choose_all(tx);
                return true;
            }
            if e.key == Key::Enter && self.place_in_middle(tx) || self.chosen_key(e, tx) {
                return true;
            }
        }
        if e.mods.ctrl || e.mods.alt {
            return false;
        }
        let Key::Text(t) = &e.key else { return false };
        match (t.as_str(), self.here.at) {
            // With something else in focus, Space presses that.
            (" ", At::Board) if tx.focused().is_none_or(|key| key == "board") => self.hold_space(),
            (key, At::Board) if Tool::of(key).is_some() => {
                let tool = Tool::of(key).unwrap_or_default();
                self.take_tool(if self.draw.tool == tool { Tool::Select } else { tool }, tx);
            }
            ("p" | "P", _) => self.add_page(None, "", tx),
            ("b" | "B", _) => self.go_to(At::Board, tx),
            ("g" | "G", _) => self.go_to(At::Graph, tx),
            ("w" | "W", At::Page(_)) => self.write_page(false, tx),
            ("+" | "=", At::Graph) => self.zoom_graph(1.25, tx),
            ("-" | "_", At::Graph) => self.zoom_graph(0.8, tx),
            ("0", At::Graph) => self.show_whole_graph(tx),
            (key, At::Board) => return self.key_on_board(key, tx),
            _ => return false,
        }
        true
    }

    fn key_on_board(&mut self, key: &str, tx: &mut Tx) -> bool {
        match key {
            "+" | "=" => self.zoom_by(1.25, tx),
            "-" | "_" => self.zoom_by(0.8, tx),
            "0" => self.show_all(tx),
            "1" => self.full_size(tx),
            "c" | "C" => self.add(Item::card, tx),
            "i" | "I" => self.choose_files(None),
            "n" | "N" => self.add(Item::note, tx),
            "k" | "K" => self.add(Item::list, tx),
            _ => return false,
        }
        true
    }

    fn hold_space(&mut self) {
        self.space.get_or_insert(false);
    }

    /// Any key that comes up again. Space alone, without a drag, presses the thing it was held on.
    pub fn key_up(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        if e.key != Key::Text(" ".into()) {
            return false;
        }
        let Some(used) = self.space.take() else { return false };
        let on = self.current.filter(|id| tx.focused() == Some(&item_key(*id)));
        if let Some(id) = on.filter(|_| !used) {
            self.press(id, tx);
        }
        true
    }

    /// The window is no longer the one in use: what is held down now, nobody hears of coming up.
    pub fn looked_at(&mut self, on: bool, _: &mut Tx) {
        if !on {
            self.space = None;
        }
    }

    pub fn board_key(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        let Some(way) = Towards::of(&e.key).filter(|_| self.writing.is_none()) else { return false };
        if self.show.is_some() || e.mods.shift && self.chosen_key(e, tx) {
            return self.show.is_none();
        }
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
        if self.board.get(id).is_none() || self.show.is_some() {
            return false;
        }
        // Something else may be picked up than what has the focus.
        if e.mods.shift && Towards::of(&e.key).is_some() && !self.is_chosen(id) {
            self.pick(id);
        }
        if let Some(way) = Towards::of(&e.key) {
            if e.mods.alt && !self.is_locked(id) {
                let [dw, dh] = way.step(20.0);
                self.board.update(id, Some(Topic::Size(id)), |i| i.size = [i.size[0] + dw, i.size[1] + dh]);
                self.changed(tx);
            } else if e.mods.shift {
                return self.chosen_key(e, tx);
            } else if let Some(next) = nearest(self.board.desk(), id, way) {
                self.focus_on(next, tx);
            }
            return true;
        }
        match &e.key {
            Key::Text(t) if t == " " && !e.mods.ctrl && !e.mods.alt && tx.focused() == Some(&item_key(id)) => self.hold_space(),
            Key::Enter if e.mods.shift => {
                // From here on the arrow keys look for the next one, and leave these picked up.
                self.adding = true;
                self.toggle(id, tx);
            }
            Key::Delete | Key::Backspace if !self.is_chosen(id) => self.remove(id, tx),
            Key::PageDown => self.focus_on(in_turn(self.board.desk(), id, 1), tx),
            Key::PageUp => self.focus_on(in_turn(self.board.desk(), id, -1), tx),
            _ if e.is_command('d') && !self.is_chosen(id) => {
                self.pick(id);
                self.copy_chosen(tx);
            }
            _ => return false,
        }
        true
    }

    fn focus_on(&mut self, id: Id, tx: &mut Tx) {
        self.current = Some(id);
        if self.picked.is_some() && !self.adding {
            self.pick(id);
        }
        self.reveal(id, tx);
        tx.focus_when_shown(item_key(id), true);
    }
}

/// What someone has, counted.
fn holds(desk: &Desk) -> String {
    let count = |n: usize, one: &str| (n > 0).then(|| format!("{n} {one}{}", if n == 1 { "" } else { "s" }));
    let all = [count(desk.items.len(), "thing"), count(desk.pages.len(), "page"), count(desk.tables.len(), "database")];
    let all: Vec<String> = all.into_iter().flatten().collect();
    match &all[..] {
        [] => "nothing on it".into(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

pub fn kind_of(item: &Item) -> &'static str {
    match item.what {
        What::Card { .. } => "Card",
        What::Note { .. } => "Note",
        What::List { .. } => "Task list",
        What::Records { .. } => "Database list",
        What::Timer { .. } => "Focus timer",
        What::Countdown { .. } => "Countdown",
        What::Goal { .. } => "Goal",
        What::Habits { .. } => "Habits",
        What::Links { .. } => "Links",
        What::Words { .. } => "Text",
        What::Shape { .. } => "Shape",
        What::Arrow { .. } => "Arrow",
        What::Frame { .. } => "Frame",
        What::Stroke { marker: true, .. } => "Marker line",
        What::Stroke { .. } => "Drawn line",
        What::File { natural: Some(_), .. } => "Picture",
        What::File { .. } => "File",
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

    pub fn step(self, by: f32) -> [f32; 2] {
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
    let middle = |i: &Item| {
        let [x, y, w, h] = desk.rect(i);
        [x + w / 2.0, y + h / 2.0]
    };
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
    let mut all: Vec<_> = desk.items.iter().map(|i| {
        let [x, y, ..] = desk.rect(i);
        ((y / 80.0).floor(), x, i.id)
    }).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
    let now = all.iter().position(|(_, _, id)| *id == from).unwrap_or(0) as isize;
    all.get((now + by).rem_euclid(all.len().max(1) as isize) as usize).map_or(from, |(_, _, id)| *id)
}
