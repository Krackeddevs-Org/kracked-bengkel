//! The real screen, driven without a browser: presses, drags, typing, saving and opening again.

use bengkel_model::{Desk, Id, Item, SHELF, Task, Trouble, read, write};
use rune::web::{WebStorageError, storage};
use rune::{Env, Key, KeyEvent, Mods, Runtime, TouchPhase, Tx};

use crate::device::pretend::{ADDRESS, FILES, NOW};
use crate::state::{Part, State, in_turn, item_key};

mod drawing;
mod hands;
mod looks;
mod pages;
mod pictures;
mod tables;
mod widgets;

const LAPTOP: (f32, f32) = (1280.0, 800.0);
const PHONE: (f32, f32) = (360.0, 740.0);
const FRAME: f64 = 1.0 / 60.0;

/// The app, and how long it has been open.
struct Screen(Runtime<State>, f64);

impl Screen {
    /// A browser that never saw the app before.
    fn first(size: (f32, f32)) -> Screen {
        storage::enable_memory_store(true);
        storage::clear_memory_store();
        Screen::again(size)
    }

    /// The same browser, opening the app again.
    fn again(size: (f32, f32)) -> Screen {
        let mut screen = Screen(crate::app().headless_runtime(size, Env::default()), 0.0);
        screen.wait(0.5);
        screen
    }

    fn wait(&mut self, seconds: f64) {
        for _ in 0..(seconds / FRAME).ceil() as usize {
            NOW.set(NOW.get() + 1000.0 * FRAME);
            self.0.frame(FRAME);
            self.1 += FRAME;
        }
    }

    fn click(&mut self, key: &str) {
        assert!(self.shows(key), "{key} is not there");
        self.0.click(key);
        self.wait(0.5);
    }

    fn shows(&self, key: &str) -> bool {
        self.0.find(key).is_some()
    }

    fn press_key(&mut self, key: Key, mods: Mods) {
        self.0.key(KeyEvent { key, mods });
        self.wait(0.5);
    }

    fn key(&mut self, key: Key) {
        self.press_key(key, Mods::default());
    }

    fn ctrl(&mut self, letter: char, shift: bool) {
        let mods = Mods { ctrl: true, cmd: true, shift, ..Mods::default() };
        self.press_key(Key::Command(letter), mods);
    }

    fn write(&mut self, words: &str) {
        for letter in words.chars() {
            self.0.key(KeyEvent::from(Key::Text(letter.to_string())));
            self.0.frame(FRAME);
        }
        self.wait(0.1);
    }

    fn drag(&mut self, from: (f32, f32), by: (f32, f32)) {
        self.0.pointer_move(from.0, from.1);
        self.0.pointer_down(from.0, from.1);
        self.wait(FRAME);
        for i in 1..=6 {
            let part = i as f32 / 6.0;
            self.0.pointer_move(from.0 + by.0 * part, from.1 + by.1 * part);
            self.wait(FRAME);
        }
        self.0.pointer_up(from.0 + by.0, from.1 + by.1);
        self.wait(0.3);
    }

    fn finger(&mut self, from: (f32, f32), by: (f32, f32)) {
        self.0.touch(1, TouchPhase::Started, from.0, from.1, self.1);
        self.wait(FRAME);
        for i in 1..=6 {
            let part = i as f32 / 6.0;
            self.0.touch(1, TouchPhase::Moved, from.0 + by.0 * part, from.1 + by.1 * part, self.1);
            self.wait(FRAME);
        }
        self.0.touch(1, TouchPhase::Ended, from.0 + by.0, from.1 + by.1, self.1);
        self.wait(0.6);
    }

    fn state(&self) -> &State {
        &self.0.state
    }

    fn items(&self) -> &[std::rc::Rc<Item>] {
        &self.state().board.desk().items
    }

    fn titled(&self, title: &str) -> &Item {
        self.items().iter().find(|i| i.title() == title).unwrap_or_else(|| panic!("no “{title}”"))
    }

    fn titled_with(&self, words: &str) -> Option<&Item> {
        self.items().iter().find(|i| i.title().contains(words)).map(|i| &**i)
    }

    fn id(&self, title: &str) -> Id {
        self.titled(title).id
    }

    fn middle(&self, title: &str) -> (f32, f32) {
        self.0.find(&item_key(self.id(title))).expect("on screen")
    }

    fn focus(&self) -> String {
        self.0.elements().into_iter().find(|e| e.focused).and_then(|e| e.key).unwrap_or_default()
    }

    fn act(&mut self, f: impl FnOnce(&mut State, &mut Tx)) {
        self.0.update(f);
        self.wait(0.5);
    }
}

fn kept() -> Option<Desk> {
    storage::get(SHELF).unwrap().map(|text| read(&text).unwrap())
}

#[test]
fn a_first_visit_shows_the_starter_and_saves_nothing() {
    let s = Screen::first(LAPTOP);
    assert_eq!(s.items().len(), 4);
    assert_eq!(kept(), None);
    // On a laptop all of it is in view, between the bars.
    for item in s.items() {
        let (x, y) = s.0.find(&item_key(item.id)).unwrap();
        assert!((0.0..1280.0).contains(&x) && (76.0..716.0).contains(&y), "{x} {y}");
    }
}

#[test]
fn one_press_picks_up_and_a_second_one_writes() {
    let mut s = Screen::first(LAPTOP);
    let id = s.id("Plan the week");
    s.click(&item_key(id));
    assert_eq!(s.state().picked, Some(id));
    assert!(s.shows("in-hand") && s.state().writing.is_none());
    s.click(&item_key(id));
    assert_eq!(s.focus(), "write-text");
    s.write(" Ask Mei.");
    assert_eq!(s.titled("Plan the week").text(), Some("What has to be done by Friday? Ask Mei."));
    s.key(Key::Escape);
    assert!(s.state().writing.is_none() && s.state().picked == Some(id));
    assert_eq!(s.focus(), item_key(id));
    s.key(Key::Escape);
    assert!(s.state().picked.is_none() && !s.shows("in-hand"));
}

#[test]
fn what_is_written_is_there_when_the_app_opens_again() {
    let mut s = Screen::first(LAPTOP);
    s.key(Key::Text("n".into()));
    assert_eq!(s.focus(), "write-title");
    s.write("Meetup");
    s.key(Key::Enter);
    assert_eq!(s.focus(), "write-text");
    s.write("Food first.");
    s.key(Key::Enter);
    s.write("Then talks.");
    s.wait(0.5);
    let s = Screen::again(LAPTOP);
    assert_eq!(s.items().len(), 5);
    assert_eq!(s.titled("Meetup").text(), Some("Food first.\nThen talks."));
}

#[test]
fn a_page_that_closes_mid_word_still_saves() {
    let mut s = Screen::first(LAPTOP);
    let id = s.id("A new idea");
    s.act(|s, tx| s.write(id, Some(Part::Title), tx));
    s.0.key(KeyEvent::from(Key::Text("s!".into())));
    s.0.frame(FRAME);
    assert_eq!(kept(), None);
    s.0.update(|s, tx| s.save(tx));
    assert!(kept().unwrap().items.iter().any(|i| i.title() == "A new ideas!"));
}

#[test]
fn new_things_and_copies_cover_nothing() {
    let mut s = Screen::first(PHONE);
    for key in ["c", "n", "k"] {
        s.key(Key::Text(key.into()));
        s.write(key);
        s.key(Key::Escape);
        s.wait(0.5);
        // Wherever that is, it is brought into view.
        let (x, y) = s.middle(key);
        assert!((0.0..360.0).contains(&x) && (76.0..656.0).contains(&y), "{key}: {x} {y}");
    }
    let id = s.id("n");
    s.act(|s, tx| s.copy(id, tx));
    let items = s.items();
    assert_eq!(items.len(), 8);
    for (n, a) in items.iter().enumerate() {
        for b in &items[n + 1..] {
            let ([ax, ay, aw, ah], [bx, by, bw, bh]) = (a.rect(), b.rect());
            assert!(ax + aw < bx || bx + bw < ax || ay + ah < by || by + bh < ay, "{a:?} {b:?}");
        }
    }
}

#[test]
fn a_new_card_left_empty_goes_away() {
    let mut s = Screen::first(LAPTOP);
    s.click("add-button");
    assert!(s.0.find_by_role("menuitem", "Task list").is_ok());
    s.0.click_by_role("menuitem", "Card");
    s.wait(0.5);
    assert_eq!((s.items().len(), s.focus().as_str()), (5, "write-title"));
    s.key(Key::Escape);
    assert_eq!(s.items().len(), 4);
    assert!(s.state().writing.is_none());
}

#[test]
fn tasks_are_ticked_on_the_board_and_added_one_after_another() {
    let mut s = Screen::first(LAPTOP);
    let list = s.id("Try these");
    let first = s.titled("Try these").tasks()[0].id;
    s.click(&format!("task-{first}"));
    assert!(s.titled("Try these").tasks()[0].done);
    // Ticking neither picks the list up nor opens it.
    assert!(s.state().picked.is_none());
    s.click("add-task");
    assert_eq!(s.focus(), "write-new-task");
    for words in ["Bread", "Milk"] {
        s.write(words);
        s.key(Key::Enter);
        assert_eq!(s.focus(), "write-new-task");
    }
    // The last one was never added with Enter, and still counts.
    s.write("Eggs");
    s.click("done");
    let words: Vec<_> = s.titled("Try these").tasks()[3..].iter().map(|t| t.text.as_str()).collect();
    assert_eq!(words, ["Bread", "Milk", "Eggs"]);
    s.act(|s, tx| s.write(list, None, tx));
    let milk = s.titled("Try these").tasks()[4].id;
    s.click(&format!("remove-{milk}"));
    assert_eq!(s.titled("Try these").tasks().len(), 5);
    s.click("told-undo");
    assert_eq!(s.titled("Try these").tasks()[4].text, "Milk");
}

#[test]
fn a_mouse_drags_anything_and_undo_puts_it_back() {
    let mut s = Screen::first(LAPTOP);
    let (was, zoom) = (s.titled("A new idea").at, s.state().camera.zoom.get());
    let from = s.middle("A new idea");
    s.drag(from, (120.0, 60.0));
    let now = s.titled("A new idea").at;
    assert!((now[0] - was[0] - 120.0 / zoom).abs() < 2.0 && (now[1] - was[1] - 60.0 / zoom).abs() < 2.0, "{was:?} {now:?}");
    s.ctrl('z', false);
    assert_eq!(s.titled("A new idea").at, was);
    s.ctrl('z', true);
    assert_eq!(s.titled("A new idea").at, now);
}

#[test]
fn a_finger_moves_the_board_until_a_thing_is_picked_up() {
    let mut s = Screen::first(PHONE);
    let title = "Welcome to your board";
    let (was, pan) = (s.titled(title).at, s.state().camera.pan.get());
    let from = s.middle(title);
    s.finger(from, (0.0, -120.0));
    assert_eq!(s.titled(title).at, was);
    assert!((s.state().camera.pan.get()[1] - pan[1] + 120.0).abs() < 25.0);
    let at = s.middle(title);
    s.finger(at, (0.0, 0.0));
    assert_eq!(s.state().picked, Some(s.id(title)));
    s.finger(at, (0.0, 100.0));
    assert!(s.titled(title).at[1] - was[1] > 60.0, "{:?}", s.titled(title).at);
}

#[test]
fn a_press_beside_everything_ends_writing_and_then_lets_go() {
    let mut s = Screen::first(LAPTOP);
    s.key(Key::Text("0".into()));
    let id = s.id("A new idea");
    s.act(|s, tx| s.write(id, None, tx));
    for (writing, picked) in [(false, true), (false, false)] {
        s.0.pointer_move(30.0, 640.0);
        s.0.pointer_down(30.0, 640.0);
        s.wait(FRAME);
        s.0.pointer_up(30.0, 640.0);
        s.wait(0.4);
        assert_eq!((s.state().writing.is_some(), s.state().picked.is_some()), (writing, picked));
    }
}

#[test]
fn what_is_removed_can_come_back() {
    let mut s = Screen::first(LAPTOP);
    let id = s.id("A new idea");
    s.click(&item_key(id));
    s.click("remove");
    assert_eq!(s.items().len(), 3);
    assert!(s.shows("told"));
    // The keyboard goes on from something that is still there.
    assert!(s.items().iter().any(|i| item_key(i.id) == s.focus()), "{}", s.focus());
    s.click("told-undo");
    assert_eq!(s.id("A new idea"), id);
    assert!(!s.shows("told"));
}

#[test]
fn words_about_what_happened_go_away_by_themselves() {
    let mut s = Screen::first(LAPTOP);
    s.act(|s, tx| s.clear(tx));
    assert!(s.items().is_empty() && s.shows("told") && s.shows("empty"));
    s.wait(8.0);
    assert!(!s.shows("told"));
    s.wait(0.5);
    assert!(Screen::again(LAPTOP).items().is_empty());
}

#[test]
fn the_keyboard_reaches_everything() {
    let mut s = Screen::first(LAPTOP);
    let first = s.items()[0].id;
    s.act(|_, tx| tx.focus(item_key(first), true));
    s.key(Key::Right);
    assert_eq!(s.focus(), item_key(s.id("Try these")));
    let mut seen = std::collections::HashSet::new();
    for _ in 0..4 {
        s.key(Key::PageDown);
        seen.insert(s.focus());
    }
    assert_eq!(seen.len(), 4);
    let id = s.state().current.unwrap();
    let was = s.state().board.get(id).unwrap().clone();
    s.press_key(Key::Right, Mods { shift: true, ..Mods::default() });
    s.press_key(Key::Down, Mods { alt: true, ..Mods::default() });
    let now = s.state().board.get(id).unwrap();
    assert_eq!((now.at[0] - was.at[0], now.size[1] - was.size[1]), (20.0, 20.0));
    s.ctrl('d', false);
    assert_eq!(s.items().len(), 5);
    s.key(Key::Delete);
    assert_eq!(s.items().len(), 4);
}

#[test]
fn letters_typed_into_a_field_are_no_shortcuts() {
    let mut s = Screen::first(LAPTOP);
    s.key(Key::Text("c".into()));
    s.write("cnt 01+-");
    assert_eq!(s.items().len(), 5);
    assert_eq!(s.titled("cnt 01+-").text(), Some(""));
}

#[test]
fn another_window_changes_what_is_shown_here() {
    let mut s = Screen::first(LAPTOP);
    let id = s.id("A new idea");
    s.act(|s, tx| s.write(id, Some(Part::Title), tx));
    s.write("s");
    s.wait(0.5);
    let mut theirs = kept().unwrap();
    for item in &mut theirs.items {
        let item = std::rc::Rc::make_mut(item);
        if item.id == id {
            item.set_text("From the other window");
        }
    }
    storage::set(SHELF, &write(&theirs)).unwrap();
    s.act(|s, tx| s.heard(tx));
    assert_eq!(s.state().writing.as_ref().unwrap().edit(Part::Text).unwrap().text, "From the other window");
    // Writing goes on where it was.
    assert_eq!(s.focus(), "write-title");
    s.write("!");
    s.wait(0.5);
    let both = kept().unwrap();
    let item = both.get(id).unwrap();
    assert_eq!((item.title(), item.text()), ("A new ideas!", Some("From the other window")));
}

#[test]
fn a_browser_without_room_says_so_and_saves_once_there_is_some() {
    let mut s = Screen::first(LAPTOP);
    storage::set_memory_error(Some(WebStorageError::QuotaExceeded(String::new())));
    s.key(Key::Text("c".into()));
    s.write("Too much");
    s.wait(0.6);
    assert_eq!(s.state().trouble, Some(Trouble::Full));
    assert!(s.shows("trouble") && s.shows("trouble-help"));
    storage::set_memory_error(None);
    s.write("!");
    s.wait(0.6);
    assert!(s.state().trouble.is_none() && !s.shows("trouble"));
    assert!(kept().unwrap().items.iter().any(|i| i.title() == "Too much!"));
}

#[test]
fn an_unreadable_board_is_kept_and_a_newer_one_is_left_alone() {
    Screen::first(LAPTOP);
    storage::set(SHELF, "{\"format\":\"kracked-bengkel.board/1\",\"items\":[{").unwrap();
    let s = Screen::again(LAPTOP);
    assert!(s.shows("told"));
    assert_eq!(s.state().keeper.unreadable().len(), 1);

    let newer = "{\"format\":\"kracked-bengkel.board/7\"}";
    storage::set(SHELF, newer).unwrap();
    let mut s = Screen::again(LAPTOP);
    assert_eq!(s.state().trouble, Some(Trouble::Newer));
    s.key(Key::Text("c".into()));
    s.write("Mine");
    s.wait(0.6);
    assert_eq!(storage::get(SHELF).unwrap().as_deref(), Some(newer));
}

#[test]
fn a_file_replaces_the_board_and_undo_brings_it_back() {
    let mut s = Screen::first(LAPTOP);
    let mut other = Desk::default();
    let mut ids = bengkel_model::Ids::new(77);
    let mut card = Item::card(ids.next(), [5000.0, 5000.0]);
    card.set_title("From a file");
    other.items.push(card.into());
    s.act(|s, tx| s.open_file(&write(&other), tx));
    assert_eq!(s.items().len(), 1);
    // It is brought into view.
    let (x, y) = s.middle("From a file");
    assert!((0.0..1280.0).contains(&x) && (0.0..800.0).contains(&y));
    s.click("told-undo");
    assert_eq!(s.items().len(), 4);
    for (text, about) in [
        ("hello", "isn’t"),
        ("{\"format\":\"bengkel.workspace/4\"}", "damaged"),
        ("{\"format\":\"kracked-bengkel.board/9\"}", "newer"),
    ] {
        s.act(|s, tx| s.open_file(text, tx));
        assert_eq!(s.items().len(), 4);
        assert!(s.state().told.as_ref().unwrap().words.contains(about));
    }
}

#[test]
fn writing_on_a_phone_stays_above_its_keyboard() {
    let mut s = Screen::first(PHONE);
    for title in ["Plan the week", "Try these", "Welcome to your board"] {
        let id = s.id(title);
        s.act(|s, tx| s.write(id, None, tx));
        let (x, y) = s.0.find("write-title").unwrap();
        assert!((12.0..348.0).contains(&x) && (76.0..180.0).contains(&y), "{title}: {x} {y}");
        s.act(|s, tx| { s.put_down(tx); });
    }
}

/// The keyboard of a phone comes or goes: the window gets another height.
fn keyboard(s: &mut Screen, height: f32) {
    s.0.set_viewport((PHONE.0, height), 1.0);
    s.wait(0.8);
}

fn seen(s: &Screen, key: &str) -> [f32; 4] {
    let all = s.0.elements();
    all.iter().find(|e| !e.exiting && e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("{key} is not there")).rect
}

#[test]
fn done_stays_above_the_keyboard_of_a_phone() {
    // What small and large phones leave above their keyboards, also inside another page, and in full screen.
    for height in [220.0, 300.0, 371.0, 471.0, 530.0] {
        let mut s = Screen::first(PHONE);
        for title in ["Plan the week", "Try these", "Welcome to your board"] {
            let id = s.id(title);
            s.act(|s, tx| s.write(id, None, tx));
            assert!(s.shows("toolbar") && s.shows("brand"), "room for everything without a keyboard");
            keyboard(&mut s, height);
            assert!(!s.shows("toolbar") && !s.shows("brand"), "nothing lies over it at {height}");
            // A list needs a little more: its title, a task, the field for a new one and the last row.
            let height = if title == "Try these" { height.max(268.0) } else { height };
            for key in ["write-title", "done", "undo"] {
                let [x, y, w, h] = seen(&s, key);
                let fits = x >= 0.0 && x + w <= PHONE.0 && y >= 0.0 && y + h <= height;
                assert!(fits, "{title} at {height}: {key} from {y} to {}", y + h);
            }
            s.click("done");
            assert!(s.state().writing.is_none() && s.shows("toolbar") && s.shows("brand"));
            let [_, y, _, _] = seen(&s, &item_key(id));
            assert!(y >= 76.0, "{title} at {height}: the bar above lies on it, at {y}");
            keyboard(&mut s, PHONE.1);
        }
    }
}

#[test]
fn labels_are_there_where_they_fit_and_come_back_with_the_room() {
    let mut s = Screen::first(PHONE);
    let id = s.id("Plan the week");
    s.act(|s, tx| s.write(id, None, tx));
    for (height, there) in [(371.0, true), (306.0, true), (294.0, false), (740.0, true)] {
        keyboard(&mut s, height);
        assert_eq!(s.shows("label-Doing"), there, "at {height}");
        if there {
            let [_, y, _, h] = seen(&s, "label-Doing");
            assert!(y + h <= height, "at {height}: {y} {h}");
        }
    }
    keyboard(&mut s, 371.0);
    s.click("label-Doing");
    assert!(matches!(&s.titled("Plan the week").what, bengkel_model::What::Card { label, .. } if label == "Doing"));
}

#[test]
fn writing_goes_on_while_the_keyboard_comes_and_undo_is_in_reach() {
    let mut s = Screen::first(PHONE);
    let id = s.id("Plan the week");
    s.act(|s, tx| s.write(id, Some(Part::Title), tx));
    keyboard(&mut s, 371.0);
    assert_eq!(s.focus(), "write-title");
    s.write(" zebra");
    assert!(s.titled_with("zebra").is_some());
    s.click("undo");
    assert!(s.titled_with("zebra").is_none() && s.state().writing.is_some());
}

#[test]
fn a_long_note_scrolls_inside_its_frame() {
    let mut s = Screen::first(PHONE);
    let id = s.id("Welcome to your board");
    let long = (1..=40).map(|n| format!("Line {n}")).collect::<Vec<_>>().join("\n");
    s.act(|s, _| { s.board.update(id, None, |i| i.set_text(&long)); });
    s.act(|s, tx| s.write(id, Some(Part::Text), tx));
    let end_in_sight = |s: &Screen| {
        let ([_, y, _, h], [_, text, _, tall]) = (seen(s, "write-words"), seen(s, "write-text"));
        assert!((y + h - (text + tall)).abs() < 16.0, "the frame ends at {}, the text at {}", y + h, text + tall);
    };
    end_in_sight(&s);
    keyboard(&mut s, 371.0);
    assert_eq!(s.focus(), "write-text");
    // In a browser Rune shows the end at once; without one it does with the next letter.
    s.write(" and more");
    end_in_sight(&s);
    let ([_, y, _, h], [_, foot, _, _]) = (seen(&s, "write-words"), seen(&s, "done"));
    assert!(y >= 0.0 && y + h <= foot && h >= 100.0, "the frame goes from {y} to {}, Done starts at {foot}", y + h);
    let [_, text, _, tall] = seen(&s, "write-text");
    assert!(tall > 900.0 && text < y, "the text is {tall} tall and starts at {text}: it moved up to show its end");
}

#[test]
fn a_press_anywhere_in_an_empty_text_writes_there() {
    let mut s = Screen::first(PHONE);
    let id = s.id("Plan the week");
    s.act(|s, _| { s.board.update(id, None, |i| i.set_text("")); });
    s.act(|s, tx| s.write(id, Some(Part::Title), tx));
    let ([x, y, w, h], [_, _, _, field]) = (seen(&s, "write-words"), seen(&s, "write-text"));
    assert!((h - field).abs() < 3.0, "{h} and {field}");
    s.finger((x + w / 2.0, y + h - 8.0), (0.0, 0.0));
    assert_eq!(s.focus(), "write-text");
}

#[test]
fn a_tall_note_opens_no_taller_than_the_phone() {
    let mut s = Screen::first(PHONE);
    let id = s.id("Welcome to your board");
    s.act(|s, _| { s.board.update(id, None, |i| i.size = [300.0, 1200.0]); });
    s.act(|s, tx| s.write(id, None, tx));
    let ([_, y, _, h], [_, bar, _, _]) = (seen(&s, "done"), seen(&s, "toolbar"));
    assert!(y + h <= bar, "Done ends at {}, the bar starts at {bar}", y + h);
    s.click("done");
    assert_eq!(s.titled("Welcome to your board").size, [300.0, 1200.0], "its own size stays");
}

#[test]
fn a_laptop_keeps_its_bars_while_someone_writes() {
    let mut s = Screen::first(LAPTOP);
    let id = s.id("Plan the week");
    s.act(|s, tx| s.write(id, None, tx));
    assert!(s.shows("toolbar") && s.shows("brand") && s.shows("label-Doing"));
    assert_eq!(seen(&s, "undo")[1], seen(&s, "show-all")[1], "undo is in the bar, once");
}

#[test]
fn a_full_board_only_draws_what_is_near() {
    let mut s = Screen::first(LAPTOP);
    s.act(|s, _| {
        s.board.change(None, |desk, ids| {
            for i in 0..600 {
                let at = [(i % 30) as f32 * 268.0, (i / 30) as f32 * 164.0];
                let mut card = Item::card(ids.next(), at);
                card.set_title(&format!("Card {i}"));
                desk.items.push(card.into());
            }
            let mut long = Item::list(ids.next(), [-400.0, 0.0]);
            long.tasks_mut().unwrap().extend((0..40).map(|i| Task {
                id: ids.next(), text: format!("Task {i}"), done: false,
            }));
            desk.items.push(long.into());
        });
    });
    let drawn = s.items().iter().filter(|i| s.shows(&item_key(i.id))).count();
    assert!((10..120).contains(&drawn), "{drawn}");
    let desk = s.state().board.desk();
    let mut at = desk.items[0].id;
    let mut seen = std::collections::HashSet::new();
    while seen.insert(at) {
        at = in_turn(desk, at, 1);
    }
    assert_eq!(seen.len(), desk.items.len());
}
