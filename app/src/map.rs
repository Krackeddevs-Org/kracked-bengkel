//! The small map in the corner: everything on the board at once, and the part that is on screen.

use std::cell::Cell;

use bengkel_kit::theme::*;
use bengkel_model::{Shelf, What};
use rune::{Cursor, Drag, El, LineCap, LiveShape, Phase, Shape, Tx, canvas, el, memo};

use crate::camera::Rect;
use crate::device::Device;
use crate::drawn;
use crate::state::State;
use crate::things::made_of;

pub const SIZE: [f32; 2] = [176.0, 116.0];
/// From this width on it fits beside the bar.
pub const ROOM: f32 = 900.0;
pub const KEPT: &str = "kracked-bengkel.map";
const OFF: &str = "Off";

thread_local! {
    static SHOWN: Cell<bool> = const { Cell::new(true) };
}

pub fn shown() -> bool {
    SHOWN.get()
}

pub fn remember() {
    SHOWN.set(Device::of("").get(KEPT).ok().flatten().as_deref() != Some(OFF));
}

pub fn choose(on: bool) {
    SHOWN.set(on);
    let _ = Device::of("").set(KEPT, if on { "On" } else { OFF });
}

/// How small the board is there, and where its corner lies.
fn fit([x, y, w, h]: Rect) -> (f32, [f32; 2]) {
    const EDGE: f32 = 10.0;
    let scale = ((SIZE[0] - 2.0 * EDGE) / w.max(1.0)).min((SIZE[1] - 2.0 * EDGE) / h.max(1.0)).min(0.2);
    (scale, [SIZE[0] / 2.0 - (x + w / 2.0) * scale, SIZE[1] / 2.0 - (y + h / 2.0) * scale])
}

impl State {
    /// Shows on the map what is on screen now.
    pub fn map_window(&self) {
        let Some(all) = self.board.desk().bounds().filter(|_| shown()) else { return };
        let (scale, [px, py]) = fit(all);
        let [x, y, w, h] = self.camera.seen();
        let ([x, y], [w, h]) = ([x * scale + px, y * scale + py], [w * scale, h * scale]);
        // Far outside there is nothing to draw, and a corner keeps in sight.
        let [x0, x1] = [x, x + w].map(|v| v.clamp(2.0, SIZE[0] - 2.0));
        let [y0, y1] = [y, y + h].map(|v| v.clamp(2.0, SIZE[1] - 2.0));
        let light = dark(green_bright);
        self.map.update(|shape: Shape| shape.rounded_rect([x0, y0, (x1 - x0).max(2.0), (y1 - y0).max(2.0)], 3.0, light.alpha(0.12))
            .stroke_with(vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]], true, 1.5, LineCap::Round, light));
    }

    pub fn drag_map(&mut self, d: &mut Drag, tx: &mut Tx) {
        let Some(all) = self.board.desk().bounds() else { return };
        if d.phase == Phase::Down {
            self.camera.stop();
        }
        let (scale, [px, py]) = fit(all);
        let [mx, my] = self.camera.middle();
        let zoom = self.camera.zoom.get();
        self.camera.pan_by((mx - (d.x - px) / scale) * zoom, (my - (d.y - py) / scale) * zoom);
        self.moved(tx);
    }
}

pub fn map(s: &State) -> Option<El> {
    let desk = s.board.desk();
    let all = desk.bounds().filter(|_| shown())?;
    s.map_window();
    let small = memo("map-things", (&desk.items, look()), || {
        let (scale, [px, py]) = fit(all);
        let on_map = |[x, y]: [f32; 2]| [x * scale + px, y * scale + py];
        let shape = desk.items.iter().fold(Shape::new(), |shape, i| {
            if i.what.is_line() {
                let line: Vec<[f32; 2]> = desk.arrow(i).unwrap_or_else(|| i.drawn_line()).into_iter().map(on_map).collect();
                return shape.stroke_with(line, false, 1.0, LineCap::Round, drawn::on_ground(i.what.ink().unwrap_or_default()).alpha(0.7));
            }
            let [x, y, w, h] = i.rect();
            let [x, y] = on_map([x, y]);
            let rect = [x, y, (w * scale).max(1.5), (h * scale).max(1.5)];
            match &i.what {
                What::Frame { .. } => shape.stroke_with(vec![[x, y], [x + rect[2], y], [x + rect[2], y + rect[3]], [x, y + rect[3]]], true, 1.0, LineCap::Butt, dark(ink).alpha(0.45)),
                What::Words { ink, .. } => shape.rounded_rect(rect, 1.0, drawn::on_ground(*ink).alpha(0.5)),
                What::Shape { ink, .. } => shape.rounded_rect(rect, 1.0, drawn::on_paper(*ink)),
                // Pictures have no colour of their own here, and must not look like nothing on a pale look.
                What::File { .. } => shape.rounded_rect(rect, 1.0, solid(made_of(i)).mix(dark(ink), 0.35)),
                _ => shape.rounded_rect(rect, 1.0, if look().is_paper() { made_of(i) } else { solid(made_of(i)).mix(dark(ink), 0.12) }),
            }
        });
        canvas(shape).size(SIZE[0], SIZE[1]).inert()
    });
    Some(bengkel_kit::over(el().key("map"), panel()).no_window_drag().size(SIZE[0], SIZE[1]).radius(RADIUS).clip_rounded(RADIUS)
        // The arrow keys and Show everything do the same for whoever uses no pointer.
        .a11y_hidden().cursor(Cursor::Pointer).on_drag(State::drag_map)
        .child(small).child(el().absolute(0.0, 0.0).size(SIZE[0], SIZE[1]).inert().live_shape(&s.map)))
}

pub fn live() -> LiveShape {
    LiveShape::new(Shape::new())
}
