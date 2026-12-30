use bengkel_model::{FileId, ROOM, What};

use super::*;
use crate::camera::Place;
use crate::device::Files;
use crate::device::pretend::WANTED;
use crate::pictures::Is;

fn name(n: u8) -> FileId {
    format!("{n:02x}").repeat(32).parse().unwrap()
}

fn wanted() -> Vec<Files> {
    WANTED.with_borrow_mut(std::mem::take)
}

/// The pixels asked for since the last look.
fn asked() -> Vec<(FileId, u32)> {
    wanted().into_iter().filter_map(|w| if let Files::Pixels(file, side) = w { Some((file, side)) } else { None }).collect()
}

/// What `app/web/files.js` says once these are kept.
fn came(files: &[(u8, &str, u64, [i32; 2])]) -> String {
    let all: Vec<String> = files.iter().map(|(n, called, bytes, [w, h])| {
        format!(r#"{{"file":"{}","name":"{called}","bytes":{bytes},"w":{w},"h":{h}}}"#, name(*n))
    }).collect();
    format!(r#"{{"well":[{}],"not":[]}}"#, all.join(","))
}

impl Screen {
    /// An empty board, whose points are the window's.
    fn bare(size: (f32, f32)) -> Screen {
        wanted();
        let mut s = Screen::first(size);
        s.act(|s, tx| s.clear(tx));
        s.act(|s, _| {
            s.told = None;
            s.camera.set(1.0, [0.0; 2]);
        });
        s
    }

    fn brings(&mut self, words: &str, at: [f64; 2]) {
        self.act(|s, tx| s.files_say("came", words, at, tx));
    }

    fn pixels(&mut self, n: u8, [w, h]: [u32; 2]) {
        self.act(|s, tx| s.picture_came(name(n), [w, h], vec![200; (w * h * 4) as usize], tx));
    }

    fn told(&self) -> String {
        self.state().told.as_ref().map(|t| t.words.clone()).unwrap_or_default()
    }
}

#[test]
fn a_dropped_picture_lies_where_it_was_let_go() {
    let mut s = Screen::bare(LAPTOP);
    s.act(|s, tx| s.files_say("over", "", [1.0, 0.0], tx));
    assert!(s.shows("drop-here"));
    s.act(|s, tx| s.files_say("over", "", [0.0, 0.0], tx));
    assert!(!s.shows("drop-here"));
    s.brings(&came(&[(1, "Kedai.webp", 412_000, [2400, 1200])]), [600.0, 400.0]);
    let item = s.titled("Kedai");
    assert_eq!((item.at, item.size), ([360.0, 280.0], [480.0, 240.0]));
    assert_eq!(s.told(), "Added “Kedai.webp”.");
    let id = item.id;
    assert_eq!((s.state().picked, s.focus()), (Some(id), item_key(id)));
    // One step back takes it away, and one more brings it again.
    s.ctrl('z', false);
    assert!(s.items().is_empty());
    s.ctrl('y', false);
    assert_eq!(s.items().len(), 1);
    // It is saved with the board.
    s.wait(0.6);
    assert!(matches!(kept().unwrap().items[0].what, What::File { bytes: 412_000, natural: Some([2400, 1200]), .. }));
}

#[test]
fn several_at_once_cover_nothing_and_are_one_step() {
    let mut s = Screen::bare(LAPTOP);
    s.brings(&came(&[(1, "a.png", 10, [800, 800]), (2, "b.png", 10, [300, 900]), (3, "Budget.xlsx", 88_000, [0, 0])]), [-1.0, -1.0]);
    let items = s.items();
    assert_eq!((items.len(), s.state().many.len(), s.told().as_str()), (3, 3, "Added 3 files."));
    for (n, a) in items.iter().enumerate() {
        for b in &items[n + 1..] {
            let ([ax, ay, aw, ah], [bx, by, bw, bh]) = (a.rect(), b.rect());
            assert!(ax + aw < bx || bx + bw < ax || ay + ah < by || by + bh < ay, "{a:?} {b:?}");
        }
    }
    // Close together, and all in view.
    for item in s.items() {
        let ([x, y, w, h], Place { zoom, pan }) = (item.rect(), s.state().camera.place());
        let ([left, top], [right, bottom]) = ([x * zoom + pan[0], y * zoom + pan[1]], [(x + w) * zoom + pan[0], (y + h) * zoom + pan[1]]);
        assert!(left >= 0.0 && top >= 0.0 && right <= LAPTOP.0 && bottom <= LAPTOP.1, "{left} {top} {right} {bottom}");
    }
    s.ctrl('z', false);
    assert!(s.items().is_empty());
}

#[test]
fn a_picture_is_asked_for_as_large_as_it_is_seen() {
    let mut s = Screen::bare(LAPTOP);
    s.brings(&came(&[(1, "Kedai.webp", 412_000, [2400, 1200])]), [600.0, 400.0]);
    assert_eq!(asked(), [(name(1), 512)]);
    assert_eq!(s.state().picture_is(&name(1)), Is::Coming);
    s.pixels(1, [512, 256]);
    assert_eq!(s.state().picture_is(&name(1)), Is::Here);
    s.wait(0.5);
    assert_eq!(asked(), []);
    // Closer: sharper, once, when the board is still again. Never more than there is.
    s.act(|s, tx| s.zoom_by(2.0, tx));
    assert_eq!(asked(), [(name(1), 1024)]);
    s.pixels(1, [1024, 512]);
    // Far away the sharp one does too.
    s.act(|s, tx| s.zoom_by(0.2, tx));
    s.wait(0.5);
    assert_eq!(asked(), []);
    // Another one of the same picture needs nothing new.
    let id = s.id("Kedai");
    s.act(|s, tx| s.copy(id, tx));
    s.wait(0.5);
    assert_eq!((s.items().len(), asked().len()), (2, 0));
}

#[test]
fn pictures_far_away_wait_until_the_board_comes_near() {
    let mut s = Screen::bare(LAPTOP);
    s.brings(&came(&[(1, "far.webp", 10, [800, 800])]), [600.0, 400.0]);
    s.act(|s, tx| {
        let id = s.board.desk().items[0].id;
        s.board.update(id, None, |i| i.at = [9000.0, 0.0]);
        s.camera.set(1.0, [0.0; 2]);
        s.moved(tx);
    });
    wanted();
    let mut s = Screen::again(LAPTOP);
    s.act(|s, tx| {
        s.camera.set(1.0, [0.0; 2]);
        s.moved(tx);
    });
    wanted();
    s.act(|s, tx| {
        s.camera.set(1.0, [-8600.0, 0.0]);
        s.moved(tx);
    });
    s.wait(0.5);
    assert!(asked().iter().all(|a| *a == (name(1), 512)));
}

#[test]
fn only_so_many_pictures_are_held_at_a_time() {
    let mut s = Screen::bare(PHONE);
    // Sixty large ones in a row, each as wide as the screen.
    let all: Vec<_> = (1..=60).map(|n| (n, "a.webp", 10, [2048, 2048])).collect();
    s.brings(&came(&all), [-1.0, -1.0]);
    s.act(|s, tx| {
        let ids: Vec<Id> = s.board.desk().items.iter().map(|i| i.id).collect();
        s.board.change(None, |desk, _| for (n, i) in desk.items.iter_mut().enumerate() {
            let i = std::rc::Rc::make_mut(i);
            (i.at, i.size) = ([n as f32 * 1200.0, 0.0], [1100.0; 2]);
        });
        assert_eq!(ids.len(), 60);
        s.changed(tx);
    });
    for n in 0..60 {
        s.act(|s, tx| {
            s.camera.set(1.0, [n as f32 * -1200.0, 0.0]);
            s.moved(tx);
        });
        for (file, side) in asked() {
            let n = u8::from_str_radix(&file.to_string()[..2], 16).unwrap();
            // Without the pixels themselves: 60 of these are a lot, also for a test.
            s.pixels(n, [side, side]);
        }
        s.wait(0.2);
    }
    // Of 5.6 MB each, 96 MB hold 17, and the one just seen.
    let here: Vec<u8> = (1..=60).filter(|n| s.state().picture_is(&name(*n)) == Is::Here).collect();
    assert!((10..=18).contains(&here.len()) && here.contains(&60) && !here.contains(&1), "{here:?}");
}

#[test]
fn one_that_is_away_says_so_until_it_comes() {
    let mut s = Screen::bare(LAPTOP);
    s.brings(&came(&[(1, "Kedai.webp", 10, [800, 600])]), [600.0, 400.0]);
    s.act(|s, tx| s.picture_came(name(1), [0, 0], Vec::new(), tx));
    assert_eq!(s.state().picture_is(&name(1)), Is::Away);
    let said = |s: &Screen| s.0.elements().into_iter().find(|e| e.key.as_deref().is_some_and(|k| k.starts_with("item-"))).unwrap().label;
    assert!(format!("{:?}", said(&s)).contains("Not on this device"));
    // It isn't asked for again and again, but it is when someone adds it once more or opens a copy.
    s.wait(1.0);
    wanted();
    s.act(|s, tx| s.look_at_pictures(tx));
    s.wait(1.0);
    assert_eq!(asked(), []);
    s.brings(&came(&[(1, "Kedai.webp", 10, [800, 600])]), [600.0, 400.0]);
    s.wait(1.0);
    assert_eq!(asked().len(), 1);
    s.act(|s, tx| s.picture_came(name(1), [0, 0], Vec::new(), tx));
    let copy = write(s.state().board.desk());
    s.wait(1.0);
    assert_eq!(asked(), []);
    s.act(|s, tx| s.open_file(&copy, tx));
    s.wait(1.0);
    assert_eq!(asked().len(), 1);
    // One nobody can read stays as it is, without being asked for again and again.
    s.act(|s, tx| s.picture_came(name(1), [0, 1], Vec::new(), tx));
    s.wait(1.0);
    assert_eq!((s.state().picture_is(&name(1)), asked().len()), (Is::Strange, 0));
}

#[test]
fn the_room_is_250_megabytes_and_text_goes_on() {
    let mut s = Screen::bare(LAPTOP);
    let mb = 1_000_000;
    let all: Vec<_> = (1..=19).map(|n| (n, "a.pdf", 10 * mb, [0, 0])).collect();
    s.brings(&came(&all), [-1.0, -1.0]);
    assert_eq!(s.told(), "Added 19 files.");
    s.brings(&came(&[(20, "b.pdf", 10 * mb, [0, 0])]), [-1.0, -1.0]);
    assert_eq!(s.told(), "Added “b.pdf”. Your files take 200 MB of 250 MB now.");
    let more: Vec<_> = (21..=26).map(|n| (n, "c.pdf", 9 * mb, [0, 0])).collect();
    s.brings(&came(&more), [-1.0, -1.0]);
    assert!(s.told().starts_with("Added 5 files. There’s no room for “c.pdf”. Your files take 245 MB of 250 MB."), "{}", s.told());
    assert!(s.state().board.desk().weighs() <= ROOM);
    // The same file again takes no room.
    s.brings(&came(&[(1, "again.pdf", 10 * mb, [0, 0])]), [-1.0, -1.0]);
    assert_eq!(s.told(), "Added “again.pdf”.");
    s.act(|s, tx| s.add(Item::card, tx));
    s.write("Still here");
    s.wait(0.6);
    assert!(kept().unwrap().items.iter().any(|i| i.title() == "Still here"));
    // The settings say how much is used, and find the largest.
    s.act(|s, tx| s.show_settings(true, tx));
    assert!(s.0.find_by_role("meter", "Room used by pictures and files").is_ok());
    assert!(s.shows("largest-file"));
    s.act(|s, tx| s.show_largest(tx));
    assert!(matches!(s.state().in_hand().unwrap().what, What::File { bytes: 10_000_000, .. }));
}

#[test]
fn what_could_not_be_added_is_said_until_it_is_closed() {
    let mut s = Screen::bare(LAPTOP);
    for (why, said) in [("large", "“x.mov” is larger than 10 MB."), ("broken", "“x.mov” can’t be read."), ("empty", "“x.mov” is empty."), ("device", "This browser has no room left for “x.mov”."), ("many", "30 files at a time is the most.")] {
        s.brings(&format!(r#"{{"well":[],"not":[{{"name":"x.mov","why":"{why}"}}]}}"#), [-1.0, -1.0]);
        assert_eq!(s.told(), said);
        s.wait(20.0);
        assert_eq!(s.told(), said);
        assert!(!s.state().told.as_ref().unwrap().can_undo);
        s.click("told-close");
    }
    assert!(s.items().is_empty());
}

#[test]
fn a_picture_keeps_its_form_and_comes_close_when_pressed_again() {
    let mut s = Screen::bare(LAPTOP);
    s.brings(&came(&[(1, "Kedai.webp", 10, [2400, 1200])]), [600.0, 400.0]);
    let id = s.id("Kedai");
    // Its corner, to the right and a little up.
    s.drag((840.0, 520.0), (240.0, -20.0));
    assert_eq!(s.titled("Kedai").size, [720.0, 360.0]);
    s.drag((1080.0, 640.0), (-2000.0, -900.0));
    let [w, h] = s.titled("Kedai").size;
    assert!((w / h - 2.0).abs() < 0.05 && h >= 24.0, "{w} {h}");
    s.ctrl('z', false);
    s.ctrl('z', false);
    let before = s.state().camera.zoom.get();
    s.click(&item_key(id));
    assert!(s.state().writing.is_none() && s.state().camera.zoom.get() > before);
}

#[test]
fn files_are_renamed_and_downloaded_by_keys_and_presses() {
    let mut s = Screen::bare(LAPTOP);
    s.brings(&came(&[(3, "Budget.xlsx", 88_000, [0, 0])]), [600.0, 400.0]);
    wanted();
    s.click("save-file");
    assert_eq!(wanted(), [Files::Save(name(3), "Budget.xlsx".into())]);
    s.click("write");
    assert_eq!(s.focus(), "write-title");
    s.write(" 2027");
    s.key(Key::Enter);
    assert_eq!(s.titled("Budget 2027").file_name().unwrap(), "Budget 2027.xlsx");
    assert!(s.state().writing.is_none());
    // Only its width can be changed: there is nothing more to see of it.
    assert_eq!(s.titled("Budget 2027").size, [280.0, 84.0]);
    s.key(Key::Escape);
    s.key(Key::Text("i".into()));
    assert_eq!(wanted(), [Files::Choose]);
}

#[test]
fn a_copy_of_a_board_with_files_takes_them_along() {
    let mut s = Screen::bare(LAPTOP);
    s.brings(&came(&[(1, "Kedai.webp", 10, [800, 600]), (3, "Budget.xlsx", 88_000, [0, 0])]), [-1.0, -1.0]);
    wanted();
    s.act(|s, _| s.download());
    let Some(Files::Copy(text, files)) = wanted().pop() else { panic!("no copy") };
    assert_eq!(files, [(name(1), "Kedai.webp".into()), (name(3), "Budget.xlsx".into())]);
    s.act(|s, tx| s.clear(tx));
    s.act(|s, tx| s.open_file(&text, tx));
    assert_eq!(s.items().len(), 2);
    s.act(|s, tx| s.files_say("copied", "", [1.0, 0.0], tx));
    assert_eq!(s.told(), "One file is not on this device, so not in the copy.");
}
