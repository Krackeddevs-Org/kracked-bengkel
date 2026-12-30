use bengkel_model::What;
use rune::{MagnifyEvent, PointerButton, WheelEvent};

use super::*;
use crate::hands::{self, Wheel};

const AT: (f32, f32) = (900.0, 560.0);

impl Screen {
    fn plain(size: (f32, f32)) -> Screen {
        hands::choose_wheel(Wheel::Auto);
        hands::choose_right(true);
        let s = Screen::first(size);
        hands::remember();
        s
    }

    fn turn(&mut self, e: WheelEvent) {
        self.0.wheel_event(e.at(AT.0, AT.1));
        self.wait(0.6);
    }

    /// Holds a button other than the first, moves and lets go.
    fn drag_with(&mut self, button: PointerButton, from: (f32, f32), by: (f32, f32)) {
        self.0.pointer_move(from.0, from.1);
        let second = button == PointerButton::Secondary;
        if second { self.0.secondary_down(from.0, from.1) } else { self.0.button_down(from.0, from.1, button) }
        self.wait(FRAME);
        for i in 1..=6 {
            let part = i as f32 / 6.0;
            self.0.pointer_move(from.0 + by.0 * part, from.1 + by.1 * part);
            self.wait(FRAME);
        }
        let to = (from.0 + by.0, from.1 + by.1);
        if second { self.0.secondary_up(to.0, to.1) } else { self.0.button_up(to.0, to.1, button) }
        self.wait(0.3);
    }

    fn right_click(&mut self, at: (f32, f32)) {
        self.0.pointer_move(at.0, at.1);
        self.0.secondary_down(at.0, at.1);
        self.wait(FRAME);
        self.0.secondary_up(at.0, at.1);
        self.wait(0.5);
    }

    fn place(&self) -> (f32, [f32; 2]) {
        (self.state().camera.zoom.get(), self.state().camera.pan.get())
    }

    fn choose(&mut self, name: &str) {
        self.0.click_by_role("menuitem", name);
        self.wait(0.6);
    }

    fn offers(&self, name: &str) -> bool {
        self.0.find_by_role("menuitem", name).is_ok()
    }
}

fn notch(clicks: f32) -> WheelEvent {
    WheelEvent::new(0.0, 100.0 * clicks).notch(true).ticks(Some(clicks))
}

#[test]
fn a_mouse_wheel_zooms_at_the_pointer_and_fingers_move() {
    let mut s = Screen::plain(LAPTOP);
    let (zoom, pan) = s.place();
    let under = [(AT.0 - pan[0]) / zoom, (AT.1 - pan[1]) / zoom];
    s.turn(notch(1.0));
    let (closer, now) = s.place();
    assert!((closer / zoom - 1.2).abs() < 0.01, "{zoom} to {closer}");
    assert!((under[0] * closer + now[0] - AT.0).abs() < 0.2 && (under[1] * closer + now[1] - AT.1).abs() < 0.2);
    s.turn(notch(-1.0));
    assert!((s.place().0 - zoom).abs() < 0.01);
    // Two fingers on a trackpad.
    let (zoom, [x, y]) = s.place();
    s.turn(WheelEvent::new(-14.0, 33.0).precise(true));
    assert_eq!(s.place(), (zoom, [x - 14.0, y + 33.0]));
    // With Shift the wheel goes sideways.
    s.turn(WheelEvent::new(100.0, 0.0).notch(true).ticks(Some(1.0)).mods(Mods { shift: true, ..Mods::default() }));
    let now = s.place();
    assert!(now.0 == zoom && (now.1[0] - x - 86.0).abs() < 0.5 && now.1[1] == y + 33.0, "{now:?}");
}

#[test]
fn the_wheel_moves_the_view_smoothly_and_lays_nothing_out() {
    let mut s = Screen::plain(LAPTOP);
    s.wait(0.5);
    let (first, drawn) = (s.place().0, crate::view::DRAWN.get());
    s.0.wheel_event(notch(1.0).at(AT.0, AT.1));
    let mut steps = Vec::new();
    for _ in 0..30 {
        let before = s.place().0;
        s.wait(FRAME);
        if s.place().0 != before {
            steps.push(s.place().0 / before);
        }
    }
    assert!(steps.len() > 8 && steps.iter().all(|s| *s > 1.0 && *s < 1.08), "{steps:?}");
    assert!((s.place().0 / first - 1.2).abs() < 0.01);
    assert!(crate::view::DRAWN.get() - drawn <= 1, "{}", crate::view::DRAWN.get() - drawn);
}

#[test]
fn the_wheel_does_what_was_chosen() {
    let mut s = Screen::plain(LAPTOP);
    s.click("more-button");
    s.choose("Look and controls");
    s.click("wheel-Trackpad");
    let (zoom, [x, y]) = s.place();
    s.turn(notch(-1.0));
    let now = s.place();
    assert!(now.0 == zoom && now.1[0] == x && (now.1[1] - y + 100.0).abs() < 0.5, "{now:?}");
    // Ctrl and the wheel zoom all the same.
    s.0.magnify_event(MagnifyEvent::new(0.2).ticks(Some(1.0)).at(AT.0, AT.1));
    s.wait(0.6);
    assert!((s.place().0 / zoom - 1.2).abs() < 0.01);
    s.click("wheel-Mouse");
    s.turn(WheelEvent::new(0.0, -50.0).precise(true));
    assert!((s.place().0 / zoom - 1.2 / 1.2f32.sqrt()).abs() < 0.01);
    // It is kept for next time, and is no part of the board.
    assert!(!s.state().board.can_undo());
    let _ = Screen::again(LAPTOP);
    hands::remember();
    assert_eq!(hands::wheel(), Wheel::Zooms);
}

#[test]
fn the_right_button_and_the_wheel_button_drag_the_board_even_on_a_card() {
    for button in [PointerButton::Secondary, PointerButton::Middle] {
        for on_a_card in [true, false] {
            let mut s = Screen::plain(LAPTOP);
            let title = s.items()[0].title().to_string();
            let from = if on_a_card { s.middle(&title) } else { AT };
            let (at, (zoom, [x, y])) = (s.titled(&title).at, s.place());
            s.drag_with(button, from, (-120.0, 60.0));
            assert_eq!(s.place(), (zoom, [x - 120.0, y + 60.0]), "{button:?} on a card: {on_a_card}");
            assert_eq!(s.titled(&title).at, at);
            assert!(!s.state().click_menu.is_open() && s.state().picked.is_none() && s.state().writing.is_none());
        }
    }
}

#[test]
fn a_right_button_that_only_opens_the_menu_moves_nothing() {
    let mut s = Screen::plain(LAPTOP);
    s.click("more-button");
    s.choose("Look and controls");
    s.click("right-drags");
    let before = s.place();
    s.drag_with(PointerButton::Secondary, (400.0, 600.0), (-120.0, 60.0));
    assert_eq!(s.place(), before);
    s.right_click((400.0, 600.0));
    assert!(s.offers("Card"));
}

#[test]
fn holding_space_moves_the_board_whatever_lies_there() {
    let mut s = Screen::plain(LAPTOP);
    let title = s.items()[0].title().to_string();
    let space = KeyEvent { key: Key::Text(" ".into()), mods: Mods::default() };
    let (at, (zoom, [x, y])) = (s.titled(&title).at, s.place());
    s.0.key(space.clone());
    s.wait(FRAME);
    let from = s.middle(&title);
    s.drag(from, (70.0, 30.0));
    s.0.key_up(space.clone());
    s.wait(0.3);
    assert_eq!(s.place(), (zoom, [x + 70.0, y + 30.0]));
    assert!(s.titled(&title).at == at && s.state().picked.is_none() && s.state().space.is_none());
    // Alone it still presses what has the focus.
    let card = s.id(&title);
    s.click(&item_key(card));
    assert_eq!(s.state().picked, Some(card));
    s.0.key(space.clone());
    s.0.key_up(space.clone());
    s.wait(0.5);
    assert!(s.state().writes_in(card));
    // And in a field it is a space.
    s.write("a b");
    let says = |s: &Screen| write(s.state().board.desk()).contains("a b");
    assert!(says(&s));
    // On a button it presses that.
    s.key(Key::Escape);
    s.act(|_, tx| tx.focus("undo", true));
    s.wait(0.2);
    s.0.key(space.clone());
    s.0.key_up(space);
    s.wait(0.3);
    assert!(!says(&s) && s.state().space.is_none());
}

#[test]
fn a_right_click_opens_the_menu_of_what_lies_there() {
    let mut s = Screen::plain(LAPTOP);
    let first = s.items().iter().find(|i| matches!(i.what, What::Card { .. })).unwrap().title().to_string();
    let (id, n) = (s.id(&first), s.items().len());
    s.right_click(s.middle(&first));
    assert!(s.offers("Write") && s.offers("Make a copy") && !s.offers("Task list"));
    assert_eq!(s.state().picked, Some(id));
    s.choose("Make a copy");
    assert_eq!(s.items().len(), n + 1);
    s.right_click(s.middle(&first));
    s.choose("Label");
    s.0.click_by_role("menuitemradio", "Waiting");
    s.wait(0.5);
    assert!(matches!(&s.items().iter().find(|i| i.id == id).unwrap().what, What::Card { label, .. } if label == "Waiting"));
    assert!(!s.state().click_menu.is_open());
    s.right_click(s.middle(&first));
    s.choose("Remove");
    assert!(s.items().iter().all(|i| i.id != id));
    s.click("told-undo");
    assert!(s.items().iter().any(|i| i.id == id));
}

#[test]
fn something_new_goes_where_the_right_click_was() {
    let mut s = Screen::plain(LAPTOP);
    s.act(|s, tx| s.clear(tx));
    s.wait(0.3);
    s.right_click((420.0, 330.0));
    assert!(s.offers("Undo"));
    s.choose("Note");
    let (at, camera) = (s.items()[0].at, &s.state().camera);
    // Writing brought it into view, so the place is compared on the board.
    assert!(matches!(s.items()[0].what, What::Note { .. }) && at[0].is_finite() && camera.zoom.get() >= 1.0);
    s.write("Here");
    s.key(Key::Escape);
    s.act(|s, _| s.camera.set(1.0, [0.0; 2]));
    s.right_click((700.0, 300.0));
    s.choose("Widgets");
    s.choose("Focus timer");
    let timer = s.items().iter().find(|i| matches!(i.what, What::Timer { .. })).unwrap();
    assert_eq!(timer.at, [700.0, 300.0]);
}

#[test]
fn the_menu_key_and_a_long_press_open_the_menu_too() {
    let mut s = Screen::plain(LAPTOP);
    let first = s.items()[0].title().to_string();
    s.click(&item_key(s.id(&first)));
    s.press_key(Key::Function(10), Mods { shift: true, ..Mods::default() });
    assert!(s.offers("Remove"));
    s.key(Key::Escape);
    assert!(!s.state().click_menu.is_open());
    assert_eq!(s.focus(), item_key(s.id(&first)));

    let mut s = Screen::plain(PHONE);
    let first = s.items()[0].title().to_string();
    let at = s.middle(&first);
    s.0.touch(1, TouchPhase::Started, at.0, at.1, s.1);
    s.wait(0.8);
    s.0.touch(1, TouchPhase::Ended, at.0, at.1, s.1);
    s.wait(0.5);
    assert!(s.offers("Make a copy") && s.state().writing.is_none());
    s.key(Key::Escape);
    // On the bare board too, but in a text field it is for selecting words.
    s.act(|s, tx| s.clear(tx));
    s.wait(0.3);
    let hold = |s: &mut Screen, at: (f32, f32)| {
        s.0.touch(1, TouchPhase::Started, at.0, at.1, s.1);
        s.wait(0.8);
        s.0.touch(1, TouchPhase::Ended, at.0, at.1, s.1);
        s.wait(0.5);
    };
    hold(&mut s, (180.0, 200.0));
    assert!(s.offers("Task list"));
    s.choose("Note");
    s.write("Words");
    let at = s.0.find("write-title").unwrap();
    hold(&mut s, at);
    assert!(!s.state().click_menu.is_open() && s.state().writing.is_some());
}

#[test]
fn a_text_field_keeps_the_browsers_menu() {
    let mut s = Screen::plain(LAPTOP);
    let first = s.items()[0].title().to_string();
    s.click(&item_key(s.id(&first)));
    // Held it opens the menu, so the key counts when it comes up.
    s.key(Key::Enter);
    s.0.key_up(KeyEvent { key: Key::Enter, mods: Mods::default() });
    s.wait(0.3);
    assert!(s.state().writing.is_some());
    // Beside the field the right button still drags, on the ground and on another thing.
    let other = s.middle(&s.items()[1].title().to_string());
    for from in [(40.0, 620.0), other] {
        let (zoom, [x, y]) = s.place();
        s.drag_with(PointerButton::Secondary, from, (-60.0, 20.0));
        assert_eq!(s.place(), (zoom, [x - 60.0, y + 20.0]), "{from:?} writing {}", s.state().writing.is_some());
        assert!(s.state().writing.is_some(), "after a drag from {from:?}, menu {}, focus {}", s.state().click_menu.is_open(), s.focus());
    }
    let at = s.0.find("write-title").expect("a title");
    s.0.pointer_move(at.0, at.1);
    s.0.secondary_down(at.0, at.1);
    assert_eq!(s.0.secondary_claim(), "field");
    s.0.secondary_up(at.0, at.1);
    s.wait(0.5);
    assert!(!s.state().click_menu.is_open() && s.state().writing.is_some());
}

#[test]
fn the_panel_leaves_the_board_in_sight_and_closes_with_escape() {
    for size in [LAPTOP, PHONE, (800.0, 480.0)] {
        let mut s = Screen::plain(size);
        s.click("more-button");
        s.choose("Look and controls");
        assert!(s.shows("settings-close") && s.focus() == "settings-close");
        let panel = seen(&s, "settings");
        assert!(panel[0] >= 0.0 && panel[1] >= 0.0 && panel[0] + panel[2] <= size.0 && panel[1] + panel[3] <= size.1, "{panel:?} in {size:?}");
        // At least a third of the screen still shows the board.
        assert!(panel[2] * panel[3] < 0.66 * size.0 * size.1, "{panel:?} in {size:?}");
        s.key(Key::Escape);
        assert!(!s.shows("settings-close") && s.focus() == "more-button");
    }
}
