//! Pictures and files on the board. What is in them never comes into the program: `app/web/files.js` keeps it. From there come only the pixels of pictures near the screen, about as large as they
//! are seen, and those are given back again once they are far away.

use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use bengkel_kit::{face, icons, lift, soft, theme::*, tool};
use bengkel_model::{Brought, FileId, Id, Item, ROOM, What, Why, spoken_size};
use rune::{El, LiveRegion, Pixels, SurfaceFit, Tx, col, el, icon, memo, row, text};

use crate::device::{self, Files as Ask};
use crate::draw::handles;
use crate::drawn::{corner, field, shell};
use crate::hands;
use crate::places::At;
use crate::scene::Detail;
use crate::state::{Part, State, Writing, item_key};
use crate::things::corners;

/// How long the longer side of a picture can be, in pixels.
const SIDES: [u32; 5] = [128, 256, 512, 1024, 2048];
/// While the board moves, this is sharp enough.
const MOVING: u32 = 512;
/// Pictures being made ready at the same time.
const AT_ONCE: usize = 3;
/// How far past each edge of the screen pictures are kept ready, in screens.
const READY: f32 = 0.5;
/// What all of them together may take on the graphics chip, in bytes: on a phone, and elsewhere.
const MOST: [u64; 2] = [96 << 20, 256 << 20];
const LOOK: rune::WakeKey = rune::WakeKey::new(8);
const LOOK_AFTER: f64 = 0.1;

/// What there is of a picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Is {
    /// Being made ready.
    #[default]
    Coming,
    Here,
    /// Not on this device, for now.
    Away,
    /// It is here, and this browser can't show it.
    Strange,
}

struct Seen {
    pixels: Pixels,
    is: Is,
    size: [u32; 2],
    /// The longer side that was asked for.
    side: u32,
    /// When it was near the screen last.
    turn: u64,
}

impl Seen {
    /// With the smaller copies the graphics chip makes of it.
    fn weighs(&self) -> u64 {
        u64::from(self.size[0]) * u64::from(self.size[1]) * 16 / 3
    }
}

#[derive(Default)]
pub struct Files {
    seen: HashMap<FileId, Seen>,
    asked: HashMap<FileId, u32>,
    turn: u64,
    look_at: Option<f64>,
    moved_at: f64,
    /// Files are being held over the window.
    pub over: bool,
    /// Where the next ones go, when that was said.
    place: Option<[f32; 2]>,
}

impl Files {
    fn is(&self, file: &FileId) -> Is {
        self.seen.get(file).map_or(Is::Coming, |seen| seen.is)
    }

}

/// The longer side of the pixels for a picture seen `dots` large, that has no more than `most`.
fn side_for(dots: f32, most: u32) -> u32 {
    let needed = (dots * 0.85).min(most as f32);
    SIDES.into_iter().find(|side| *side as f32 >= needed).unwrap_or(SIDES[SIDES.len() - 1])
}

impl State {
    // ---- What is brought here ------------------------------------------------------------------------

    /// Lets someone choose pictures and files. They go to `place` on the board, or near the middle.
    pub fn choose_files(&mut self, place: Option<[f32; 2]>) {
        self.files.place = place;
        device::files(Ask::Choose);
    }

    /// What `app/web/files.js` has to say.
    #[cfg_attr(not(any(test, target_arch = "wasm32")), expect(dead_code))]
    pub fn files_say(&mut self, what: &str, words: &str, [x, y]: [f64; 2], tx: &mut Tx) {
        match what {
            "over" => self.files.over = x > 0.0,
            "busy" => self.tell(if x > 1.0 { format!("Adding {x} files") } else { "Adding it to the board".into() }, false, tx),
            "came" => {
                let place = self.files.place.take();
                // Where they were let go.
                let place = if x >= 0.0 { Some(self.camera.on_board([x as f32, y as f32])) } else { place };
                if let Some(brought) = Brought::read(words) {
                    self.bring_files(brought, place, tx);
                }
            }
            "copied" if words == "failed" => self.tell("The copy couldn’t be made. Try again.", false, tx),
            "copied" if x > 0.0 => {
                self.tell(format!("{} not on this device, so not in the copy.", files_are(x as usize)), false, tx);
                self.tell_until_closed();
            }
            "not" => self.tell("That file isn’t on this device.", false, tx),
            _ => tx.live_only(),
        }
    }

    fn bring_files(&mut self, Brought { well, not }: Brought, place: Option<[f32; 2]>, tx: &mut Tx) {
        let before = self.board.desk().weighs();
        self.look_for_missing(tx);
        let near = place.unwrap_or_else(|| self.camera.middle());
        let mut left_out: Vec<(String, Why)> = not.into_iter().map(|n| (n.name, n.why)).collect();
        let mut new = Vec::new();
        self.board.change(None, |desk, ids| {
            let mut items = Vec::new();
            for file in well {
                let mut with = desk.clone();
                let item = Item::file(ids.next(), near, file.file, &file.name, file.bytes, file.natural());
                with.items.extend(items.iter().chain([&item]).cloned().map(Rc::new));
                if with.weighs() > ROOM { left_out.push((file.name, Why::Full)) } else { items.push(item) }
            }
            let sizes: Vec<[f32; 2]> = items.iter().map(|i| i.size).collect();
            let places = match (&sizes[..], place) {
                // One that was let go somewhere lies exactly there.
                ([[w, h]], Some([x, y])) => vec![[x - w / 2.0, y - h / 2.0].map(f32::round)],
                _ => desk.free_places(&sizes, near),
            };
            for (mut item, at) in items.into_iter().zip(places) {
                item.at = at;
                new.push(item.id);
                desk.items.push(Rc::new(item));
            }
        });
        if !new.is_empty() {
            self.finish(tx);
            self.changed(tx);
            if self.here.at == At::Board && self.show.is_none() {
                self.choose(new.clone());
                if let [one] = new[..] { self.show_new(one, tx) } else { self.show_new_ones(&new, tx) }
                tx.focus_when_shown(item_key(new[0]), false);
            }
        }
        let after = self.board.desk().weighs();
        let words = said(&new, &left_out, before, after, |id| self.board.get(id).and_then(|i| i.file_name()).unwrap_or_default());
        self.tell(words, !new.is_empty(), tx);
        if !left_out.is_empty() {
            self.tell_until_closed();
        }
    }

    /// Lets what the board hasn't shown for long leave the device.
    #[cfg_attr(not(target_arch = "wasm32"), expect(dead_code))]
    pub fn tidy_files(&self) {
        device::files(Ask::Tidy(self.board.desk().files().into_iter().map(|(file, _)| file).collect()));
    }

    /// Puts a file where the browser keeps downloads.
    pub fn save_file(&mut self, id: Id) {
        let Some(item) = self.board.get(id) else { return };
        if let (What::File { file, .. }, Some(name)) = (&item.what, item.file_name()) {
            device::files(Ask::Save(*file, name));
        }
    }

    /// Brings a picture close, as large as the screen has room for.
    pub fn show_large(&mut self, id: Id, tx: &mut Tx) {
        if let Some(rect) = self.board.get(id).map(|i| i.rect()) {
            self.go(self.camera.fitted(rect, 24.0, 4.0), tx);
        }
    }

    /// The largest file of all, for whoever looks for room.
    pub fn show_largest(&mut self, tx: &mut Tx) {
        let bytes = |i: &Item| if let What::File { bytes, .. } = i.what { bytes } else { 0 };
        let Some(id) = self.board.desk().items.iter().max_by_key(|i| bytes(i)).filter(|i| bytes(i) > 0).map(|i| i.id) else { return };
        if self.narrow() {
            self.settings = false;
            self.cover();
        }
        self.pick(id);
        self.show_large(id, tx);
        tx.focus_when_shown(item_key(id), false);
    }

    // ---- Pictures near the screen --------------------------------------------------------------------

    /// Soon, not now: the board may be moving.
    pub fn look_at_pictures(&mut self, tx: &mut Tx) {
        if self.files.look_at.is_none() && self.board.desk().items.iter().any(|i| matches!(i.what, What::File { natural: Some(_), .. })) {
            self.files.look_at = Some(tx.clock() + LOOK_AFTER);
            tx.wake_after_key(LOOK, Duration::from_secs_f64(LOOK_AFTER));
        }
    }

    /// More files are on this device now, so those that were not may be among them.
    pub fn look_for_missing(&mut self, tx: &mut Tx) {
        self.files.seen.retain(|_, seen| seen.is != Is::Away);
        self.look_at_pictures(tx);
    }

    pub fn board_moves(&mut self, tx: &mut Tx) {
        self.files.moved_at = tx.clock();
        self.look_at_pictures(tx);
    }

    /// Asks for the pixels that are needed now.
    pub fn pictures_pass(&mut self, now: f64, tx: &mut Tx) {
        if self.files.look_at.is_none_or(|at| now < at) {
            return;
        }
        self.files.look_at = None;
        if self.here.at != At::Board {
            return;
        }
        let still = !self.camera.is_on_its_way() && now - self.files.moved_at >= LOOK_AFTER * 0.9;
        let ([x, y, w, h], zoom) = (self.camera.on_screen(), self.camera.zoom.get());
        let sharp = device::sharpness();
        let mut near: HashMap<FileId, (u32, f32)> = HashMap::new();
        for item in &self.board.desk().items {
            let What::File { file, natural: Some(natural), .. } = &item.what else { continue };
            let [ix, iy, iw, ih] = item.rect();
            if ix > x + w * (1.0 + READY) || ix + iw < x - w * READY || iy > y + h * (1.0 + READY) || iy + ih < y - h * READY {
                continue;
            }
            let side = side_for(iw.max(ih) * zoom * sharp, natural[0].max(natural[1]) as u32);
            let away = (ix + iw / 2.0 - x - w / 2.0).hypot(iy + ih / 2.0 - y - h / 2.0);
            let one = near.entry(*file).or_insert((side, away));
            *one = (one.0.max(side), one.1.min(away));
        }
        let files = &mut self.files;
        files.turn += 1;
        for file in near.keys() {
            if let Some(seen) = files.seen.get_mut(file) {
                seen.turn = files.turn;
            }
        }
        // Too many: those far away go, the ones seen longest ago first.
        let most = MOST[usize::from(self.camera.view()[0] >= crate::state::NARROW)];
        let mut held: u64 = files.seen.values().map(Seen::weighs).sum();
        while held > most {
            let oldest = files.seen.iter().filter(|(_, s)| s.turn != files.turn && s.is == Is::Here).min_by_key(|(_, s)| s.turn).map(|(file, _)| *file);
            let Some(gone) = oldest.and_then(|file| files.seen.remove(&file)) else { break };
            held -= gone.weighs();
        }
        let mut wanted: Vec<(bool, f32, FileId, u32)> = near.into_iter().filter_map(|(file, (side, away))| {
            if files.asked.contains_key(&file) {
                return None;
            }
            match files.seen.get(&file) {
                // Something of it at once, and then sharper.
                None => Some((true, away, file, if still { side } else { side.min(MOVING) })),
                Some(seen) if seen.is == Is::Here && seen.side < side && still && held < most => Some((false, away, file, side)),
                _ => None,
            }
        }).collect();
        wanted.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.total_cmp(&b.1)));
        for (_, _, file, side) in wanted.into_iter().take(AT_ONCE.saturating_sub(files.asked.len())) {
            files.asked.insert(file, side);
            device::files(Ask::Pixels(file, side));
        }
        if !still {
            self.look_at_pictures(tx);
        }
    }

    /// The pixels of `file`. None of them: it is away (0 tall), or this browser can't show it.
    #[cfg_attr(not(any(test, target_arch = "wasm32")), expect(dead_code))]
    pub fn picture_came(&mut self, file: FileId, size: [u32; 2], rgba: Vec<u8>, tx: &mut Tx) {
        let side = self.files.asked.remove(&file).unwrap_or_default();
        let is = match (rgba.is_empty(), size[1]) {
            (false, _) => Is::Here,
            (true, 0) => Is::Away,
            (true, _) => Is::Strange,
        };
        let turn = self.files.turn;
        let before = self.files.is(&file);
        let seen = self.files.seen.entry(file).or_insert_with(|| Seen { pixels: Pixels::new(), is, size: [0; 2], side, turn });
        (seen.is, seen.side) = (is, side);
        if is == Is::Here {
            if seen.size == [0; 2]
                && let Some(handle) = self.handle.clone()
            {
                // Rune let go of it: a phone that slept, or too much to keep.
                seen.pixels.on_reload(move |_| handle.update(move |s: &mut State, tx: &mut Tx| s.picture_went(file, tx)));
            }
            seen.size = size;
            seen.pixels.set_gpu_only(size[0], size[1], rgba);
        }
        self.look_at_pictures(tx);
        // The next frame draws it by itself.
        if before == is {
            tx.live_only();
        }
    }

    fn picture_went(&mut self, file: FileId, tx: &mut Tx) {
        if let Some(seen) = self.files.seen.get_mut(&file) {
            seen.side = 0;
        }
        self.look_at_pictures(tx);
        tx.live_only();
    }

    #[cfg(test)]
    pub fn picture_is(&self, file: &FileId) -> Is {
        self.files.is(file)
    }
}

// ---- What is said about them ------------------------------------------------------------------------

fn files_are(n: usize) -> String {
    if n == 1 { "One file is".into() } else { format!("{n} files are") }
}

/// What came, what didn't and why, and how much room is left when that begins to matter.
fn said(new: &[Id], left_out: &[(String, Why)], before: u64, after: u64, name: impl Fn(Id) -> String) -> String {
    let mut words = match new {
        [] => String::new(),
        [one] => format!("Added “{}”.", name(*one)),
        all => format!("Added {} files.", all.len()),
    };
    let mut add = |more: String| {
        if !words.is_empty() {
            words.push(' ');
        }
        words.push_str(&more);
    };
    if let [(name, why)] = left_out {
        add(why_not(name, *why, after));
    } else if let Some((name, why)) = left_out.first() {
        add(format!("{} files couldn’t be added. {}", left_out.len(), why_not(name, *why, after)));
    }
    let part = |bytes: u64| bytes as f64 / ROOM as f64;
    if left_out.is_empty() && [0.8, 0.95].iter().any(|limit| part(before) < *limit && part(after) >= *limit) {
        add(format!("Your files take {} of {} now.", spoken_size(after), spoken_size(ROOM)));
    }
    words
}

fn why_not(name: &str, why: Why, used: u64) -> String {
    match why {
        Why::Empty => format!("“{name}” is empty."),
        Why::Large => format!("“{name}” is larger than 10 MB."),
        Why::Broken => format!("“{name}” can’t be read."),
        Why::Device => format!("This browser has no room left for “{name}”."),
        Why::Many => "30 files at a time is the most.".into(),
        Why::Full => format!("There’s no room for “{name}”. Your files take {} of {}. Remove some you no longer need, then add it again.", spoken_size(used), spoken_size(ROOM)),
    }
}

// ---- What they look like ----------------------------------------------------------------------------

/// What a file is, for people: `PDF`.
fn kind_words(ending: &str) -> String {
    if ending.is_empty() { "File".into() } else { ending.to_uppercase() }
}

pub fn spoken(s: &State, item: &Item) -> String {
    let What::File { file, ending, bytes, natural, .. } = &item.what else { return String::new() };
    let size = spoken_size(u64::from(*bytes));
    match (natural, s.files.is(file)) {
        (Some(_), Is::Away) => "Not on this device".into(),
        (Some(_), Is::Strange) => "This browser can’t show it".into(),
        (Some(_), _) => size,
        (None, _) => format!("{}, {size}", kind_words(ending)),
    }
}

pub fn file(s: &State, item: &Item, n: usize, of: usize) -> El {
    let What::File { file, name, ending, bytes, natural } = &item.what else { return el() };
    let id = item.id;
    if let Some(w) = s.writing.as_ref().filter(|w| w.id == id) {
        return open(s, item, w);
    }
    let (picked, current, many) = (s.is_chosen(id), s.current == Some(id), !s.many.is_empty());
    let (moves, detail, is) = (s.draw.moving.contains(&id), s.scene.detail, s.files.is(file));
    memo(item_key(id), (item, picked, current, many, moves, detail as u8, (n, of, look(), hands::right_drags(), is)), || {
        let alone = picked && !many && !item.locked;
        let e = shell(s, item, item.rect(), n, of, picked, current);
        let e = e.children(if alone { handles(id, item.size) } else { Vec::new() });
        let knob = alone.then(|| corner(id, item.size));
        if natural.is_some() {
            return e.radius(PICTURE).outline(if picked { 3.0 } else { 0.0 }, 2.0, dark(green)).child(picture(s, item, is, detail)).children(knob);
        }
        let e = face(lift(e.radius(corners())), if picked && !look().is_paper() { raised() } else { panel_2() });
        let e = if picked { e.border(2.0, green()) } else { e };
        e.child(about(name, ending, u64::from(*bytes), detail)).children(knob)
    })
}

/// Pictures have small corners in every look: they are what they are.
const PICTURE: f32 = 6.0;

fn picture(s: &State, item: &Item, is: Is, detail: Detail) -> El {
    let What::File { file, name, .. } = &item.what else { return el() };
    let [w, h] = item.size;
    let e = el().key("picture").absolute(0.0, 0.0).size(w, h).radius(PICTURE).inert();
    if let (Is::Here, Some(seen)) = (is, s.files.seen.get(file)) {
        return e.pixels_fit(&seen.pixels, SurfaceFit::Fit).transition(rune::Transition::opacity());
    }
    let words = match is {
        Is::Away => "It isn’t in this browser",
        Is::Strange => "This browser can’t show it",
        _ => "",
    };
    let e = e.fill(solid(panel_2())).border(1.0, line_2()).center();
    if w < 90.0 || h < 70.0 {
        return e;
    }
    // From afar there is only its place.
    let inside = col().items_center().gap(6.0).px(14.0).child(icon(&icons::PICTURE, 26.0).color(muted()));
    if detail == Detail::Blocks || words.is_empty() || h < 120.0 {
        return e.child(inside);
    }
    let name = (!name.trim().is_empty()).then(|| text(name.clone()).font(CARD_TITLE).color(ink()).truncate().max_w(w - 28.0));
    e.child(inside.children(name).child(text(words).font(SMALL).color(ink_2()).wrap()))
}

fn about(name: &str, ending: &str, bytes: u64, detail: Detail) -> El {
    let kind = kind_words(ending);
    let tile = el().size(48.0, 48.0).radius(10.0).fill(soft()).center().child(icon(&icons::FILE, 24.0).color(green()));
    let e = row().absolute(0.0, 0.0).w_full().h_full().px(16.0).gap(14.0).items_center().inert().child(tile);
    if detail != Detail::Full {
        return e.child(el().h(10.0).grow(1.0).radius(5.0).fill(ink_2().alpha(0.3)));
    }
    let name = if name.trim().is_empty() { "File" } else { name.trim() };
    e.child(col().grow(1.0).min_w(0.0).gap(3.0)
        .child(text(name.to_string()).font(CARD_TITLE).color(ink()).truncate())
        .child(text(format!("{kind}, {}", spoken_size(bytes))).font(SMALL).color(ink_2()).truncate()))
}

/// While its name is being written.
fn open(s: &State, item: &Item, w: &Writing) -> El {
    let What::File { file, ending, bytes, natural, .. } = &item.what else { return el() };
    let ([x, y], [wide, h]) = (item.at, item.size);
    let wide = wide.max(220.0);
    let hint = if natural.is_some() { "What is in the picture" } else { "Name" };
    let input = field(w, Part::Title, "Name", hint, rune::TextStyle { size: 16.0, ..CARD_TITLE }, dark(ink)).single_line().h(44.0).px(12.0)
        .radius(10.0).fill(dark(|| solid(panel()))).border(2.0, dark(green)).max_w(420.0)
        .on_submit(|s: &mut State, tx| { s.put_down(tx); });
    let body = if natural.is_some() {
        el().absolute(0.0, 52.0).size(item.size[0], h).child(picture(s, item, s.files.is(file), Detail::Full))
    } else {
        face(lift(el().absolute(0.0, 52.0).size(item.size[0], h).radius(corners())), panel_2()).child(about(item.title(), ending, u64::from(*bytes), Detail::Full))
    };
    el().key(item_key(item.id)).absolute(x, y - 52.0).w(wide).h(h + 52.0).role("group").label("Name of the file")
        .on_escape(|s: &mut State, tx| { s.put_down(tx); }).child(input).child(body)
}

/// Over the whole window, while files are held over it.
pub fn drop_here(s: &State) -> Option<El> {
    s.files.over.then(|| dark(|| {
        el().key("drop-here").absolute(0.0, 0.0).w_full().h_full().padding(10.0).inert().transition(rune::Transition::opacity())
            .fill(bg().alpha(0.45)).live_region(LiveRegion::Polite)
            .child(col().w_full().h_full().radius(RADIUS + 6.0).border(3.0, green()).center()
                // On its own ground: any card can lie under it.
                .child(col().center().gap(8.0).px(24.0).py(18.0).radius(RADIUS + 2.0).fill(bg())
                    .child(icon(&icons::PICTURE, 40.0).color(green()))
                    .child(text("Let go to put it on the board").font(TITLE).color(ink()))))
    }))
}

/// For the bar of a file that is picked up.
pub fn save_button(id: Id, short: bool) -> El {
    let e = tool("save-file", "Download it").gap(6.0).child(icon(&icons::DOWN, 18.0).color(ink()));
    let e = if short { e.help("Download it") } else { e.child(text("Download").font(CARD_TITLE).color(ink())) };
    e.on_press(move |s: &mut State| s.save_file(id))
}

/// How much room is used, for the settings.
pub fn room(s: &State) -> El {
    let used = s.board.desk().weighs();
    let part = (used as f64 / ROOM as f64).min(1.0) as f32;
    let color = match part { p if p >= 0.95 => red(), p if p >= 0.8 => amber(), _ => green() };
    let count = s.board.desk().files().len();
    let words = match count {
        0 => format!("Pictures and files can take {}. Paste them, drop them on the board, or choose them under Add.", spoken_size(ROOM)),
        n => format!("{} of {} used by {}", spoken_size(used), spoken_size(ROOM), if n == 1 { "one file".into() } else { format!("{n} files") }),
    };
    let line = el().key("room").role("meter").label("Room used by pictures and files").range_value(f64::from(part), 0.0, 1.0)
        .w_full().h(8.0).radius(4.0).fill(raised())
        .child(el().absolute(0.0, 0.0).h(8.0).w(((crate::settings::WIDE - 32.0) * part).max(if count > 0 { 8.0 } else { 0.0 })).radius(4.0).motion(SMOOTH).fill(color));
    let more = if part >= 0.8 { "Text always goes on saving. Remove files you no longer need to make room for new ones." } else { "A picture used twice counts once. Up to 10 MB each." };
    let largest = (count > 0).then(|| {
        tool("largest-file", "Show the largest file").fill(raised()).child(text("Show the largest file").font(CARD_TITLE).color(ink())).on_press(State::show_largest)
    });
    col().w_full().gap(10.0).child(text("Pictures and files").font(CARD_TITLE).color(ink()).role("heading").level(3))
        .child(line).child(text(words).font(SMALL.lh(17.0)).color(ink()).wrap())
        .child(text(more).font(SMALL.lh(17.0)).color(ink_2()).wrap())
        .children(largest.map(|e| row().child(e)))
}
