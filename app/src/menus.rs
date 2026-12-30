//! The app's own menu under the right mouse button, a long press, or the menu key: for the board, and for what
//! lies on it. A text field keeps the browser's, which knows how to paste and to spell.

use bengkel_kit::{icons, theme::*};
use bengkel_model::{Id, Item, What};
use rune::{El, Icon, PointerEvent, PointerKind, PointerPress, Tx, icon};
use rune_kit::{Kit, Menu, MenuEntry, MenuItem};

use crate::chosen::Line;
use crate::draw::Tool;
use crate::state::{Part, State, item_key};
use crate::things::{LABELS, label_color};

/// What was pressed, and where.
#[derive(Clone, Copy)]
pub struct Clicked {
    /// In the window, where the menu opens.
    at: PointerPress,
    /// On the board, where something new goes.
    place: [f32; 2],
    on: Option<Id>,
}

impl State {
    /// `on` a thing, or on the empty board.
    pub fn click_menu(&mut self, on: Option<Id>, p: PointerEvent, tx: &mut Tx) {
        self.finish(tx);
        self.space = None;
        // A line that lies there was meant, if there is one.
        let on = if tx.by_keys() { on } else { self.line_at([p.window().x, p.window().y], on).or(on) };
        match on {
            // A menu for all of them.
            Some(id) if self.many.contains(&id) => {}
            Some(id) => self.pick(id),
            None => self.choose(Vec::new()),
        }
        // From the keyboard there is no place to go by.
        let place = if tx.by_keys() { self.camera.middle() } else { self.camera.on_board([p.window().x, p.window().y]) };
        self.clicked = Some(Clicked { at: p.window(), place, on });
        self.click_menu.close();
        self.click_menu.open();
    }

    fn add_there(&mut self, make: fn(Id, [f32; 2]) -> Item, place: [f32; 2], tx: &mut Tx) {
        self.add_near(make, place, [0.0; 2], tx);
    }
}

fn entry(name: &'static str, i: &'static Icon, short: &'static str, keys: bool, does: impl Fn(&mut State, &mut Tx) + 'static) -> MenuItem {
    let e = MenuItem::new(name).lead(icon(i, 20.0).color(ink_2())).on_select_tx(does);
    if keys && !short.is_empty() { e.shortcut(short) } else { e }
}

/// A finger that rests on `e` opens the menu too. The app counts the time itself: not every browser on a phone
/// says so. Never around a text field, where it selects a word.
pub fn held(e: El, on: Option<Id>) -> El {
    e.long_press_pointer_kinds([PointerKind::Touch, PointerKind::Pen])
        .on_long_press(move |s: &mut State, p, tx| s.click_menu(on, p, tx))
}

pub fn with(menu: Menu, entry: MenuEntry) -> Menu {
    match entry {
        MenuEntry::Item(item) => menu.item(*item),
        _ => menu.separator(),
    }
}

pub fn click_menu(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(Clicked { at, place, on }) = s.clicked.filter(|_| s.click_menu.is_open()) else { return };
    // Nobody presses keys on a phone.
    let keys = !s.narrow();
    let item = on.and_then(|id| s.board.get(id));
    let menu = rune_kit::context_menu("click", rune::el(), Some(at))
        .open_state(&s.click_menu, |s: &mut State| &mut s.click_menu)
        .min_width(228.0)
        .focus_return(on.map_or("board".into(), item_key));
    let menu = match item {
        Some(item) if s.many.contains(&item.id) => for_many(s, keys).into_iter().fold(menu.label("What to do with them"), with),
        Some(item) => for_thing(item, keys).into_iter().fold(menu.label("What to do with it"), with),
        None => for_board(s, place, keys).into_iter().fold(menu.label("What to do here"), with),
    };
    menu.build_overlay(k, layer);
}

fn for_thing(item: &Item, keys: bool) -> Vec<MenuEntry> {
    let id = item.id;
    let copy = entry("Make a copy", &icons::COPY, "Ctrl D", keys, |s, tx| s.copy_chosen(tx));
    if item.locked {
        return vec![MenuEntry::item(entry("Unlock", &icons::UNLOCK, "", keys, |s, tx| s.lock(false, tx))), MenuEntry::item(copy)];
    }
    let write = match item.what {
        What::Frame { .. } | What::File { .. } => "Rename",
        _ if item.what.is_widget() => "Change",
        _ => "Write",
    };
    let mut all = Vec::new();
    if matches!(item.what, What::Frame { .. }) {
        all.push(MenuEntry::item(entry("Present from here", &icons::PRESENT, "", keys, move |s, tx| s.present(Some(id), tx))));
    }
    if !matches!(item.what, What::Stroke { .. }) {
        all.push(MenuEntry::item(entry(write, &icons::PENCIL, "Enter", keys, move |s, tx| s.write(id, None, tx))));
    }
    if matches!(item.what, What::File { .. }) {
        all.push(MenuEntry::item(entry("Download", &icons::DOWN, "", keys, move |s, _| s.save_file(id))));
    }
    if let What::Card { label, .. } = &item.what {
        let labels = std::iter::once(("None", "")).chain(LABELS.map(|l| (l, l))).map(|(name, value)| {
            let dot = rune::el().size(10.0, 10.0).radius(5.0)
                .fill(if value.is_empty() { muted().alpha(0.4) } else { label_color(value) });
            MenuEntry::item(MenuItem::new(name).key(format!("click-label-{name}")).lead(dot).radio(label == value)
                .on_select_tx(move |s: &mut State, tx: &mut Tx| s.set_label(id, value, tx)))
        });
        all.push(MenuEntry::item(MenuItem::new("Label").key("click-labels")
            .lead(icon(&icons::TAG, 20.0).color(ink_2())).submenu_min_width(180.0).submenu_entries(labels.collect())));
    }
    if matches!(item.what, What::List { .. }) {
        all.push(MenuEntry::item(entry("Add a task", &icons::TASK, "", keys, move |s, tx| s.write(id, Some(Part::NewLine), tx))));
    }
    all.push(MenuEntry::item(copy));
    all.push(MenuEntry::item(entry("Pick more things", &icons::SEVERAL, if keys { "Shift Enter" } else { "" }, keys, |s, tx| s.choose_more(tx))));
    all.push(MenuEntry::Separator);
    all.extend(order(keys));
    all.push(MenuEntry::item(entry("Lock", &icons::LOCK, "", keys, |s, tx| s.lock(true, tx))));
    all.push(MenuEntry::Separator);
    all.push(MenuEntry::item(MenuItem::new("Remove").danger(true).lead(icon(&icons::BIN, 20.0).color(red()))
        .on_select_tx(move |s: &mut State, tx: &mut Tx| s.remove(id, tx))));
    all
}

fn order(keys: bool) -> [MenuEntry; 2] {
    [
        MenuEntry::item(entry("To the front", &icons::FRONT, "Ctrl ]", keys, |s, tx| s.pile(true, tx))),
        MenuEntry::item(entry("To the back", &icons::BACK, "Ctrl [", keys, |s, tx| s.pile(false, tx))),
    ]
}

/// The ways to line up what is picked up.
pub fn lines(s: &State) -> Vec<MenuEntry> {
    let way = |name, i: &'static Icon, how| MenuEntry::item(entry(name, i, "", false, move |s, tx| s.line_up(how, tx)));
    let mut all = vec![
        way("Left edges", &icons::TO_LEFT, Line::Left),
        way("Centres", &icons::TO_CENTRE, Line::Centre),
        way("Right edges", &icons::TO_RIGHT, Line::Right),
        MenuEntry::Separator,
        way("Top edges", &icons::TO_TOP, Line::Top),
        way("Middles", &icons::TO_MIDDLE, Line::Middle),
        way("Bottom edges", &icons::TO_BOTTOM, Line::Bottom),
    ];
    if s.many.len() > 2 {
        all.extend([
            MenuEntry::Separator,
            way("Spread sideways", &icons::SPREAD_ASIDE, Line::Aside),
            way("Spread downwards", &icons::SPREAD_DOWN, Line::Down),
        ]);
    }
    all
}

fn for_many(s: &State, keys: bool) -> Vec<MenuEntry> {
    let mut all = vec![MenuEntry::item(MenuItem::new("Line up").key("click-lines").lead(icon(&icons::TO_LEFT, 20.0).color(ink_2()))
        .submenu_min_width(200.0).submenu_entries(lines(s)))];
    if s.pair().is_some() {
        all.push(MenuEntry::item(entry("Connect with an arrow", &icons::ARROW, "", keys, |s, tx| s.connect(tx))));
    }
    all.push(MenuEntry::item(entry("Make copies", &icons::COPY, "Ctrl D", keys, |s, tx| s.copy_chosen(tx))));
    all.push(MenuEntry::Separator);
    all.extend(order(keys));
    let locked = s.many.iter().all(|id| s.is_locked(*id));
    let (name, i) = if locked { ("Unlock", &icons::UNLOCK) } else { ("Lock", &icons::LOCK) };
    all.push(MenuEntry::item(entry(name, i, "", keys, move |s, tx| s.lock(!locked, tx))));
    all.push(MenuEntry::Separator);
    all.push(MenuEntry::item(MenuItem::new("Remove").danger(true).lead(icon(&icons::BIN, 20.0).color(red())).on_select_tx(State::remove_chosen)));
    all
}

fn for_board(s: &State, place: [f32; 2], keys: bool) -> Vec<MenuEntry> {
    type Make = fn(Id, [f32; 2]) -> Item;
    let add = |name, i: &'static Icon, short, make: Make| {
        MenuEntry::item(entry(name, i, short, keys, move |s, tx| s.add_there(make, place, tx)).lead(icon(i, 20.0).color(green())))
    };
    let widgets = vec![
        add("Database list", &icons::ROWS, "", Item::records),
        add("Focus timer", &icons::TIMER, "", Item::timer),
        add("Countdown", &icons::FLAG, "", Item::countdown),
        add("Goal", &icons::GOAL, "", Item::goal),
        add("Habits", &icons::HABITS, "", Item::habits),
        add("Links", &icons::LINK, "", Item::links),
    ];
    let tool = |name, i: &'static Icon, short, t| {
        MenuEntry::item(entry(name, i, short, keys, move |s, tx| s.take_tool(t, tx)).lead(icon(i, 20.0).color(green())))
    };
    let draw = vec![
        add("Text", &icons::WORDS, "T", Item::words),
        add("Shape", &icons::SHAPES, "S", crate::draw::shape),
        add("Frame", &icons::FRAME, "F", Item::frame),
        MenuEntry::Separator,
        tool("Arrow", &icons::ARROW, "A", Tool::Arrow),
        tool("Pen", &icons::PEN, "P", Tool::Pen),
        tool("Marker", &icons::MARKER, "M", Tool::Marker),
        tool("Eraser", &icons::ERASER, "E", Tool::Eraser),
    ];
    vec![
        add("Card", &icons::CARD, "C", Item::card),
        add("Note", &icons::NOTE, "N", Item::note),
        add("Task list", &icons::LIST, "K", Item::list),
        MenuEntry::item(entry("Picture or file", &icons::PICTURE, "I", keys, move |s, _| s.choose_files(Some(place))).lead(icon(&icons::PICTURE, 20.0).color(green()))),
        MenuEntry::item(MenuItem::new("Widgets").key("click-widgets").lead(icon(&icons::TIMER, 20.0).color(green()))
            .submenu_min_width(200.0).submenu_entries(widgets)),
        MenuEntry::item(MenuItem::new("Draw").key("click-draw").lead(icon(&icons::PEN, 20.0).color(green()))
            .submenu_min_width(200.0).submenu_entries(draw)),
        MenuEntry::Separator,
        MenuEntry::item(entry("Undo", &icons::UNDO, "Ctrl Z", keys, State::undo).disabled(!s.board.can_undo())),
        MenuEntry::item(entry("Do again", &icons::REDO, "Ctrl Y", keys, State::redo).disabled(!s.board.can_redo())),
        MenuEntry::item(entry("Show everything", &icons::ALL, "0", keys, State::show_all)),
        MenuEntry::Separator,
        MenuEntry::item(entry("Look and controls", &icons::SLIDERS, "", keys, |s, tx| s.show_settings(true, tx))),
    ]
}
