//! The starter packs: a look at each, and adding one to what someone has.

use bengkel_kit::{face, icons, lift, rim, theme::*, tool};
use bengkel_model::{Desk, Ids, PACKS};
use rune::{El, Icon, Tx, col, el, icon, memo, row, text};

use crate::camera::{Place, READABLE, Rect};
use crate::ground;
use crate::places::At;
use crate::state::State;
use crate::things::{PAD, corners, from_afar, made_of};

/// How tall the picture of a pack is.
const PICTURE: f32 = 216.0;
/// From this width on two packs lie side by side.
const TWO: f32 = 720.0;
const GAP: f32 = 16.0;

impl State {
    /// What is in each, for as long as someone looks at them.
    pub fn look_at_packs(&mut self) {
        if self.here.at != At::Packs {
            self.look.packs.clear();
        } else if self.look.packs.is_empty() {
            self.look.packs = PACKS.iter().map(|pack| pack.make(&mut Ids::new(1))).collect();
        }
    }

    pub fn add_pack(&mut self, which: usize, tx: &mut Tx) {
        let Some(pack) = PACKS.get(which) else { return };
        self.finish(tx);
        self.picked = None;
        let rect = self.board.add_pack(pack, self.camera.middle());
        // The keyboard goes on from its first thing.
        self.current = self.first_in(rect).map(|(id, _)| id).or(self.current);
        self.changed(tx);
        self.go_to(At::Board, tx);
        if self.camera.view() == [0.0; 2] {
            self.show_next = Some(rect);
        } else {
            self.cover(); // nothing is in hand any more
            self.go(self.place_of(rect), tx);
        }
        self.tell(format!("{} is on your board", pack.name), true, tx);
    }

    /// The topmost thing in a part of the board, and of those the leftmost.
    fn first_in(&self, [x, y, w, h]: Rect) -> Option<(bengkel_model::Id, Rect)> {
        let inside = |[ix, iy, ..]: Rect| ix >= x && iy >= y && ix <= x + w && iy <= y + h;
        self.board.desk().items.iter().map(|i| (i.id, i.rect())).filter(|(_, rect)| inside(*rect))
            .min_by(|(_, a), (_, b)| a[1].total_cmp(&b[1]).then(a[0].total_cmp(&b[0])))
    }

    /// All of a pack where that can be read, or else its first thing.
    pub fn place_of(&self, rect: Rect) -> Place {
        let whole = self.camera.fitted(rect, 16.0, 1.0);
        match self.first_in(rect).filter(|_| whole.zoom < READABLE) {
            Some((_, first)) => self.camera.fitted(first, 12.0, 1.0),
            None => whole,
        }
    }
}

pub fn packs(s: &State, room: f32) -> El {
    let side = if room < 560.0 { 16.0 } else { 28.0 };
    let wide = (room - 2.0 * side).min(1040.0);
    let two = wide >= TWO;
    let w = if two { (wide - GAP) / 2.0 } else { wide };
    let cards: Vec<El> = s.look.packs.iter().enumerate()
        .map(|(i, desk)| memo(format!("pack-{}", PACKS[i].key), (w.to_bits(), look()), || card(i, desk, w))).collect();
    let top = col().w_full().gap(6.0).pb(8.0)
        .child(text("Starter packs").font(PAGE_TITLE).color(ink()).role("heading").level(2))
        .child(text("Each one adds a few widgets, databases and pages to what you have. Nothing you made is replaced, and one Undo takes all of it back.")
            .font(FIELD.lh(24.0)).color(ink_2()).wrap().max_w(640.0));
    col().key("packs").w_full().h_full().scroll(Default::default()).scroll_margin_sides([16.0, 0.0, 24.0, 0.0])
        .child(col().w_full().items_center().child(
            col().w(wide).pt(12.0).pb(48.0).gap(GAP).child(top)
                .child(row().w_full().flex_wrap().gap(GAP).children(cards))))
}

fn card(i: usize, desk: &Desk, w: f32) -> El {
    let pack = &PACKS[i];
    let inner = w - 2.0 * PAD;
    let names = |all: Vec<&str>| all.join(", ");
    let line = |i: &'static Icon, what: &'static str, all: Vec<&str>| {
        row().w_full().gap(10.0)
            .child(icon(i, 18.0).color(muted()))
            .child(text(format!("{} {what}: {}", all.len(), names(all))).font(WORDS.lh(20.0)).color(ink_2()).wrap()
                .grow(1.0).min_w(0.0))
    };
    let add = tool(format!("add-pack-{}", pack.key), format!("Add {} to my board", pack.name)).w_full()
        .fill(green().alpha(0.14)).hover_fill(green().alpha(0.24))
        .child(icon(&icons::PLUS, 18.0).color(green()))
        .child(text("Add to my board").font(CARD_TITLE).color(green()))
        .on_press(move |s: &mut State, tx: &mut Tx| s.add_pack(i, tx));
    rim(face(lift(col().key(format!("pack-{}", pack.key))), panel())).role("group").label(pack.name).w(w).padding(PAD)
        .gap(14.0).radius(corners())
        .child(picture(desk, [inner, PICTURE]))
        .child(col().w_full().gap(4.0)
            .child(text(pack.name).font(TITLE).color(ink()).role("heading").level(3))
            .child(text(pack.about).font(WORDS.lh(20.0)).color(ink_2()).wrap().w_full()))
        .child(col().w_full().gap(8.0).grow(1.0)
            .child(line(&icons::BOARD, "things on the board", desk.items.iter().map(|i| i.title()).collect()))
            .child(line(&icons::TABLE, "databases", desk.tables.iter().map(|t| t.name.as_str()).collect()))
            // The first one only leads to the others.
            .child(line(&icons::PAGE, "pages to fill in", desk.pages.iter().skip(1).map(|p| p.title.as_str()).collect())))
        .child(add)
}

/// How a pack lies on the board, small.
fn picture(desk: &Desk, [w, h]: [f32; 2]) -> El {
    let [x, y, dw, dh] = desk.bounds().unwrap_or([0.0, 0.0, 1.0, 1.0]);
    let zoom = ((w - 28.0) / dw).min((h - 28.0) / dh);
    let [left, top] = [(w - dw * zoom) / 2.0, (h - dh * zoom) / 2.0];
    let things = desk.items.iter().map(|item| {
        let [ix, iy, iw, ih] = item.rect();
        el().absolute(ix - x, iy - y).size(iw, ih).padding(PAD).radius(corners() * 1.4).fill(made_of(item)).border(2.0, line_2())
            .child(from_afar(item))
    });
    el().key("picture").size(w, h).radius(corners().min(10.0)).fill(ground::first()).clip_rounded(corners().min(10.0)).a11y_hidden().inert()
        .child(el().absolute(left, top).size(1.0, 1.0).origin(0.0, 0.0).scale(zoom).children(things))
}
