//! What is drawn on the board looks like: words, shapes, arrows, frames, and lines drawn by hand. How they are
//! made is in `draw.rs`.

use bengkel_kit::{glow, theme::*};
use bengkel_model::{Big, Form, Id, Ink, Item, Tips, What, around, way};
use rune::{Align, Color, Cursor, El, LineCap, Path, Shape, TextStyle, Tx, canvas, col, el, memo, row, text, text_input};

use crate::camera::Rect;
use crate::draw::handles;
use crate::hands;
use crate::menus;
use crate::scene::Detail;
use crate::state::{Part, State, Writing, item_key};
use crate::things::{corners, soft_line, spoken};

type Point = [f32; 2];

/// How wide an arrow is, and a shape's edge.
pub const LINE: f32 = 2.5;
/// Around a line, so that its ends and its points aren't cut off.
const SPARE: f32 = 24.0;
/// A frame's name lies on top of it.
const NAME: f32 = 34.0;

fn named(ink: Ink) -> Color {
    match ink {
        Ink::Plain => self::ink(),
        Ink::Red => red(),
        Ink::Amber => amber(),
        Ink::Green => leaf(),
        Ink::Blue => blue(),
        Ink::Violet => violet(),
        Ink::Pink => pink(),
    }
}

/// On the ground itself. A mat and a floor are dark where the paper on them is bright.
pub fn on_ground(ink: Ink) -> Color {
    let color = dark(|| named(ink));
    match look() {
        Look::Bench | Look::Kopitiam => color.mix(Color::WHITE, 0.36),
        _ => color,
    }
}

/// On a card or a note.
pub fn on_paper(ink: Ink) -> Color {
    named(ink)
}

/// What a shape is filled with: paper, with some of its colour.
pub fn filled(ink: Ink) -> Color {
    let paper = solid(panel());
    match ink {
        Ink::Plain => paper,
        // Paper takes the bright shade, as cards do: the dark one would only make it grey.
        _ if look().is_paper() => paper.mix(bright(ink), 0.42),
        _ => paper.mix(Color { a: 1.0, ..named(ink) }, 0.035),
    }
}

/// The shade that shines in the dark, whatever the look is.
fn bright(ink: Ink) -> Color {
    wearing(Look::Kracked, || named(ink))
}

/// A marker's own shade: on bright ground as bright as a real one's.
fn marked(ink: Ink, color: Color) -> Color {
    if look() == Look::Paper && ink != Ink::Plain { bright(ink).alpha(0.62) } else { color.alpha(0.46) }
}

pub fn words_font(big: Big) -> TextStyle {
    match big {
        Big::Small => FIELD.lh(24.0),
        Big::Medium => TextStyle { size: 24.0, ..TITLE }.lh(32.0),
        Big::Large => TextStyle { size: 40.0, ..TITLE }.lh(48.0),
        Big::Huge => TextStyle { size: 72.0, ..TITLE }.lh(80.0),
    }
}

/// The colour of something drawn. Where bright paper lies on dark ground, that depends on what is under it.
pub fn color_of(s: &State, item: &Item) -> Color {
    let ink = item.what.ink().unwrap_or_default();
    if matches!(look(), Look::Bench | Look::Kopitiam) && lies_on_paper(s, item) { on_paper(ink) } else { on_ground(ink) }
}

fn lies_on_paper(s: &State, item: &Item) -> bool {
    if matches!(item.what, What::Arrow { .. }) {
        return false;
    }
    let [x, y, w, h] = item.rect();
    let line = item.drawn_line();
    // A line in many places at once is on paper when most of it is.
    let places: Vec<Point> = if line.is_empty() { vec![[x + w / 2.0, y + h / 2.0]] } else { line.iter().step_by(line.len().div_ceil(12)).copied().collect() };
    let desk = s.board.desk();
    let papers: Vec<_> = desk.items.iter().take_while(|i| i.id != item.id)
        .filter(|i| !i.what.is_line() && !matches!(i.what, What::Frame { .. } | What::Words { .. }))
        .map(|i| i.rect())
        .filter(|p| p[0] < x + w && p[0] + p[2] > x && p[1] < y + h && p[1] + p[3] > y)
        .collect();
    let on = places.iter().filter(|at| papers.iter().any(|[x, y, w, h]| at[0] >= *x && at[0] <= x + w && at[1] >= *y && at[1] <= y + h)).count();
    2 * on > places.len()
}

// ---- Lines -----------------------------------------------------------------------------------

/// A curve through all the points of a line drawn by hand, however far apart they are.
fn smooth(points: &[Point]) -> Vec<Point> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let long = |a: Point, b: Point| (b[0] - a[0]).hypot(b[1] - a[1]).max(0.001);
    // Which way it goes at each point: between the ways to both neighbours, more like the way to the nearer one.
    let mut ways: Vec<Point> = points.windows(3).map(|p| {
        let (before, after) = (long(p[0], p[1]), long(p[1], p[2]));
        [0, 1].map(|k| ((p[1][k] - p[0][k]) / before * after + (p[2][k] - p[1][k]) / after * before) / (before + after))
    }).collect();
    let end = |a: Point, b: Point| [0, 1].map(|k| (b[k] - a[k]) / long(a, b));
    ways.insert(0, end(points[0], points[1]));
    ways.push(end(points[points.len() - 2], points[points.len() - 1]));
    let mut line = vec![points[0]];
    for (p, way) in points.windows(2).zip(ways.windows(2)) {
        let far = long(p[0], p[1]);
        let parts = (far / 4.0).ceil().clamp(1.0, 16.0) as usize;
        for n in 1..=parts {
            let t = n as f32 / parts as f32;
            let (t2, t3) = (t * t, t * t * t);
            line.push([0, 1].map(|k| {
                (2.0 * t3 - 3.0 * t2 + 1.0) * p[0][k] + (t3 - 2.0 * t2 + t) * far * way[0][k]
                    + (3.0 * t2 - 2.0 * t3) * p[1][k] + (t3 - t2) * far * way[1][k]
            }));
        }
    }
    line
}

/// A pen is solid, and a marker lets through what is under it.
pub fn hand_color(ink: Ink, marker: bool, color: Color) -> Color {
    if marker { marked(ink, color) } else { color }
}

/// A line drawn by hand.
pub fn hand_line(shape: Shape, points: &[Point], wide: f32, color: Color) -> Shape {
    match points {
        [] => shape,
        [p] => shape.rounded_rect([p[0] - wide / 2.0, p[1] - wide / 2.0, wide, wide], wide / 2.0, color),
        _ => {
            let line = smooth(points);
            // Filled as one area, a line that crosses itself isn't darker there.
            shape.stroke_with(line, false, wide, LineCap::Round, color)
        }
    }
}

/// An arrow along `line`, and the points at its ends.
pub fn arrow_line(shape: Shape, line: &[Point], wide: f32, tips: Tips, color: Color) -> Shape {
    let [.., before, last] = line else { return shape };
    let point = |shape: Shape, to: Point, from: Point| {
        let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
        let long = dx.hypot(dy).max(0.001);
        let ([ux, uy], size) = ([dx / long, dy / long], wide * 4.4);
        let wing = |side: f32| [to[0] - ux * size - uy * size * 0.62 * side, to[1] - uy * size + ux * size * 0.62 * side];
        shape.stroke_with(vec![wing(1.0), to, wing(-1.0)], false, wide, LineCap::Round, color)
    };
    // The last piece of a curve is too short to tell where it comes from.
    let from = |mut line: Box<dyn Iterator<Item = &Point> + '_>, end: Point| {
        line.find(|p| (p[0] - end[0]).hypot(p[1] - end[1]) > wide * 4.0).copied()
    };
    let shape = shape.stroke_with(line.to_vec(), false, wide, LineCap::Round, color);
    let shape = if tips == Tips::None { shape } else { point(shape, *last, from(Box::new(line.iter().rev()), *last).unwrap_or(*before)) };
    if tips == Tips::Both { point(shape, line[0], from(Box::new(line.iter()), line[0]).unwrap_or(line[1])) } else { shape }
}

/// The way an arrow takes, with things where they are on screen: words may be taller than the board knows.
pub fn way_of(s: &State, item: &Item, moved: Point) -> Option<Vec<Point>> {
    let What::Arrow { from, to, bend, .. } = &item.what else { return None };
    let desk = s.board.desk();
    let along = s.draw.moving.contains(&item.id);
    let [from, to] = [from, to].map(|end| {
        let by = if along && end.on.is_none() { moved } else { [0.0; 2] };
        bengkel_model::End { at: [0, 1].map(|i| end.at[i] + by[i].round() as i32), ..*end }
    });
    Some(way(&from, &to, *bend, |id| {
        let item = desk.get(id).filter(|i| !i.what.is_line())?;
        let [x, y, w, h] = s.rect_of(item);
        let [dx, dy] = if s.draw.moving.contains(&id) { moved } else { [0.0; 2] };
        Some([x + dx, y + dy, w, h])
    }))
}

/// The points of an arrow or a line drawn by hand.
pub fn line_of(s: &State, item: &Item) -> Vec<Point> {
    way_of(s, item, [0.0; 2]).unwrap_or_else(|| item.drawn_line())
}

fn half_way(line: &[Point]) -> Point {
    let long = |w: &[Point]| (w[0][0] - w[1][0]).hypot(w[0][1] - w[1][1]);
    let mut left = line.windows(2).map(long).sum::<f32>() / 2.0;
    for w in line.windows(2) {
        let this = long(w);
        if this >= left && this > 0.0 {
            return [0, 1].map(|i| w[0][i] + (w[1][i] - w[0][i]) * left / this);
        }
        left -= this;
    }
    line.first().copied().unwrap_or_default()
}

/// An arrow or a line drawn by hand. The pointer finds it by how close it is (`draw.rs`), so nothing under its
/// rectangle is out of reach; the keyboard finds it at its middle.
fn line(s: &State, item: &Item, n: usize, of: usize, picked: bool, current: bool, many: bool) -> El {
    let points = line_of(s, item);
    let (color, wrote) = (color_of(s, item), s.writes_in(item.id));
    let (moves, pulled) = (s.draw.moving.contains(&item.id), s.draw.pulled.contains(&item.id));
    // An arrow is somewhere else when what it joins is.
    let place: Vec<u32> = if matches!(item.what, What::Arrow { .. }) { points.iter().flatten().map(|v| v.to_bits()).collect() } else { Vec::new() };
    let key = (item, place, picked, current, many, moves, pulled, wrote, (n, of, look(), dark(look)));
    memo(format!("line-{}", item.id), key, || line_there(s, item, points, color, [picked, current, many, moves, pulled, wrote], (n, of)))
}

fn line_there(s: &State, item: &Item, points: Vec<Point>, color: Color, [picked, current, many, moves, pulled, wrote]: [bool; 6], (n, of): (usize, usize)) -> El {
    let [x, y, w, h] = around(&points);
    let [x, y, w, h] = [x - SPARE, y - SPARE, w + 2.0 * SPARE, h + 2.0 * SPARE];
    let here: Vec<Point> = points.iter().map(|p| [p[0] - x, p[1] - y]).collect();
    let (id, [mx, my]) = (item.id, half_way(&here));
    let mut shape = Shape::new();
    if picked {
        // A light around it, wide enough to be seen on any ground.
        let wide = if let What::Stroke { wide, .. } = item.what { f32::from(wide) } else { LINE };
        shape = hand_line(shape, &here, wide + 9.0, dark(green_bright).alpha(0.38));
    }
    let shape = match &item.what {
        What::Arrow { tips, .. } => arrow_line(shape, &here, LINE, *tips, color),
        What::Stroke { wide, marker, ink, .. } => hand_line(shape, &here, f32::from(*wide), hand_color(*ink, *marker, color)),
        _ => shape,
    };
    let own = item_key(id);
    let e = el().key(format!("line-{id}")).absolute(x, y).size(w, h);
    let e = if moves && !matches!(item.what, What::Arrow { .. }) { e.live_offset(&s.nudge) } else { e };
    // While the things it joins move, `draw.rs` draws it.
    let shape = if pulled { Shape::new() } else { shape };
    let label = item.text().filter(|t| !t.trim().is_empty() && !wrote && !pulled).map(|words| {
        el().absolute(mx - 120.0, my - 40.0).size(240.0, 80.0).center().inert()
            .child(text(words.to_string()).font(WORDS).color(dark(ink)).align(Align::Center).max_lines(3)
                .px(8.0).py(3.0).radius(8.0).fill(dark(|| solid(panel()))).max_w(240.0))
    });
    let button = el().key(own.clone()).absolute(mx - 1.0, my - 1.0).size(2.0, 2.0).role("button").checked(picked)
        .label(spoken(s, item)).position_in_set(n, of).focusable(true).tab_index(if current { 0 } else { -1 }).press_on_return()
        .on_press(move |s: &mut State, tx: &mut Tx| s.press(id, tx))
        // A hand that takes the line exactly here takes the line, too.
        .pointer_buttons(hands::buttons()).on_drag(move |s: &mut State, d, tx| s.drag_item(id, d, tx))
        .on_key(move |s: &mut State, e, tx| s.item_key(id, e, tx))
        .on_secondary_press_local(move |s: &mut State, p, tx| s.click_menu(Some(id), p, tx));
    let ring = el().absolute(0.0, 0.0).w_full().h_full().radius(8.0).inert().focus_ring_for(own, 2.0, -2.0, dark(green_bright));
    let e = e.child(canvas(shape).absolute(0.0, 0.0).w_full().h_full().inert()).child(ring).children(label).child(button);
    if !picked || many || item.locked {
        return e;
    }
    match &item.what {
        What::Arrow { .. } => {
            let (first, last) = (here[0], here[here.len() - 1]);
            // While one of them is pulled neither is to be seen, but the hand still holds it.
            let shown = if pulled { 0.0 } else { 1.0 };
            e.child(knob("from", first, id, false).opacity(shown)).child(knob("to", last, id, true).opacity(shown))
        }
        _ => e.child(corner(id, [w - SPARE, h - SPARE])),
    }
}

/// What an end of an arrow is taken by.
fn knob(key: &'static str, [x, y]: Point, id: Id, to: bool) -> El {
    el().key(key).absolute(x - 22.0, y - 22.0).size(44.0, 44.0).cursor(Cursor::Crosshair).a11y_hidden().center()
        .on_drag(move |s: &mut State, d, tx| s.drag_end(id, to, d, tx))
        .child(el().size(14.0, 14.0).radius(7.0).fill(solid(raised())).border(2.5, green()))
}

/// The knob something is made larger or smaller by.
pub fn corner(id: Id, [w, h]: Point) -> El {
    el().key("corner").absolute(w - 22.0, h - 22.0).size(44.0, 44.0).cursor(Cursor::ResizeNwse).a11y_hidden().center()
        .on_drag(move |s: &mut State, d, tx| s.resize_item(id, d, tx))
        .child(el().size(16.0, 16.0).radius(8.0).fill(solid(raised())).border(2.0, green()))
}

// ---- Shapes ------------------------------------------------------------------------------------

fn corners_of(form: Form, [w, h]: Point) -> Option<Path> {
    let points: Vec<Point> = match form {
        Form::Box | Form::Round => return None,
        Form::Circle => (0..64).map(|i| {
            let a = i as f32 / 64.0 * std::f32::consts::TAU;
            [w / 2.0 * (1.0 + a.cos()), h / 2.0 * (1.0 + a.sin())]
        }).collect(),
        Form::Diamond => vec![[w / 2.0, 0.0], [w, h / 2.0], [w / 2.0, h], [0.0, h / 2.0]],
        Form::Triangle => vec![[w / 2.0, 0.0], [w, h], [0.0, h]],
        Form::Hexagon => {
            let cut = (w / 4.0).min(h / 2.0);
            vec![[cut, 0.0], [w - cut, 0.0], [w, h / 2.0], [w - cut, h], [cut, h], [0.0, h / 2.0]]
        }
    };
    Some(Path::new().polygon(points))
}

/// `form` as large as `size`, with its edge inside.
pub fn form_shape(shape: Shape, [x, y]: Point, [w, h]: Point, form: Form, wide: f32, edge: Color, fill: Color) -> Shape {
    let inset = wide / 2.0;
    let size = [(w - wide).max(1.0), (h - wide).max(1.0)];
    match corners_of(form, size) {
        Some(path) => {
            let path = moved(&path, [x + inset, y + inset]);
            shape.fill_path(&path, fill).stroke_path(&path, wide, LineCap::Round, edge)
        }
        None => {
            let r = if form == Form::Round { h.min(w) / 2.0 } else { corners().min(h / 2.0) };
            let shape = shape.rounded_rect([x, y, w, h], r, edge);
            shape.rounded_rect([x + wide, y + wide, w - 2.0 * wide, h - 2.0 * wide], (r - wide).max(0.0), fill)
        }
    }
}

fn moved(path: &Path, [x, y]: Point) -> Path {
    path.subpaths.iter().fold(Path::new(), |all, sub| all.polygon(sub.points.iter().map(|p| [p[0] + x, p[1] + y]).collect::<Vec<_>>()))
}

/// How much of a shape its words may take, from the middle out.
fn room_in(form: Form) -> Point {
    match form {
        Form::Box => [0.9, 0.9],
        Form::Round => [0.82, 0.8],
        Form::Circle => [0.7, 0.7],
        Form::Diamond => [0.54, 0.5],
        Form::Triangle => [0.5, 0.46],
        Form::Hexagon => [0.72, 0.8],
    }
}

fn in_shape(form: Form, [w, h]: Point, words: El) -> El {
    let [part_w, part_h] = room_in(form);
    let (rw, rh) = (w * part_w, h * part_h);
    // A triangle is wide where it is low.
    let top = if form == Form::Triangle { h - rh - 8.0 } else { (h - rh) / 2.0 };
    col().absolute((w - rw) / 2.0, top).size(rw, rh).center().child(words)
}

// ---- All of them -------------------------------------------------------------------------------

/// The part every one of these shares that lies there as a rectangle.
pub fn shell(s: &State, item: &Item, [x, y, w, h]: Rect, n: usize, of: usize, picked: bool, current: bool) -> El {
    let id = item.id;
    let e = el().key(item_key(id)).absolute(x, y).w(w).cursor(Cursor::Pointer).role("button").checked(picked).label(spoken(s, item))
        .position_in_set(n, of).focusable(true).tab_index(if current { 0 } else { -1 }).press_on_return()
        .pointer_buttons(hands::buttons())
        .on_press(move |s: &mut State, tx: &mut Tx| s.press(id, tx))
        .on_drag(move |s: &mut State, d, tx| s.drag_item(id, d, tx))
        .on_key(move |s: &mut State, e, tx| s.item_key(id, e, tx))
        .on_secondary_press_local(move |s: &mut State, p, tx| s.click_menu(Some(id), p, tx));
    let e = if matches!(item.what, What::Words { .. }) { e } else { e.h(h) };
    let e = menus::held(e, Some(id));
    if s.draw.moving.contains(&id) { e.live_offset(&s.nudge) } else { e }
}

pub fn drawn(s: &State, item: &Item, n: usize, of: usize) -> El {
    let (id, detail) = (item.id, s.scene.detail);
    if let Some(w) = s.writing.as_ref().filter(|w| w.id == id && !item.what.is_line()) {
        return open(s, item, w);
    }
    let picked = s.is_chosen(id);
    let (current, many) = (s.current == Some(id), !s.many.is_empty());
    if item.what.is_line() {
        let e = line(s, item, n, of, picked, current, many);
        return match s.writing.as_ref().filter(|w| w.id == id) {
            Some(w) => e.child(label_field(s, item, w)),
            None => e,
        };
    }
    let rect = s.rect_of(item);
    let paper = lies_on_paper(s, item);
    let moves = s.draw.moving.contains(&id);
    memo(item_key(id), (item, picked, current, many, moves, detail as u8, (n, of, look(), hands::right_drags(), paper)), || {
        let e = shell(s, item, rect, n, of, picked, current);
        let alone = picked && !many && !item.locked;
        // Words and shapes can have an arrow pulled out of them, like everything that lies there.
        let pulls = if alone && !matches!(item.what, What::Frame { .. }) { handles(id, [rect[2], rect[3]]) } else { Vec::new() };
        let e = e.children(pulls);
        let knob = alone.then(|| corner(id, [rect[2], rect[3]]));
        match &item.what {
            What::Words { text: words, big, .. } => {
                let far = match big {
                    Big::Small | Big::Medium => detail != Detail::Full,
                    Big::Large => detail == Detail::Blocks,
                    Big::Huge => false,
                };
                words_on_board(e, item, words, *big, far, picked, color_of(s, item)).children(knob)
            }
            What::Shape { form, text: words, ink } => {
                let wide = if picked { 4.0 } else { LINE };
                let edge = if picked { green() } else { on_paper(*ink) };
                let e = e.shape(form_shape(Shape::new(), [0.0; 2], item.size, *form, wide, edge, filled(*ink)));
                let words = (!words.trim().is_empty()).then(|| in_shape(*form, item.size, shape_words(words, item.size, *form, detail)));
                // A glow is square, so only a square one has it.
                if picked && *form == Form::Box { glow(e, green(), 30.0) } else { e }.children(words).children(knob)
            }
            What::Frame { title } => frame(e, item, title, detail, picked).children(knob),
            _ => e,
        }
    })
}

fn shape_words(words: &str, size: Point, form: Form, detail: Detail) -> El {
    if detail != Detail::Full {
        let w = (words.chars().count() as f32 * 7.0).clamp(24.0, size[0] * room_in(form)[0]);
        return canvas(soft_line(Shape::new(), [0.0, 0.0], w, 10.0, ink_2().alpha(0.35))).size(w, 10.0);
    }
    let lines = (size[1] * room_in(form)[1] / 21.0).floor().max(1.0) as usize;
    text(words.to_string()).font(CARD_TITLE.lh(21.0)).color(ink()).align(Align::Center).w_full().max_lines(lines)
}

fn words_on_board(e: El, item: &Item, words: &str, big: Big, far: bool, picked: bool, color: Color) -> El {
    let (id, font) = (item.id, words_font(big));
    // How tall they really are, only the letters can tell. That stays here: another device may have others.
    let e = e.on_layout_tx(move |s: &mut State, [_, _, _, h], tx| s.words_are(id, h, tx)).min_h(font.size * 1.2)
        .radius(6.0).outline(if picked { 2.0 } else { 0.0 }, 6.0, dark(green));
    if far {
        let long = (words.chars().count() as f32 * font.size * 0.5).clamp(font.size, item.size[0]);
        return e.h(item.size[1]).child(canvas(soft_line(Shape::new(), [0.0, font.size * 0.4], long, font.size * 0.5, color.alpha(0.45))).w_full().h_full().inert());
    }
    e.child(text(words.to_string()).font(font).color(color).w_full().wrap())
}

/// A frame's own part of the board stays free for the hand: only its name takes it.
fn frame(e: El, item: &Item, title: &str, detail: Detail, picked: bool) -> El {
    let id = item.id;
    let [w, h] = item.size;
    // From afar its name is all there is to read.
    let (font, tall) = if detail == Detail::Blocks { (TextStyle { size: 44.0, ..TITLE }, 64.0) } else { (CARD_TITLE, NAME) };
    let name = if title.trim().is_empty() { "Frame" } else { title.trim() };
    e.key(item_key(id)).absolute(item.at[0], item.at[1] - tall).h(tall).w(w.min(name.chars().count() as f32 * font.size * 0.62 + 24.0)).items_center()
        .child(text(name.to_string()).font(font).color(if picked { dark(green) } else { dark(ink) }).truncate().px(4.0).inert())
        .child(area(w, h, picked).absolute(0.0, tall))
}

fn area(w: f32, h: f32, picked: bool) -> El {
    let edge = if picked { dark(green) } else { dark(ink).alpha(0.4) };
    el().size(w, h).radius(10.0).fill(dark(ink).alpha(0.05)).border(if picked { 3.0 } else { 1.5 }, edge).inert()
}

// ---- Being written in ----------------------------------------------------------------------------

pub fn field(w: &Writing, part: Part, name: &str, hint: &'static str, font: TextStyle, color: Color) -> El {
    let blank = rune::TextEdit::new("");
    text_input(w.edit(part).unwrap_or(&blank), font).key(part.key()).label(name.to_string()).placeholder(hint, color.alpha(0.65))
        .color(color).caret(color, color.alpha(0.3)).w_full().autocorrect(true).fill(Color::TRANSPARENT)
        .on_edit_opt(move |s: &mut State| s.writing.as_mut()?.part(part))
        .on_input_change(move |s: &mut State, tx| s.wrote(part, tx))
}

fn open(s: &State, item: &Item, w: &Writing) -> El {
    let (id, [x, y, wide, h]) = (item.id, s.rect_of(item));
    let e = el().key(item_key(id)).absolute(x, y).w(wide).role("group").label(spoken(s, item))
        .on_escape(|s: &mut State, tx| { s.put_down(tx); });
    match &item.what {
        What::Words { big, .. } => {
            let input = field(w, Part::Text, "Text", "Write something", words_font(*big), color_of(s, item)).return_inserts_newline(true);
            e.radius(6.0).outline(2.0, 6.0, dark(green)).on_layout_tx(move |s: &mut State, [_, _, _, h], tx| s.words_are(id, h, tx)).child(input)
        }
        What::Shape { form, ink, .. } => {
            let shape = form_shape(Shape::new(), [0.0; 2], item.size, *form, 4.0, green(), filled(*ink));
            let input = field(w, Part::Text, "Text in the shape", "Write", TextStyle { size: 16.0, ..CARD_TITLE }.lh(21.0), self::ink()).align(Align::Center).return_inserts_newline(true);
            e.h(h).shape(shape).child(in_shape(*form, item.size, input))
        }
        _ => {
            let input = field(w, Part::Title, "Name of the frame", "Name", TextStyle { size: 16.0, ..CARD_TITLE }, dark(ink)).single_line().h(36.0).px(8.0)
                .radius(8.0).fill(dark(|| solid(panel()))).border(2.0, dark(green)).max_w(360.0)
                .on_submit(|s: &mut State, tx| { s.put_down(tx); });
            e.absolute(x, y - 42.0).h(h + 42.0).child(input).child(area(wide, h, true).absolute(0.0, 42.0))
        }
    }
}

/// The words on an arrow, while they are being written.
fn label_field(s: &State, item: &Item, w: &Writing) -> El {
    let points = line_of(s, item);
    let ([x, y, ..], [mx, my]) = (around(&points), half_way(&points));
    row().key("label-field").absolute(mx - x + SPARE - 110.0, my - y + SPARE - 20.0).w(220.0)
        .on_escape(|s: &mut State, tx| { s.put_down(tx); })
        .child(field(w, Part::Text, "Words on the arrow", "Write", FIELD, dark(ink)).single_line().align(Align::Center).h(40.0).px(10.0)
            .radius(10.0).fill(dark(|| solid(panel()))).border(2.0, dark(green))
            .on_submit(|s: &mut State, tx| { s.put_down(tx); }))
}

/// For buttons: the form, small.
pub fn form_icon(form: Form, color: Color) -> El {
    let size = if matches!(form, Form::Box | Form::Round) { [19.0, 14.0] } else { [18.0, 18.0] };
    canvas(form_shape(Shape::new(), [0.0; 2], size, form, 1.7, color, Color::TRANSPARENT)).size(size[0], size[1])
}

#[cfg(test)]
mod tests {
    use super::{Point, smooth};

    #[test]
    fn a_line_has_no_kinks_where_its_points_are_uneven() {
        // Kept points of a wave: some close together, some far apart.
        let points: Vec<Point> = [0.0, 3.0, 5.0, 30.0, 33.0, 70.0, 74.0, 76.0, 120.0, 150.0, 152.0].map(|x: f32| [x, 40.0 * (x / 22.0).sin()]).to_vec();
        let line = smooth(&points);
        for p in &points {
            assert!(line.iter().any(|q| (q[0] - p[0]).hypot(q[1] - p[1]) < 0.01), "misses {p:?}");
        }
        let turns = line.windows(3).map(|p| {
            let way = |a: Point, b: Point| (b[1] - a[1]).atan2(b[0] - a[0]);
            let turn = (way(p[1], p[2]) - way(p[0], p[1])).abs();
            turn.min(std::f32::consts::TAU - turn)
        });
        assert!(turns.fold(0.0, f32::max) < 0.45);
    }
}
