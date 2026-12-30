//! What is drawn on the board: words and shapes straight on it, arrows from one thing to another, frames
//! around things, and lines drawn by hand.

use serde::{Deserialize, Serialize};

use crate::{Desk, Id, Item, What};

macro_rules! choices {
    ($($(#[$doc:meta])* $name:ident { $first:ident, $($more:ident),* })*) => {
        $($(#[$doc])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "lowercase")]
        pub enum $name { #[default] $first, $($more),* }

        impl $name {
            pub const ALL: &'static [$name] = &[$name::$first, $($name::$more),*];
        })*
    };
}

// Their names are in people's files: add to them, but never change one.
choices! {
    /// What something is drawn in. Each look has its own shade of it.
    Ink { Plain, Red, Amber, Green, Blue, Violet, Pink }
    /// How large words are.
    Big { Small, Medium, Large, Huge }
    Form { Box, Round, Circle, Diamond, Triangle, Hexagon }
    /// The way an arrow takes.
    Bend { Curve, Straight, Corner }
    /// Which ends of an arrow have a point.
    Tips { End, Both, None }
}

/// One end of an arrow: fixed to a thing, or loose on the board.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct End {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<Id>,
    /// Where it is while it is loose, or once the thing it was fixed to is gone.
    pub at: [i32; 2],
}

type Point = [f32; 2];
type Rect = [f32; 4];

/// Free between an arrow and what it is fixed to.
const APART: f32 = 6.0;
/// Hand-drawn lines are kept in tenths of a point.
const FINE: f32 = 10.0;

impl End {
    pub fn loose(at: Point) -> End {
        End { on: None, at: whole(at) }
    }

    pub fn fixed(on: Id, at: Point) -> End {
        End { on: Some(on), at: whole(at) }
    }

    fn point(&self) -> Point {
        self.at.map(|v| v as f32)
    }
}

fn whole(at: Point) -> [i32; 2] {
    at.map(|v| v.round() as i32)
}

/// The way an arrow takes from one thing to the other, wherever these are now. `rect_of` says where.
pub fn way(from: &End, to: &End, bend: Bend, rect_of: impl Fn(Id) -> Option<Rect>) -> Vec<Point> {
    let rects = [from, to].map(|end| end.on.and_then(&rect_of));
    let middle = [(from, rects[0]), (to, rects[1])]
        .map(|(end, rect)| rect.map_or(end.point(), |[x, y, w, h]| [x + w / 2.0, y + h / 2.0]));
    let [(a, out_a), (b, out_b)] = [0, 1].map(|i| {
        let [w, h] = rects[i].map_or([1.0; 2], |[_, _, w, h]| [w.max(1.0), h.max(1.0)]);
        let ([x, y], [tx, ty]) = (middle[i], middle[1 - i]);
        let (dx, dy) = (tx - x, ty - y);
        // Out of the side that faces the other end.
        let out = if dx.abs() * h >= dy.abs() * w { [dx.signum(), 0.0] } else { [0.0, dy.signum()] };
        let off = |i: usize| rects[i].map_or(0.0, |_| APART);
        ([x + out[0] * (w / 2.0 * edge(rects[i]) + off(i)), y + out[1] * (h / 2.0 * edge(rects[i]) + off(i))], out)
    });
    match bend {
        Bend::Straight => vec![a, b],
        Bend::Corner => match (out_a[1] == 0.0, out_b[1] == 0.0) {
            (true, true) => {
                let x = (a[0] + b[0]) / 2.0;
                vec![a, [x, a[1]], [x, b[1]], b]
            }
            (false, false) => {
                let y = (a[1] + b[1]) / 2.0;
                vec![a, [a[0], y], [b[0], y], b]
            }
            (true, false) => vec![a, [b[0], a[1]], b],
            (false, true) => vec![a, [a[0], b[1]], b],
        },
        Bend::Curve => {
            const PARTS: usize = 24;
            let reach = ((a[0] - b[0]).hypot(a[1] - b[1]) * 0.42).min(180.0);
            let c = [a[0] + out_a[0] * reach, a[1] + out_a[1] * reach];
            let d = [b[0] + out_b[0] * reach, b[1] + out_b[1] * reach];
            (0..=PARTS).map(|i| {
                let t = i as f32 / PARTS as f32;
                let u = 1.0 - t;
                [0, 1].map(|i| u * u * u * a[i] + 3.0 * u * u * t * c[i] + 3.0 * u * t * t * d[i] + t * t * t * b[i])
            }).collect()
        }
    }
}

fn edge(rect: Option<Rect>) -> f32 {
    if rect.is_some() { 1.0 } else { 0.0 }
}

/// How far `p` is from a line through these points.
pub fn away(line: &[Point], p: Point) -> f32 {
    let to = |a: Point, b: Point| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let long = dx * dx + dy * dy;
        let t = if long > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / long).clamp(0.0, 1.0) } else { 0.0 };
        (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
    };
    match line {
        [] => f32::INFINITY,
        [one] => to(*one, *one),
        _ => line.windows(2).map(|w| to(w[0], w[1])).fold(f32::INFINITY, f32::min),
    }
}

/// The smallest rectangle around these points.
pub fn around(points: &[Point]) -> Rect {
    let first = points.first().copied().unwrap_or_default();
    let [x0, y0, x1, y1] = points.iter().fold([first[0], first[1], first[0], first[1]], |[x0, y0, x1, y1], [x, y]| {
        [x0.min(*x), y0.min(*y), x1.max(*x), y1.max(*y)]
    });
    [x0, y0, x1 - x0, y1 - y0]
}

/// The way of a hand without its shaking: each point goes a little towards its neighbours.
pub fn steady(points: &[Point]) -> Vec<Point> {
    let once = |points: &[Point]| -> Vec<Point> {
        (0..points.len()).map(|i| {
            if i == 0 || i + 1 == points.len() {
                return points[i];
            }
            [0, 1].map(|k| (points[i - 1][k] + 2.0 * points[i][k] + points[i + 1][k]) / 4.0)
        }).collect()
    };
    once(&once(&once(points)))
}

/// The points that say as much as all of them, to within `fine`.
fn fewer(points: &[Point], fine: f32) -> Vec<Point> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut keep = vec![false; points.len()];
    (keep[0], keep[points.len() - 1]) = (true, true);
    let mut parts = vec![(0, points.len() - 1)];
    while let Some((from, to)) = parts.pop() {
        let line = [points[from], points[to]];
        let farthest = (from + 1..to).map(|i| (i, away(&line, points[i]))).max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, _)) = farthest.filter(|(_, d)| *d > fine) {
            keep[i] = true;
            parts.extend([(from, i), (i, to)]);
        }
    }
    points.iter().zip(keep).filter(|(_, keep)| *keep).map(|(p, _)| *p).collect()
}

impl What {
    /// Drawn on the board itself, not something that lies on it.
    pub fn is_drawn(&self) -> bool {
        matches!(self, What::Words { .. } | What::Shape { .. } | What::Arrow { .. } | What::Frame { .. } | What::Stroke { .. })
    }

    /// It stays as large as it is while someone writes in it.
    pub fn keeps_size(&self) -> bool {
        self.is_drawn() || matches!(self, What::File { .. })
    }

    /// Only a line: what lies under its rectangle can still be pressed.
    pub fn is_line(&self) -> bool {
        matches!(self, What::Arrow { .. } | What::Stroke { .. })
    }

    /// Whether something new has to find a place beside it.
    pub(crate) fn takes_room(&self) -> bool {
        !self.is_line() && !matches!(self, What::Frame { .. })
    }

    /// The smallest and the largest something drawn can be.
    pub(crate) fn limits(&self) -> Option<[[f32; 2]; 2]> {
        Some(match self {
            What::Words { .. } => [[40.0, 20.0], [2400.0, 20_000.0]],
            What::Shape { .. } => [[40.0, 40.0], [4000.0, 4000.0]],
            What::Frame { .. } => [[160.0, 120.0], [20_000.0, 20_000.0]],
            What::Arrow { .. } | What::Stroke { .. } => [[1.0, 1.0], [2_000_000.0, 2_000_000.0]],
            _ => return None,
        })
    }

    pub fn ink(&self) -> Option<Ink> {
        match self {
            What::Words { ink, .. } | What::Shape { ink, .. } | What::Arrow { ink, .. } | What::Stroke { ink, .. } => Some(*ink),
            _ => None,
        }
    }

    pub fn set_ink(&mut self, to: Ink) {
        if let What::Words { ink, .. } | What::Shape { ink, .. } | What::Arrow { ink, .. } | What::Stroke { ink, .. } = self {
            *ink = to;
        }
    }
}

impl Item {
    pub fn drawn(id: Id, at: Point, size: [f32; 2], what: What) -> Item {
        Item { id, at, size, locked: false, what }
    }

    pub fn words(id: Id, at: Point) -> Item {
        Item::drawn(id, at, [320.0, 32.0], What::Words { text: String::new(), big: Big::Medium, ink: Ink::Plain })
    }

    pub fn frame(id: Id, at: Point) -> Item {
        Item::drawn(id, at, [880.0, 495.0], What::Frame { title: String::new() })
    }

    pub fn arrow(id: Id, from: End, to: End) -> Item {
        let what = What::Arrow { from, to, text: String::new(), bend: Bend::Curve, tips: Tips::End, ink: Ink::Plain };
        Item::drawn(id, from.point(), [1.0; 2], what)
    }

    /// A line drawn by hand through `points`, or nothing when these say nothing. `fine` is how much of a
    /// point may be lost: less when drawn from close by.
    pub fn stroke(id: Id, points: &[Point], fine: f32, wide: u8, marker: bool, ink: Ink) -> Option<Item> {
        let points: Vec<Point> = points.iter().copied().filter(|p| p[0].is_finite() && p[1].is_finite()).collect();
        let points = fewer(&points, fine);
        if points.is_empty() {
            return None;
        }
        let [x, y, w, h] = around(&points);
        let at = [x.floor(), y.floor()];
        let mut last = [0; 2];
        let line = points.iter().flat_map(|p| {
            let now = [0, 1].map(|i| ((p[i] - at[i]) * FINE).round() as i32);
            let step = [now[0] - last[0], now[1] - last[1]];
            last = now;
            step
        }).collect();
        let size = [(x + w - at[0]).ceil().max(1.0), (y + h - at[1]).ceil().max(1.0)];
        Some(Item::drawn(id, at, size, What::Stroke { line, natural: size.map(|v| v as i32), wide, marker, ink }))
    }

    /// Where a line drawn by hand goes, on the board.
    pub fn drawn_line(&self) -> Vec<Point> {
        let What::Stroke { line, natural, .. } = &self.what else { return Vec::new() };
        let scale = [0, 1].map(|i| self.size[i] / natural[i].max(1) as f32);
        let mut now = [0i64; 2];
        line.chunks_exact(2).map(|step| {
            now = [now[0] + i64::from(step[0]), now[1] + i64::from(step[1])];
            [0, 1].map(|i| self.at[i] + now[i] as f32 / FINE * scale[i])
        }).collect()
    }

    /// Moves it, and the loose ends of an arrow with it.
    pub(crate) fn shift(&mut self, by: Point) {
        self.at = [self.at[0] + by[0], self.at[1] + by[1]];
        if let What::Arrow { from, to, .. } = &mut self.what {
            for end in [from, to] {
                let [x, y] = end.point();
                end.at = whole([x + by[0], y + by[1]]);
            }
        }
    }
}

impl Desk {
    /// The way an arrow takes right now.
    pub fn arrow(&self, item: &Item) -> Option<Vec<Point>> {
        let What::Arrow { from, to, bend, .. } = &item.what else { return None };
        Some(way(from, to, *bend, |id| self.get(id).filter(|i| !i.what.is_line()).map(|i| i.rect())))
    }

    /// Where a thing is. An arrow is wherever the things are that it joins.
    pub fn rect(&self, item: &Item) -> Rect {
        self.arrow(item).map_or_else(|| item.rect(), |line| around(&line))
    }

    /// What lies in a frame, and so moves with it: everything whose middle is in there, but no larger frame.
    pub fn within(&self, frame: &Item) -> Vec<Id> {
        let [x, y, w, h] = frame.rect();
        self.items.iter().filter(|i| i.id != frame.id && !i.locked).filter(|i| {
            let [ix, iy, iw, ih] = self.rect(i);
            let (mx, my) = (ix + iw / 2.0, iy + ih / 2.0);
            let larger = matches!(i.what, What::Frame { .. }) && (iw * ih >= w * h);
            mx >= x && mx <= x + w && my >= y && my <= y + h && !larger
        }).map(|i| i.id).collect()
    }

    /// The frames, in the order people read: from the top, and from the left.
    pub fn frames(&self) -> Vec<Id> {
        let mut all: Vec<&Item> = self.items.iter().map(|i| &**i).filter(|i| matches!(i.what, What::Frame { .. })).collect();
        all.sort_by(|a, b| a.at[1].total_cmp(&b.at[1]).then(a.at[0].total_cmp(&b.at[0])));
        // Frames beside each other are a row, also when one lies a little higher.
        let mut order = Vec::new();
        while !all.is_empty() {
            let low = all[0].at[1] + all[0].size[1] / 2.0;
            let (mut row, rest): (Vec<&Item>, Vec<&Item>) = all.into_iter().partition(|i| i.at[1] < low);
            row.sort_by(|a, b| a.at[0].total_cmp(&b.at[0]));
            order.extend(row.into_iter().map(|i| i.id));
            all = rest;
        }
        order
    }

    /// Lets go of what is about to disappear: an arrow stays, with a loose end where it was.
    pub(crate) fn loosen(&mut self, gone: &[Id]) {
        let loose: Vec<(usize, Vec<Point>)> = self.items.iter().enumerate().filter_map(|(n, i)| match &i.what {
            What::Arrow { from, to, .. } if [from, to].iter().any(|end| end.on.is_some_and(|id| gone.contains(&id))) => Some((n, self.arrow(i)?)),
            _ => None,
        }).collect();
        for (n, line) in loose {
            let What::Arrow { from, to, .. } = &mut std::rc::Rc::make_mut(&mut self.items[n]).what else { continue };
            for (end, at) in [(from, line[0]), (to, line[line.len() - 1])] {
                if end.on.is_some_and(|id| gone.contains(&id)) {
                    *end = End::loose(at);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::*;
    use crate::Ids;

    fn card(id: Id, at: Point) -> Rc<Item> {
        Rc::new(Item { size: [200.0, 100.0], ..Item::card(id, at) })
    }

    fn between(bend: Bend, at: Point) -> (Desk, Vec<Point>) {
        let mut ids = Ids::new(1);
        let (a, b) = (ids.next(), ids.next());
        let mut arrow = Item::arrow(ids.next(), End::fixed(a, [0.0; 2]), End::fixed(b, [0.0; 2]));
        if let What::Arrow { bend: b, .. } = &mut arrow.what {
            *b = bend;
        }
        let desk = Desk { items: vec![card(a, [0.0; 2]), card(b, at), Rc::new(arrow)], ..Desk::default() };
        let line = desk.arrow(&desk.items[2]).unwrap();
        (desk, line)
    }

    #[test]
    fn an_arrow_leaves_and_arrives_at_the_sides_that_face_each_other() {
        for bend in Bend::ALL {
            let (desk, line) = between(*bend, [500.0, 20.0]);
            assert_eq!((line[0], line[line.len() - 1]), ([206.0, 50.0], [494.0, 70.0]), "{bend:?}");
            assert_eq!(desk.rect(&desk.items[2])[0], 206.0);
            let (_, line) = between(*bend, [20.0, -400.0]);
            assert_eq!((line[0], line[line.len() - 1]), ([100.0, -6.0], [120.0, -294.0]), "{bend:?}");
        }
        let (_, line) = between(Bend::Corner, [500.0, 300.0]);
        assert!(line.windows(2).all(|w| w[0][0] == w[1][0] || w[0][1] == w[1][1]), "{line:?}");
    }

    #[test]
    fn an_arrow_stays_where_it_was_when_its_thing_goes() {
        let (mut desk, line) = between(Bend::Straight, [500.0, 20.0]);
        let gone = desk.items[1].id;
        desk.loosen(&[gone]);
        desk.items.remove(1);
        assert_eq!(desk.arrow(&desk.items[1]).unwrap()[1], line[1]);
        let What::Arrow { from, to, .. } = &desk.items[1].what else { panic!() };
        assert!(from.on.is_some() && to.on.is_none());
        // Gone on another device, without anyone telling the arrow: it has something to go by.
        desk.items.remove(0);
        assert!(desk.arrow(&desk.items[0]).unwrap().iter().flatten().all(|v| v.is_finite()));
    }

    #[test]
    fn a_drawn_line_keeps_its_form_with_few_points_and_can_be_made_larger() {
        let points: Vec<Point> = (0..400).map(|i| {
            let t = i as f32 / 40.0;
            [-50.0 + 30.0 * t, 80.0 + 40.0 * t.sin()]
        }).collect();
        let mut item = Item::stroke(Ids::new(3).next(), &points, 0.4, 3, false, Ink::Red).unwrap();
        let line = item.drawn_line();
        assert!(line.len() < 60, "{}", line.len());
        assert!(points.iter().all(|p| away(&line, *p) < 0.6));
        let text = serde_json::to_string(&item).unwrap();
        assert!(text.len() < 700, "{}: {text}", text.len());
        assert_eq!(item.at, [-50.0, 40.0]);
        item.size = item.size.map(|v| v * 2.0);
        assert!((item.drawn_line().last().unwrap()[0] - (-50.0 + 2.0 * 299.25)).abs() < 1.0);
        // One touch of the pen is a dot.
        let dot = Item::stroke(Ids::new(4).next(), &[[5.0, 6.0]], 0.4, 3, false, Ink::Red).unwrap();
        assert_eq!(dot.drawn_line(), [[5.0, 6.0]]);
        assert!(Item::stroke(Ids::new(4).next(), &[[f32::NAN, 6.0]], 0.4, 3, false, Ink::Red).is_none());
    }

    #[test]
    fn a_steadied_line_loses_the_shaking_and_nothing_else() {
        // A slow curve, from a finger that knows whole points only.
        let true_way = |i: usize| [i as f32 * 1.7, 60.0 + 40.0 * (i as f32 / 25.0).sin()];
        let felt: Vec<Point> = (0..200).map(|i| true_way(i).map(f32::round)).collect();
        let line = steady(&felt);
        let shake = |line: &[Point]| line.windows(3).map(|p| {
            [0, 1].map(|k| p[0][k] - 2.0 * p[1][k] + p[2][k]).iter().map(|v| v * v).sum::<f32>()
        }).sum::<f32>();
        assert!(shake(&line) < shake(&felt) / 10.0);
        assert_eq!((line[0], line[199], line.len()), (felt[0], felt[199], 200));
        assert!(line.iter().enumerate().all(|(i, p)| (p[0] - true_way(i)[0]).hypot(p[1] - true_way(i)[1]) < 0.8));
        assert_eq!((steady(&[]).len(), steady(&felt[..1]), steady(&felt[..2])), (0, felt[..1].to_vec(), felt[..2].to_vec()));
    }

    #[test]
    fn frames_hold_what_lies_in_them_and_come_in_reading_order() {
        let mut ids = Ids::new(9);
        let mut frame = |at| Rc::new(Item { size: [400.0, 300.0], ..Item::frame(ids.next(), at) });
        let (a, b, c, d) = (frame([0.0, 0.0]), frame([500.0, -20.0]), frame([0.0, 400.0]), frame([500.0, 390.0]));
        let mut large = Item::frame(ids.next(), [-50.0, -50.0]);
        large.size = [1000.0, 1000.0];
        let (within, beside) = (card(ids.next(), [250.0, 100.0]), card(ids.next(), [350.0, 250.0]));
        let desk = Desk { items: vec![d.clone(), c.clone(), b.clone(), a.clone(), within.clone(), beside.clone()], ..Desk::default() };
        assert_eq!(desk.frames(), [a.id, b.id, c.id, d.id]);
        assert_eq!(desk.within(&a), [within.id]);
        assert_eq!(desk.within(&large).len(), 6);
    }
}
