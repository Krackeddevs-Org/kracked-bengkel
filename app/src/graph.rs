//! The graph: every page, and what on the board links to one, with lines between those that belong
//! together. It moves and zooms as the board does.

use std::time::Duration;

use bengkel_kit::theme::*;
use bengkel_model::{Desk, Graph, Spot};
use rune::{Align, Cursor, Drag, El, LineCap, MagnifyEvent, Phase, Shape, TextStyle, Tx, WheelEvent, canvas, col, el, memo, text};

use crate::camera::Camera;
use crate::hands;
use crate::pages::named;
use crate::places::At;
use crate::state::{MOVE, State, item_key};

/// The graph being shown.
pub struct Net {
    pub graph: Graph,
    pub camera: Camera,
    /// Whether the screen is taller than wide, once it is known.
    tall: Option<bool>,
    /// Another number for every other graph.
    turn: u64,
}

/// How wide the place for a name is, in points of the graph.
const NAME: [f32; 2] = [132.0, 60.0];

impl State {
    pub fn look_at_graph(&mut self, desk: &Desk) {
        if self.here.at != At::Graph {
            return self.look.net = None;
        }
        if self.look.net.is_some() && self.look.has_same_pages(desk) && self.look.has_same_items(desk) {
            return;
        }
        let mut graph = desk.graph();
        if let Some(tall) = self.look.net.as_ref().and_then(|net| net.tall) {
            graph.stand(tall);
        }
        self.look.net = Some(match self.look.net.take() {
            Some(net) if net.graph == graph => net,
            Some(net) => Net { graph, turn: net.turn + 1, ..net },
            None => Net { graph, camera: Camera::default(), tall: None, turn: 0 },
        });
    }

    pub fn show_whole_graph(&mut self, tx: &mut Tx) {
        if let Some(net) = &self.look.net {
            net.fit();
            tx.live_only();
        }
    }

    pub fn zoom_graph(&mut self, factor: f32, tx: &mut Tx) {
        if let Some(net) = &self.look.net {
            net.camera.go(net.camera.zoomed_middle(factor), tx.clock());
            if crate::device::calm() {
                net.camera.arrive();
            }
            self.graph_on_its_way(tx);
        }
    }

    fn graph_on_its_way(&self, tx: &mut Tx) {
        if self.look.net.as_ref().is_some_and(|net| net.camera.is_on_its_way()) {
            tx.wake_after_key(MOVE, Duration::ZERO);
        }
        tx.live_only();
    }

    fn drag_graph(&mut self, d: &mut Drag, tx: &mut Tx) {
        if let Some(net) = &mut self.look.net {
            match d.phase {
                Phase::Down => {
                    net.camera.stop();
                    net.camera.hold();
                }
                Phase::Move => net.camera.follow(d.dx, d.dy),
                Phase::Up => {}
            }
        }
        tx.live_only();
    }

    fn wheel_graph(&mut self, e: WheelEvent, tx: &mut Tx) -> bool {
        if let Some(net) = &self.look.net {
            hands::turned(&net.camera, &e, tx.clock());
        }
        self.graph_on_its_way(tx);
        true
    }

    fn pinch_graph(&mut self, e: MagnifyEvent, tx: &mut Tx) -> bool {
        if let Some(net) = &self.look.net {
            hands::pinched(&net.camera, &e, tx.clock());
        }
        self.graph_on_its_way(tx);
        true
    }

    fn open_spot(&mut self, spot: Spot, tx: &mut Tx) {
        match spot {
            Spot::Page(id) => self.go_to(At::Page(id), tx),
            Spot::Item(id) => {
                self.go_to(At::Board, tx);
                self.pick(id);
                self.reveal(id, tx);
                tx.focus_when_shown(item_key(id), false);
            }
        }
    }
}

impl Net {
    fn fit(&self) {
        if let Some([x, y, w, h]) = self.graph.bounds() {
            let [nw, nh] = NAME;
            let to = self.camera.fitted([x - nw / 2.0, y - 20.0, w + nw, h + nh], 24.0, 1.2);
            self.camera.set(to.zoom, to.pan);
        }
    }
}

pub fn graph(s: &State, edges: [f32; 4]) -> El {
    let Some(net) = &s.look.net else { return el() };
    let ground = el().key("graph").role("group").label("Graph").w_full().h_full().clip_soft(0.0).cursor(Cursor::Grab)
        .description("Every page, with lines between those that link to each other.")
        .on_layout_tx(move |s: &mut State, [_, _, w, h], tx| {
            let Some(net) = &mut s.look.net else { return };
            let first = net.camera.resize([w, h]) == [0.0; 2];
            net.camera.cover(edges);
            let turned = net.tall.replace(h > w) != Some(h > w);
            if turned {
                net.graph.stand(h > w);
                net.turn += 1;
            }
            if first || turned {
                net.fit();
            }
            if !turned {
                tx.live_only();
            }
        })
        .pointer_buttons(hands::buttons())
        .on_drag(State::drag_graph).on_wheel(State::wheel_graph).on_magnify(State::pinch_graph);
    let Some([x, y, w, h]) = net.graph.bounds() else {
        return ground.child(col().key("no-graph").absolute(0.0, 0.0).w_full().h_full().center().gap(6.0).inert()
            .child(text("No pages yet").font(TITLE).color(ink()))
            .child(text("Pages you link to each other show up here.").font(WORDS).color(ink_2())));
    };
    let world = memo("net", (net.turn, look()), || {
        let nodes = &net.graph.nodes;
        let mut shape = Shape::new();
        for (a, b) in &net.graph.lines {
            let at = |i: usize| [nodes[i].at[0] - x + 4.0, nodes[i].at[1] - y + 4.0];
            shape = shape.line(at(*a), at(*b), 1.5, LineCap::Round, ink_2().alpha(0.28));
        }
        let lines = canvas(shape).key("lines").absolute(x - 4.0, y - 4.0).size(w + 8.0, h + 8.0).inert().a11y_hidden();
        // A phone shows all of it smaller, so names start larger there.
        let words = if net.tall == Some(true) { TextStyle { size: 16.0, ..SMALL }.lh(19.0) } else { SMALL };
        let nodes = nodes.iter().map(|n| {
            let (spot, page) = (n.spot, matches!(n.spot, Spot::Page(_)));
            let key = match n.spot { Spot::Page(id) => format!("node-{id}"), Spot::Item(id) => format!("node-item-{id}") };
            let r = 7.0 + (n.lines as f32).sqrt().min(5.0) * 2.0;
            let links = if n.lines == 1 { "1 line".to_string() } else { format!("{} lines", n.lines) };
            let kind = if page { "Page" } else { "On the board" };
            // Pages are round, and what lies on the board is square.
            let dot = el().size(2.0 * r, 2.0 * r).radius(if page { r } else { 4.0 }).fill(if page { green() } else { amber() });
            col().key(key).role("link").label(format!("{}. {kind}. {links}.", named(&n.title))).focusable(true)
                .absolute(n.at[0] - NAME[0] / 2.0, n.at[1] - 22.0).w(NAME[0]).items_center().radius(10.0)
                .cursor(Cursor::Pointer).press_on_return()
                .on_press(move |s: &mut State, tx: &mut Tx| s.open_spot(spot, tx))
                .on_drag(State::drag_graph)
                .child(el().h(44.0).center().child(dot))
                .child(text(named(&n.title)).font(words).color(ink()).align(Align::Center).max_lines(2)
                    .max_w(NAME[0]).mt(-8.0).px(4.0).radius(4.0).fill(bg().alpha(0.7)))
        });
        el().absolute(0.0, 0.0).size(1.0, 1.0).child(lines).children(nodes)
    });
    ground.child(el().key("graph-world").absolute(0.0, 0.0).size(1.0, 1.0).origin(0.0, 0.0)
        .live_scale(&net.camera.zoom).live_offset(&net.camera.pan).child(world))
}
