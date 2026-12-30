use bengkel_model::{Bend, Big, Form, Ink, What};
use rune::{MagnifyEvent, PointerButton};

use super::*;
use crate::draw::Tool;
use crate::hands;

const SHIFT: Mods = Mods::SHIFT;

impl Screen {
    /// A board with nothing on it, whose points are the window's.
    fn blank(size: (f32, f32)) -> Screen {
        hands::choose_right(true);
        crate::map::choose(true);
        let mut s = Screen::first(size);
        hands::remember();
        s.act(|s, tx| s.clear(tx));
        s.act(|s, _| {
            s.told = None;
            s.camera.set(1.0, [0.0; 2]);
        });
        s
    }

    /// Two cards next to each other, and one lower down.
    fn cards(size: (f32, f32)) -> Screen {
        let mut s = Screen::blank(size);
        s.act(|s, tx| {
            for (title, at) in [("One", [200.0, 200.0]), ("Two", [700.0, 220.0]), ("Three", [250.0, 480.0])] {
                s.board.add(|id| {
                    let mut item = Item::card(id, at);
                    item.set_title(title);
                    item
                });
            }
            s.changed(tx);
        });
        s
    }

    fn hold(&mut self, keys: Mods) {
        self.0.physical_input(rune::PhysicalInput::Modifiers(keys));
    }

    fn letter(&mut self, key: &str) {
        self.key(Key::Text(key.into()));
    }

    fn last(&self) -> &Item {
        self.items().last().expect("something on the board")
    }

    fn shift_click(&mut self, at: (f32, f32)) {
        self.0.pointer_move(at.0, at.1);
        self.hold(SHIFT);
        self.0.pointer_down(at.0, at.1);
        self.wait(FRAME);
        self.0.pointer_up(at.0, at.1);
        self.hold(Mods::NONE);
        self.wait(0.4);
    }

    fn click_at(&mut self, at: (f32, f32)) {
        self.0.pointer_move(at.0, at.1);
        self.0.pointer_down(at.0, at.1);
        self.wait(FRAME);
        self.0.pointer_up(at.0, at.1);
        self.wait(0.5);
    }

    fn joins(&self, item: &Item) -> [Option<Id>; 2] {
        let What::Arrow { from, to, .. } = &item.what else { panic!("no arrow: {item:?}") };
        [from.on, to.on]
    }

    fn picked(&self) -> Vec<String> {
        let mut all: Vec<String> = self.state().chosen().iter().map(|id| self.state().board.get(*id).unwrap().title().to_string()).collect();
        all.sort();
        all
    }
}

#[test]
fn a_box_drawn_around_things_picks_them_up_and_they_move_together() {
    let mut s = Screen::cards(LAPTOP);
    let before = s.state().camera.place();
    s.drag((150.0, 150.0), (400.0, 520.0));
    assert_eq!(s.picked(), ["One", "Three"]);
    assert_eq!(s.state().camera.place(), before);
    assert!(s.shows("in-hand") && s.shows("line-up-button") && s.shows("connect"));
    // One of them takes the other along, in one step.
    s.drag((300.0, 250.0), (60.0, -30.0));
    assert_eq!((s.titled("One").at, s.titled("Three").at, s.titled("Two").at), ([260.0, 170.0], [310.0, 450.0], [700.0, 220.0]));
    assert_eq!(s.picked(), ["One", "Three"]);
    s.ctrl('z', false);
    assert_eq!((s.titled("One").at, s.titled("Three").at), ([200.0, 200.0], [250.0, 480.0]));
    // Beside everything they are put down again.
    s.click_at((1100.0, 600.0));
    assert!(s.picked().is_empty() && !s.shows("in-hand"));
}

#[test]
fn shift_adds_one_and_takes_it_out_again() {
    let mut s = Screen::cards(LAPTOP);
    s.click_at((300.0, 250.0));
    s.shift_click((800.0, 280.0));
    assert_eq!(s.picked(), ["One", "Two"]);
    assert!(s.state().writing.is_none());
    s.shift_click((300.0, 250.0));
    assert_eq!(s.picked(), ["Two"]);
    // Shift and a box add to what there is.
    s.0.pointer_move(150.0, 440.0);
    s.hold(SHIFT);
    s.drag((150.0, 440.0), (400.0, 200.0));
    s.hold(Mods::NONE);
    assert_eq!(s.picked(), ["Three", "Two"]);
    s.ctrl('a', false);
    assert_eq!(s.picked(), ["One", "Three", "Two"]);
    s.key(Key::Delete);
    assert!(s.items().is_empty());
    s.click("told-undo");
    assert_eq!(s.items().len(), 3);
}

#[test]
fn the_keyboard_alone_picks_several_and_connects_them() {
    let mut s = Screen::cards(LAPTOP);
    let (one, two) = (s.id("One"), s.id("Two"));
    s.act(|_, tx| tx.focus(item_key(one), true));
    s.press_key(Key::Enter, SHIFT);
    s.key(Key::Right);
    assert_eq!(s.focus(), item_key(two));
    s.press_key(Key::Enter, SHIFT);
    assert_eq!(s.picked(), ["One", "Two"]);
    s.press_key(Key::Down, SHIFT);
    assert_eq!((s.titled("One").at, s.titled("Two").at), ([200.0, 220.0], [700.0, 240.0]));
    s.click("connect");
    assert_eq!(s.joins(s.last()), [Some(one), Some(two)]);
    assert_eq!(s.focus(), item_key(s.last().id));
}

#[test]
fn a_finger_picks_more_from_the_menu() {
    let mut s = Screen::cards(PHONE);
    s.act(|s, _| s.camera.set(0.5, [0.0; 2]));
    s.wait(0.3);
    let (one, two) = (s.middle("One"), (s.middle("Three").0, s.middle("Three").1));
    s.0.touch(1, TouchPhase::Started, one.0, one.1, s.1);
    s.wait(0.8);
    s.0.touch(1, TouchPhase::Ended, one.0, one.1, s.1);
    s.wait(0.5);
    s.0.click_by_role("menuitem", "Pick more things");
    s.wait(0.6);
    s.finger(two, (0.0, 0.0));
    assert_eq!(s.picked(), ["One", "Three"]);
    // Swiping still moves the board, unless it begins on one of them.
    s.finger(two, (40.0, 0.0));
    assert_eq!((s.titled("One").at, s.titled("Three").at), ([280.0, 200.0], [330.0, 480.0]));
    s.key(Key::Escape);
    assert!(s.picked().is_empty() && !s.state().adding);
}

#[test]
fn things_line_up_and_spread_out() {
    let mut s = Screen::cards(LAPTOP);
    s.ctrl('a', false);
    let pick = |s: &mut Screen, name: &str| {
        s.click("line-up-button");
        s.0.click_by_role("menuitem", name);
        s.wait(0.5);
    };
    let ats = |s: &Screen, k: usize| ["One", "Two", "Three"].map(|t| s.titled(t).at[k]);
    pick(&mut s, "Left edges");
    assert_eq!(ats(&s, 0), [200.0; 3]);
    s.ctrl('z', false);
    pick(&mut s, "Bottom edges");
    assert_eq!(ats(&s, 1), [480.0; 3]);
    pick(&mut s, "Spread sideways");
    assert_eq!(ats(&s, 0), [200.0, 700.0, 450.0]);
}

#[test]
fn an_arrow_holds_on_to_what_it_joins() {
    let mut s = Screen::cards(LAPTOP);
    let (one, two) = (s.id("One"), s.id("Two"));
    s.letter("a");
    assert_eq!(s.state().draw.tool, Tool::Arrow);
    s.drag((300.0, 260.0), (500.0, 20.0));
    assert_eq!(s.joins(s.last()), [Some(one), Some(two)]);
    let arrow = s.last().id;
    assert_eq!((s.state().draw.tool, s.state().picked), (Tool::Select, Some(arrow)));
    let end = |s: &Screen| *crate::drawn::line_of(s.state(), s.state().board.get(arrow).unwrap()).last().unwrap();
    assert_eq!(end(&s), [694.0, 288.0]);
    // It follows, and what moved is one step to undo.
    s.click_at((1100.0, 600.0));
    s.drag((800.0, 280.0), (100.0, 100.0));
    assert_eq!((s.titled("Two").at, end(&s)), ([800.0, 320.0], [794.0, 388.0]));
    // Without the card it stays where it was.
    s.key(Key::Delete);
    assert_eq!((s.joins(s.state().board.get(arrow).unwrap()), end(&s)), ([Some(one), None], [794.0, 388.0]));
    s.ctrl('z', false);
    assert_eq!(s.joins(s.state().board.get(arrow).unwrap()), [Some(one), Some(two)]);
}

#[test]
fn an_arrow_is_pressed_where_it_is_and_not_beside_it() {
    let mut s = Screen::cards(LAPTOP);
    s.letter("a");
    s.drag((300.0, 260.0), (500.0, 20.0));
    let arrow = s.last().id;
    let line = crate::drawn::line_of(s.state(), s.last());
    let [x, y] = line[line.len() / 2];
    s.click_at((1100.0, 600.0));
    assert_eq!(s.state().picked, None);
    s.click_at((x, y + 3.0));
    assert_eq!(s.state().picked, Some(arrow));
    s.click_at((x, y + 40.0));
    assert_eq!(s.state().picked, None);
    // Pressed twice it takes words.
    s.click_at((x, y));
    s.click_at((x, y));
    assert_eq!(s.focus(), "write-text");
    s.write("yes");
    s.key(Key::Enter);
    assert_eq!(s.state().board.get(arrow).unwrap().text(), Some("yes"));
    // One end goes to another thing.
    let three = s.id("Three");
    let ((ex, ey), (tx, ty)) = (s.0.find("to").unwrap(), s.middle("Three"));
    s.drag((ex, ey), (tx - ex, ty - ey));
    assert_eq!(s.joins(s.state().board.get(arrow).unwrap())[1], Some(three));
}

#[test]
fn arrows_are_pulled_out_of_a_thing() {
    let mut s = Screen::cards(LAPTOP);
    let (one, two) = (s.id("One"), s.id("Two"));
    s.click_at((300.0, 260.0));
    let from = s.0.find("pull-1").expect("a dot at the right");
    s.drag(from, (780.0 - from.0, 280.0 - from.1));
    assert_eq!(s.joins(s.last()), [Some(one), Some(two)]);
    assert_eq!((s.titled("One").at, s.items().len()), ([200.0, 200.0], 4));
}

#[test]
fn a_shape_is_as_large_as_it_was_drawn_and_takes_words() {
    let mut s = Screen::blank(LAPTOP);
    s.click("tool-Shape");
    s.click("form-Diamond");
    s.drag((300.0, 200.0), (240.0, 180.0));
    let id = s.last().id;
    assert_eq!((s.last().at, s.last().size), ([300.0, 200.0], [240.0, 180.0]));
    assert!(matches!(s.last().what, What::Shape { form: Form::Diamond, .. }));
    assert_eq!((s.state().draw.tool, s.state().picked), (Tool::Select, Some(id)));
    // Held it opens the menu, so the key counts when it comes up.
    s.key(Key::Enter);
    s.0.key_up(KeyEvent::from(Key::Enter));
    s.wait(0.3);
    s.write("Go?");
    s.key(Key::Escape);
    assert_eq!(s.last().text(), Some("Go?"));
    // One press makes one of the usual size, with the hand in its middle.
    s.letter("s");
    s.click_at((900.0, 400.0));
    assert_eq!((s.last().at, s.last().size), ([820.0, 320.0], [160.0, 160.0]));
    s.click("ink-button");
    s.0.click_by_role("menuitemradio", "Blue");
    s.wait(0.5);
    assert_eq!(s.last().what.ink(), Some(Ink::Blue));
    s.click("own-form-button");
    s.0.click_by_role("menuitemradio", "Circle");
    s.wait(0.5);
    assert!(matches!(s.last().what, What::Shape { form: Form::Circle, .. }));
}

#[test]
fn words_go_where_the_hand_pressed_and_know_how_tall_they_are() {
    let mut s = Screen::blank(LAPTOP);
    s.letter("t");
    s.click_at((400.0, 300.0));
    assert_eq!(s.focus(), "write-text");
    s.write("Plan");
    let one = s.last().clone();
    assert_eq!(one.at, [400.0, 284.0]);
    s.key(Key::Enter);
    s.write("for the week");
    s.key(Key::Escape);
    assert_eq!(s.last().text(), Some("Plan\nfor the week"));
    // Two lines now, and the file says so.
    assert_eq!(s.last().size[1], 64.0);
    s.click("size-button");
    s.0.click_by_role("menuitemradio", "Huge");
    s.wait(0.5);
    assert!(matches!(s.last().what, What::Words { big: Big::Huge, .. }));
    let id = s.last().id;
    assert_eq!(s.state().rect_of(s.last())[3], 160.0, "{:?}", s.state().tall.get(&id));
    // Without a word it isn't there.
    s.key(Key::Escape);
    s.letter("t");
    s.click_at((800.0, 500.0));
    s.key(Key::Escape);
    assert_eq!(s.items().len(), 1);
}

#[test]
fn a_frame_takes_along_what_lies_in_it() {
    let mut s = Screen::cards(LAPTOP);
    s.letter("f");
    s.drag((150.0, 150.0), (420.0, 480.0));
    assert_eq!(s.last().title(), "Frame 1");
    let frame = s.last().id;
    let name = s.0.find(&item_key(frame)).unwrap();
    s.click_at((1100.0, 600.0));
    // Its inside is free for the hand.
    s.click_at((170.0, 400.0));
    assert_eq!(s.state().picked, None);
    s.drag(name, (30.0, 40.0));
    assert_eq!((s.titled("One").at, s.titled("Three").at, s.titled("Two").at), ([230.0, 240.0], [280.0, 520.0], [700.0, 220.0]));
    assert_eq!(s.state().board.get(frame).unwrap().at, [180.0, 190.0]);
    // A copy has copies of them.
    s.ctrl('d', false);
    assert_eq!(s.items().len(), 7);
    // Removed alone, they stay.
    s.key(Key::Delete);
    assert_eq!(s.items().len(), 6);
}

#[test]
fn a_pen_draws_until_it_is_put_away_and_an_eraser_takes_whole_lines() {
    let mut s = Screen::blank(LAPTOP);
    s.letter("p");
    s.click("wide-8");
    s.click("ink-Red");
    s.drag((300.0, 200.0), (200.0, 60.0));
    s.drag((300.0, 400.0), (200.0, 60.0));
    assert_eq!((s.items().len(), s.state().draw.tool), (2, Tool::Pen));
    assert!(matches!(s.last().what, What::Stroke { wide: 8, marker: false, ink: Ink::Red, .. }));
    s.click("kind-Marker");
    s.drag((300.0, 500.0), (200.0, 0.0));
    assert!(matches!(s.last().what, What::Stroke { wide: 24, marker: true, ink: Ink::Amber, .. }));
    s.letter("e");
    // One sweep, one step.
    s.drag((400.0, 180.0), (0.0, 270.0));
    assert_eq!(s.items().len(), 1);
    s.ctrl('z', false);
    assert_eq!(s.items().len(), 3);
    s.key(Key::Escape);
    assert_eq!(s.state().draw.tool, Tool::Select);
    // A line is picked up on the line, moved and coloured.
    let id = s.items()[0].id;
    s.drag((400.0, 230.0), (0.0, 50.0));
    let at = |s: &Screen| s.state().board.get(id).unwrap().at;
    assert_eq!((s.state().picked, at(&s)), (Some(id), [300.0, 250.0]));
    s.key(Key::Delete);
    assert_eq!(s.items().len(), 2);
}

#[test]
fn two_fingers_zoom_while_a_pen_is_in_the_hand() {
    let mut s = Screen::blank(PHONE);
    s.click("draw");
    s.click("tool-Pen");
    let zoom = s.state().camera.zoom.get();
    s.0.magnify_event(MagnifyEvent::new(0.3).at(180.0, 300.0));
    s.wait(0.4);
    assert!(s.state().camera.zoom.get() > zoom && s.items().is_empty());
    s.finger((100.0, 300.0), (120.0, 60.0));
    assert_eq!(s.items().len(), 1);
    // The bar has what is needed, and goes away again.
    for key in ["undo", "tool-Eraser", "pen-ink-button", "tools-close"] {
        assert!(s.shows(key), "{key}");
    }
    s.click("tools-close");
    assert!(s.shows("add-button") && !s.shows("tool-Pen"));
    assert_eq!(s.state().draw.tool, Tool::Select);
}

#[test]
fn a_locked_thing_stays_until_it_is_unlocked() {
    let mut s = Screen::cards(LAPTOP);
    let (one, at) = (s.id("One"), s.titled("One").at);
    s.click_at((300.0, 260.0));
    s.act(|s, tx| s.lock(true, tx));
    assert!(s.shows("unlock") && !s.shows("remove") && !s.shows("write"));
    s.drag((300.0, 260.0), (100.0, 100.0));
    s.act(move |s, _| s.pick(one));
    s.key(Key::Delete);
    s.press_key(Key::Down, SHIFT);
    s.click_at((300.0, 260.0));
    assert!(s.state().writing.is_none());
    assert_eq!(s.titled("One").at, at);
    s.ctrl('a', false);
    assert_eq!(s.picked(), ["Three", "Two"]);
    s.click_at((300.0, 260.0));
    s.click("unlock");
    s.drag((300.0, 260.0), (100.0, 100.0));
    assert_eq!(s.titled("One").at, [300.0, 300.0]);
}

#[test]
fn the_other_buttons_still_move_the_board_with_a_tool_in_hand() {
    let mut s = Screen::blank(LAPTOP);
    for tool in ["p", "a", "s", "e"] {
        s.letter(tool);
        let pan = s.state().camera.pan.get();
        s.0.pointer_move(600.0, 400.0);
        s.0.button_down(600.0, 400.0, PointerButton::Middle);
        s.wait(FRAME);
        s.0.pointer_move(660.0, 430.0);
        s.wait(FRAME);
        s.0.button_up(660.0, 430.0, PointerButton::Middle);
        s.wait(0.3);
        assert_eq!(s.state().camera.pan.get(), [pan[0] + 60.0, pan[1] + 30.0], "{tool}");
        assert!(s.items().is_empty(), "{tool}");
    }
}

#[test]
fn enter_puts_a_drawn_thing_in_the_middle() {
    let mut s = Screen::blank(LAPTOP);
    for (key, n) in [("s", 1), ("f", 2)] {
        s.letter(key);
        s.key(Key::Enter);
        assert_eq!((s.items().len(), s.state().draw.tool), (n, Tool::Select), "{key}");
        assert_eq!(s.focus(), item_key(s.last().id));
        s.key(Key::Escape);
    }
    s.letter("t");
    s.key(Key::Enter);
    s.write("Typed");
    s.key(Key::Escape);
    assert_eq!(s.last().text(), Some("Typed"));
}

#[test]
fn the_small_map_takes_you_there() {
    let mut s = Screen::cards(LAPTOP);
    let [w, h] = crate::map::SIZE;
    let (x, y) = s.0.find("map").expect("the map");
    s.click_at((x - w / 2.0 + 12.0, y - h / 2.0 + 12.0));
    let [mx, my] = s.state().camera.middle();
    assert!(mx < 420.0 && my < 330.0, "{mx} {my}");
    s.act(|s, tx| s.show_settings(true, tx));
    assert!(!s.shows("map"));
    s.act(|_, _| crate::map::choose(false));
    s.key(Key::Escape);
    assert!(!s.shows("map"));
    assert!(!Screen::cards(PHONE).shows("map"));
}

#[test]
fn a_running_timer_and_the_bar_of_what_is_shown_leave_each_other_alone() {
    let mut s = Screen::blank(LAPTOP);
    s.act(|s, tx| {
        let timer = s.board.add(|id| Item::timer(id, [200.0, 200.0]));
        s.board.add(|id| Item::frame(id, [100.0, 100.0]));
        s.changed(tx);
        s.start_timer(timer, tx);
        s.present(None, tx);
    });
    let id = s.items()[0].id;
    let before = s.state().clocks[&id].digits.get().to_string();
    s.wait(5.0);
    assert!(!s.state().show.as_ref().unwrap().bar);
    assert_ne!(s.state().clocks[&id].digits.get().to_string(), before);
}

#[test]
fn frames_are_presented_one_after_the_other() {
    let mut s = Screen::cards(LAPTOP);
    s.act(|s, tx| s.present(None, tx));
    assert!(s.state().show.is_none() && s.state().told.as_ref().unwrap().words.contains("frame"));
    for from in [(150.0, 150.0), (650.0, 150.0)] {
        s.letter("f");
        s.drag(from, (400.0, 250.0));
    }
    let place = s.state().camera.place();
    s.click("present-all");
    let at = |s: &Screen| s.state().show.as_ref().map(|show| show.at);
    assert_eq!(at(&s), Some(0));
    assert!(!s.shows("toolbar") && !s.shows("tools") && s.shows("stage"));
    // As large as the window lets it be: 400 by 250 in 1280 by 800.
    assert!((s.state().camera.zoom.get() - 3.0).abs() < 0.01, "{}", s.state().camera.zoom.get());
    s.key(Key::Right);
    assert_eq!(at(&s), Some(1));
    s.key(Key::Right);
    s.letter("c");
    assert_eq!((at(&s), s.items().len()), (Some(1), 5));
    s.key(Key::Home);
    s.click_at((640.0, 300.0));
    assert_eq!(at(&s), Some(1));
    s.finger((400.0, 300.0), (200.0, 0.0));
    assert_eq!(at(&s), Some(0));
    s.key(Key::Escape);
    s.wait(0.5);
    assert_eq!((at(&s), s.state().camera.place()), (None, place));
    assert!(s.shows("toolbar"));
}

#[test]
fn a_line_drawn_from_afar_or_close_by_is_where_the_hand_was() {
    for zoom in [0.4, 1.0, 2.5] {
        let mut s = Screen::blank(LAPTOP);
        s.act(move |s, _| s.camera.set(zoom, [130.0, 90.0]));
        s.letter("p");
        s.drag((300.0, 200.0), (180.0, 90.0));
        let line = s.last().drawn_line();
        let on_screen = |p: [f32; 2]| [p[0] * zoom + 130.0, p[1] * zoom + 90.0];
        for (got, want) in [(on_screen(line[0]), [300.0, 200.0]), (on_screen(*line.last().unwrap()), [480.0, 290.0])] {
            assert!((got[0] - want[0]).abs() < 1.0 && (got[1] - want[1]).abs() < 1.0, "{zoom}: {got:?} {want:?}");
        }
    }
}

#[test]
fn what_is_drawn_is_there_again_and_reads_itself_out() {
    let mut s = Screen::cards(LAPTOP);
    s.letter("a");
    s.drag((300.0, 260.0), (500.0, 20.0));
    s.letter("m");
    s.drag((300.0, 640.0), (200.0, 0.0));
    s.wait(1.0);
    let s = Screen::again(LAPTOP);
    assert_eq!(s.items().len(), 5);
    let labels: Vec<String> = s.0.elements().into_iter().filter_map(|e| e.label).collect();
    for want in ["Arrow", "Marker line"] {
        assert!(labels.iter().any(|l| l.starts_with(want)), "{want}: {labels:?}");
    }
    assert!(matches!(s.items()[3].what, What::Arrow { bend: Bend::Curve, .. }));
}

#[test]
fn a_line_is_dark_only_where_most_of_it_lies_on_paper() {
    let mut s = Screen::cards(LAPTOP);
    s.letter("p");
    s.drag((210.0, 300.0), (200.0, 0.0));
    s.drag((100.0, 270.0), (700.0, 0.0));
    let [.., on_a_card, across] = s.items() else { panic!() };
    let color = |i: &Item| crate::drawn::color_of(s.state(), i).luminance();
    assert!(color(on_a_card) < 0.2 && color(across) > 0.6, "{} {}", color(on_a_card), color(across));
}
