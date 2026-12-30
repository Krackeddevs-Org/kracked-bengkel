//! Several things at once: choosing them, and what can be done with them together. One thing alone is `picked`.

use bengkel_model::{End, Id, Ink, Item, Topic, What};
use rune::{Drag, Key, KeyEvent, LiveRegion, Phase, Tx};

use crate::camera::Rect;
use crate::draw::Doing;
use crate::state::{State, Towards, item_key, kind_of};

/// The ways to line things up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Line {
    Left,
    Centre,
    Right,
    Top,
    Middle,
    Bottom,
    /// The same room between them, from the first to the last.
    Aside,
    Down,
}

impl State {
    /// What is picked up, one or more.
    pub fn chosen(&self) -> Vec<Id> {
        if self.many.is_empty() { self.picked.into_iter().collect() } else { self.many.clone() }
    }

    pub fn is_chosen(&self, id: Id) -> bool {
        self.picked == Some(id) || self.many.contains(&id)
    }

    pub fn choose(&mut self, ids: Vec<Id>) {
        // Moving these with the keys is a step of its own.
        self.board.settle();
        if let Some(last) = ids.last() {
            self.current = Some(*last);
        }
        let several = ids.len() > 1;
        self.picked = ids.first().copied().filter(|_| !several);
        self.many = if several { ids } else { Vec::new() };
    }

    /// One more, or one less.
    pub fn toggle(&mut self, id: Id, tx: &mut Tx) {
        self.finish(tx);
        let mut all = self.chosen();
        match all.iter().position(|i| *i == id) {
            Some(i) => { all.remove(i); }
            None => all.push(id),
        }
        self.choose(all);
        self.current = Some(id);
        self.say_how_many(tx);
    }

    fn say_how_many(&self, tx: &mut Tx) {
        tx.announce(match self.chosen().len() { 0 => "Nothing picked up".into(), n => format!("{n} picked up") }, LiveRegion::Polite);
    }

    pub fn choose_all(&mut self, tx: &mut Tx) {
        self.finish(tx);
        self.choose(self.board.desk().items.iter().filter(|i| !i.locked).map(|i| i.id).collect());
        self.say_how_many(tx);
    }

    /// Fingers have no Shift key: from here on every press adds a thing, or takes it out again.
    pub fn choose_more(&mut self, tx: &mut Tx) {
        self.adding = true;
        self.tell("Press the other things you want too.", false, tx);
    }

    /// Everything the box touches; a frame only when all of it is in there.
    fn within_box(&self, [x, y, w, h]: Rect) -> Vec<Id> {
        let inside = |[px, py]: [f32; 2]| px >= x && px <= x + w && py >= y && py <= y + h;
        self.board.desk().items.iter().filter(|i| !i.locked).filter(|i| {
            let [ix, iy, iw, ih] = self.rect_of(i);
            match i.what {
                What::Frame { .. } => inside([ix, iy]) && inside([ix + iw, iy + ih]),
                // A line goes from corner to corner of its rectangle: the box may lie beside it.
                _ if i.what.is_line() => crate::drawn::line_of(self, i).windows(2).any(|p| {
                    [0.0, 0.25, 0.5, 0.75, 1.0].iter().any(|t| inside([0, 1].map(|k| p[0][k] + (p[1][k] - p[0][k]) * t)))
                }),
                _ => ix < x + w && ix + iw > x && iy < y + h && iy + ih > y,
            }
        }).map(|i| i.id).collect()
    }

    /// A box drawn around things picks them up.
    pub fn drag_box(&mut self, d: &mut Drag, tx: &mut Tx) {
        let now = self.camera.on_board(d.window);
        match d.phase {
            Phase::Down => {
                self.camera.stop();
                self.draw.from = now;
                // With Shift held it adds to what there is.
                self.draw.before = if d.press_mods.shift { self.chosen() } else { Vec::new() };
                tx.live_only();
            }
            Phase::Move => {
                if !matches!(self.draw.doing, Doing::Box(_)) {
                    self.finish(tx);
                }
                let rect = crate::draw::between(self.draw.from, now);
                self.draw.doing = Doing::Box(rect);
                let mut all = self.draw.before.clone();
                all.extend(self.within_box(rect).into_iter().filter(|id| !self.draw.before.contains(id)));
                self.draw_live();
                if all == self.chosen() {
                    tx.live_only();
                } else {
                    self.choose(all);
                    tx.instant();
                }
            }
            Phase::Up => {
                let drawn = matches!(self.draw.doing, Doing::Box(_));
                self.draw.doing = Doing::Nothing;
                self.draw_live();
                if d.cancelled() {
                    let before = std::mem::take(&mut self.draw.before);
                    self.choose(before);
                } else if drawn {
                    self.say_how_many(tx);
                }
                tx.instant();
            }
        }
    }

    /// `ids` and, for a frame among them, what lies in it.
    pub fn with_contents(&self, ids: &[Id]) -> Vec<Id> {
        let desk = self.board.desk();
        let mut all = ids.to_vec();
        for frame in ids.iter().filter_map(|id| desk.get(*id)).filter(|i| matches!(i.what, What::Frame { .. })) {
            let more: Vec<Id> = desk.within(frame).into_iter().filter(|id| !all.contains(id)).collect();
            all.extend(more);
        }
        all
    }

    /// Without what is locked.
    fn loose(&self, ids: Vec<Id>) -> Vec<Id> {
        ids.into_iter().filter(|id| self.board.get(*id).is_some_and(|i| !i.locked)).collect()
    }

    pub fn is_locked(&self, id: Id) -> bool {
        self.board.get(id).is_some_and(|i| i.locked)
    }

    /// `ids` are on their way with the hand.
    pub fn set_off(&mut self, ids: &[Id]) {
        let moving = self.loose(self.with_contents(ids));
        // Arrows that hold on to them have to follow.
        self.draw.pulled = self.board.desk().items.iter().filter(|i| match &i.what {
            What::Arrow { from, to, .. } => moving.contains(&i.id) || [from, to].iter().any(|end| end.on.is_some_and(|id| moving.contains(&id))),
            _ => false,
        }).map(|i| i.id).collect();
        self.draw.moving = moving;
        self.draw.doing = Doing::Moving;
    }

    /// Where the hand let go of them, `by` from where they were.
    pub fn set_down(&mut self, by: [f32; 2], tx: &mut Tx) {
        let moving = self.arrived();
        if self.board.shift(&moving, by, None) {
            self.changed(tx);
        }
    }

    pub fn arrived(&mut self) -> Vec<Id> {
        self.draw.pulled.clear();
        self.draw.doing = Doing::Nothing;
        self.draw_live();
        std::mem::take(&mut self.draw.moving)
    }

    // ---- What can be done with them ----------------------------------------------------------------

    pub fn remove_chosen(&mut self, tx: &mut Tx) {
        let ids = self.loose(self.chosen());
        match ids[..] {
            [] => {}
            [id] => self.remove(id, tx),
            _ => {
                self.writing = None;
                self.choose(Vec::new());
                self.board.remove_all(&ids, None);
                self.changed(tx);
                tx.focus("board", false);
                self.tell(format!("{} things removed", ids.len()), true, tx);
            }
        }
    }

    pub fn copy_chosen(&mut self, tx: &mut Tx) {
        let ids = self.chosen();
        let desk = self.board.desk();
        // One thing alone finds itself a free place.
        if let [id] = ids[..] && desk.get(id).is_some_and(|i| !i.what.is_line() && !matches!(i.what, What::Frame { .. })) {
            return self.copy(id, tx);
        }
        let rects: Vec<Rect> = ids.iter().filter_map(|id| Some(self.rect_of(desk.get(*id)?))).collect();
        let lines = ids.iter().all(|id| desk.get(*id).is_some_and(|i| i.what.is_line()));
        let wide = around_all(&rects)[2];
        self.finish(tx);
        // A line may cross others; things and frames go beside themselves.
        let aside = if lines { [28.0; 2] } else { [wide + 40.0, 0.0] };
        let copies = self.board.copy_all(&self.with_contents(&ids), aside);
        self.choose(copies.into_iter().take(ids.len().max(1)).collect());
        self.changed(tx);
        if let Some(rect) = self.chosen_rect() {
            self.go(self.camera.revealed(rect, self.camera.zoom.get(), 0.0), tx);
        }
        tx.announce("Copied", LiveRegion::Polite);
    }

    fn chosen_rect(&self) -> Option<Rect> {
        let rects: Vec<Rect> = self.chosen().iter().filter_map(|id| Some(self.rect_of(self.board.get(*id)?))).collect();
        (!rects.is_empty()).then(|| around_all(&rects))
    }

    pub fn pile(&mut self, top: bool, tx: &mut Tx) {
        self.board.pile(&self.chosen(), top);
        self.changed(tx);
        tx.announce(if top { "In front of everything" } else { "Behind everything" }, LiveRegion::Polite);
    }

    pub fn lock(&mut self, on: bool, tx: &mut Tx) {
        self.finish(tx);
        let ids = self.chosen();
        self.board.update_all(&ids, None, |i| i.locked = on);
        self.changed(tx);
        let what = match ids[..] {
            [id] => self.board.get(id).map_or("Thing", |i| kind_of(i)).to_string(),
            _ => format!("{} things", ids.len()),
        };
        self.tell(format!("{what} {}", if on { "locked" } else { "unlocked" }), true, tx);
    }

    pub fn color_chosen(&mut self, ink: Ink, tx: &mut Tx) {
        self.board.update_all(&self.chosen(), None, |i| i.what.set_ink(ink));
        self.changed(tx);
    }

    /// The two things an arrow can go between.
    pub fn pair(&self) -> Option<[Id; 2]> {
        let [a, b] = self.many[..] else { return None };
        [a, b].iter().all(|id| self.board.get(*id).is_some_and(|i| !i.what.is_line())).then_some([a, b])
    }

    pub fn connect(&mut self, tx: &mut Tx) {
        let Some(ends) = self.pair() else { return };
        let middle = ends.map(|id| self.board.get(id).map_or([0.0; 2], |i| {
            let [x, y, w, h] = i.rect();
            [x + w / 2.0, y + h / 2.0]
        }));
        let id = self.board.add(|id| Item::arrow(id, End::fixed(ends[0], middle[0]), End::fixed(ends[1], middle[1])));
        self.pick(id);
        self.changed(tx);
        tx.focus_when_shown(item_key(id), false);
        tx.announce("Arrow added", LiveRegion::Polite);
    }

    pub fn line_up(&mut self, how: Line, tx: &mut Tx) {
        let desk = self.board.desk();
        let ids: Vec<Id> = self.loose(self.many.clone()).into_iter()
            .filter(|id| !matches!(desk.get(*id).map(|i| &i.what), Some(What::Arrow { .. }))).collect();
        let mut all: Vec<(Id, Rect)> = ids.iter().filter_map(|id| Some((*id, self.rect_of(desk.get(*id)?)))).collect();
        let rects: Vec<Rect> = all.iter().map(|(_, r)| *r).collect();
        let [x, y, w, h] = around_all(&rects);
        let mut ways: Vec<(Id, [f32; 2])> = Vec::new();
        if matches!(how, Line::Aside | Line::Down) {
            let (k, long) = if how == Line::Aside { (0, w) } else { (1, h) };
            all.sort_by(|a, b| a.1[k].total_cmp(&b.1[k]));
            let taken: f32 = rects.iter().map(|r| r[k + 2]).sum();
            let gap = (long - taken) / (all.len().max(2) - 1) as f32;
            let mut at = if k == 0 { x } else { y };
            for (id, rect) in &all {
                let mut by = [0.0; 2];
                by[k] = at - rect[k];
                ways.push((*id, by));
                at += rect[k + 2] + gap;
            }
        } else {
            ways.extend(all.iter().map(|(id, [ix, iy, iw, ih])| (*id, match how {
                Line::Left => [x - ix, 0.0],
                Line::Centre => [x + w / 2.0 - ix - iw / 2.0, 0.0],
                Line::Right => [x + w - ix - iw, 0.0],
                Line::Top => [0.0, y - iy],
                Line::Middle => [0.0, y + h / 2.0 - iy - ih / 2.0],
                _ => [0.0, y + h - iy - ih],
            })));
        }
        // What lies in a frame goes with it.
        for (id, by) in ways.clone() {
            let more: Vec<Id> = self.loose(self.with_contents(&[id])).into_iter().filter(|id| ways.iter().all(|(had, _)| had != id)).collect();
            ways.extend(more.into_iter().map(|id| (id, by)));
        }
        self.board.shift_each(&ways);
        self.changed(tx);
        tx.announce("Lined up", LiveRegion::Polite);
    }

    /// Keys for whatever is picked up, one thing or more.
    pub fn chosen_key(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        if self.writing.is_some() || self.chosen().is_empty() {
            return false;
        }
        if let Some(way) = Towards::of(&e.key).filter(|_| e.mods.shift && !e.mods.alt) {
            let ids = self.loose(self.with_contents(&self.chosen()));
            let topic = self.picked.map_or(Topic::Many, Topic::Place);
            self.board.shift(&ids, way.step(20.0), Some(topic));
            self.changed(tx);
            if let Some(rect) = self.chosen_rect() {
                self.go(self.camera.revealed(rect, self.camera.zoom.get(), 0.0), tx);
            }
            return true;
        }
        match &e.key {
            Key::Delete | Key::Backspace => self.remove_chosen(tx),
            Key::Enter => match self.picked {
                Some(id) => self.write(id, None, tx),
                None => return false,
            },
            _ if e.is_command('d') => self.copy_chosen(tx),
            _ if e.is_command(']') => self.pile(true, tx),
            _ if e.is_command('[') => self.pile(false, tx),
            _ => return false,
        }
        true
    }
}

pub fn around_all(rects: &[Rect]) -> Rect {
    let corners: Vec<[f32; 2]> = rects.iter().flat_map(|[x, y, w, h]| [[*x, *y], [x + w, y + h]]).collect();
    bengkel_model::around(&corners)
}
