//! Drawing on the board: the tools, what they do under the hand, and the bars they have. What is being drawn is
//! one live shape over the board, so that no stroke of a pen lays anything out again.

use bengkel_kit::{bar, icon_tool, icons, theme::*, tool};
use bengkel_model::{Bend, Big, End, Form, Id, Ink, Item, Tips, Topic, What, around, away, steady};
use rune::{Cursor, Drag, El, Icon, LineCap, LiveRegion, LiveShape, Phase, PointerButton, Shape, Tx, el, icon, row, text};
use rune_kit::{Kit, Menu, MenuEntry, MenuItem};

use crate::camera::Rect;
use crate::drawn::{self, LINE};
use crate::hands;
use crate::places::At;
use crate::state::{Part, State, item_key};

type Point = [f32; 2];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    /// Picks things up.
    #[default]
    Select,
    Hand,
    Words,
    Shape,
    Arrow,
    Frame,
    Pen,
    Marker,
    Eraser,
}

/// What the hand is in the middle of.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Doing {
    #[default]
    Nothing,
    /// A box around things to pick up.
    Box(Rect),
    /// Something new is getting its size.
    Place(Rect),
    /// The points are in [`Draw::points`].
    Line,
    Arrow { from: End, to: End },
    /// One end of the arrow `id` looks for another place.
    End { id: Id, last: bool, end: End },
    Wipe(Point),
    /// Things follow the hand, and arrows follow them.
    Moving,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pen {
    pub ink: Ink,
    pub wide: u8,
}

/// How wide a pen can be, and a marker.
const WIDE: [[u8; 3]; 2] = [[2, 4, 8], [14, 24, 40]];

pub struct Draw {
    pub tool: Tool,
    /// A phone shows its tools: they take the place of the bar.
    pub open: bool,
    pub doing: Doing,
    pub from: Point,
    /// What was picked up before the box was drawn.
    pub before: Vec<Id>,
    points: Vec<Point>,
    pub live: LiveShape,
    /// The line the hand came down on: it lies over things, and only its own few points count as it.
    pub held: Option<Id>,
    /// What follows the hand, and the arrows that have to follow it.
    pub moving: Vec<Id>,
    pub pulled: Vec<Id>,
    /// A pen and a marker.
    pub pens: [Pen; 2],
    pub form: Form,
    pub big: Big,
    pub bend: Bend,
    /// For shapes, arrows and words.
    pub ink: Ink,
}

impl Default for Draw {
    fn default() -> Self {
        Draw {
            tool: Tool::Select,
            open: false,
            doing: Doing::Nothing,
            from: [0.0; 2],
            before: Vec::new(),
            points: Vec::new(),
            live: LiveShape::new(Shape::new()),
            held: None,
            moving: Vec::new(),
            pulled: Vec::new(),
            pens: [Pen { ink: Ink::Plain, wide: 4 }, Pen { ink: Ink::Amber, wide: 24 }],
            form: Form::Box,
            big: Big::Medium,
            bend: Bend::Curve,
            ink: Ink::Plain,
        }
    }
}

pub fn shape(id: Id, at: Point) -> Item {
    Item::drawn(id, at, [180.0, 120.0], What::Shape { form: Form::Box, text: String::new(), ink: Ink::Plain })
}

/// The rectangle between two corners.
pub fn between(a: Point, b: Point) -> Rect {
    around(&[a, b])
}

impl Tool {
    /// What a phone and a laptop offer, with the key for it.
    const ALL: [(Tool, &'static str, &'static str, &'static Icon); 7] = [
        (Tool::Select, "Select", "V", &icons::SELECT),
        (Tool::Words, "Text", "T", &icons::WORDS),
        (Tool::Shape, "Shape", "S", &icons::SHAPES),
        (Tool::Arrow, "Arrow", "A", &icons::ARROW),
        (Tool::Frame, "Frame", "F", &icons::FRAME),
        (Tool::Pen, "Pen", "P", &icons::PEN),
        (Tool::Eraser, "Eraser", "E", &icons::ERASER),
    ];

    pub fn of(key: &str) -> Option<Tool> {
        Some(match key.to_ascii_uppercase().as_str() {
            "V" => Tool::Select,
            "H" => Tool::Hand,
            "M" => Tool::Marker,
            "L" => Tool::Arrow,
            key => Tool::ALL.iter().find(|t| t.2 == key)?.0,
        })
    }

    /// What there is to do with it, for the bar and for a screen reader.
    fn hint(self) -> &'static str {
        match self {
            Tool::Select => "Select",
            Tool::Hand => "Drag to move the board",
            Tool::Words => "Press where the text goes",
            Tool::Shape => "Press, or drag it as large as you like",
            Tool::Arrow => "Drag from one thing to another",
            Tool::Frame => "Drag around the part you want in it",
            Tool::Pen | Tool::Marker => "Draw",
            Tool::Eraser => "Drag over drawn lines to erase them",
        }
    }

    /// The kind of thing it makes, where a key can make one too.
    fn makes(self) -> Option<fn(Id, Point) -> Item> {
        match self {
            Tool::Words => Some(Item::words),
            Tool::Shape => Some(shape),
            Tool::Frame => Some(Item::frame),
            _ => None,
        }
    }
}

impl State {
    /// Whether the tools need a bar of their own, opened from the one below.
    pub fn folds(&self) -> bool {
        self.narrow() || self.camera.view()[1] < 520.0
    }

    pub fn take_tool(&mut self, tool: Tool, tx: &mut Tx) {
        self.go_to(At::Board, tx);
        self.finish(tx);
        self.drop_line();
        if tool != Tool::Select {
            self.choose(Vec::new());
            self.adding = false;
            self.settings = false;
        }
        self.draw.tool = tool;
        self.cover();
        let words = match tool.makes() {
            Some(_) => format!("{}. Enter puts one in the middle.", tool.hint()),
            None => tool.hint().into(),
        };
        tx.announce(words, LiveRegion::Polite);
        if tx.by_keys() {
            tx.focus("board", false);
        }
    }

    /// Lets go of what was being drawn, without keeping it.
    fn drop_line(&mut self) {
        self.draw.doing = Doing::Nothing;
        self.draw.points.clear();
        self.draw_live();
    }

    /// Enter, with a tool in hand.
    pub fn place_in_middle(&mut self, tx: &mut Tx) -> bool {
        let Some(make) = self.draw.tool.makes() else { return false };
        self.draw.tool = Tool::Select;
        self.add_near(make, self.camera.middle(), [0.5; 2], tx);
        true
    }

    /// Dresses something new the way the tools are set.
    pub fn dress(&self, item: &mut Item) {
        let frames = self.board.desk().items.iter().filter(|i| matches!(i.what, What::Frame { .. })).count();
        match &mut item.what {
            What::Words { big, ink, .. } => {
                (*big, *ink) = (self.draw.big, self.draw.ink);
                let font = drawn::words_font(*big);
                item.size = [item.size[0].max(font.size * 13.0), font.line_height];
            }
            What::Shape { form, ink, .. } => {
                (*form, *ink) = (self.draw.form, self.draw.ink);
                if !matches!(form, Form::Box | Form::Round) && item.size == [180.0, 120.0] {
                    item.size = [160.0; 2];
                }
            }
            What::Arrow { bend, ink, .. } => (*bend, *ink) = (self.draw.bend, self.draw.ink),
            What::Frame { title } if title.is_empty() => *title = format!("Frame {}", frames + 1),
            _ => {}
        }
    }

    // ---- Finding a line, and what lies under a point -------------------------------------------------

    /// The topmost line near a point in the window, of those that lie over `under`.
    pub fn line_at(&self, at: Point, under: Option<Id>) -> Option<Id> {
        let (p, zoom) = (self.camera.on_board(at), self.camera.zoom.get());
        let frame = |i: &Item| matches!(i.what, What::Frame { .. });
        let reach = 9.0 / zoom;
        self.board.desk().items.iter().rev()
            // A frame lies under everything, wherever it is in the pile.
            .take_while(|i| Some(i.id) != under || frame(i))
            .filter(|i| i.what.is_line())
            .find(|i| {
                let near = match i.what {
                    What::Stroke { wide, .. } => reach.max(f32::from(wide) / 2.0 + 3.0 / zoom),
                    _ => reach,
                };
                let [x, y, w, h] = self.rect_of(i);
                p[0] > x - near && p[0] < x + w + near && p[1] > y - near && p[1] < y + h + near
                    && away(&drawn::line_of(self, i), p) <= near
            })
            .map(|i| i.id)
    }

    /// What an arrow that ends at this point of the board would hold on to. A frame only at its edge or its
    /// name, or nothing in it could be drawn to a loose end.
    fn thing_at(&self, p: Point) -> Option<Id> {
        let near = 14.0 / self.camera.zoom.get();
        let within = |i: &Item, more: f32| {
            let [x, y, w, h] = self.rect_of(i);
            p[0] >= x - more && p[0] <= x + w + more && p[1] >= y - more && p[1] <= y + h + more
        };
        let items = &self.board.desk().items;
        let frame = |i: &Item| matches!(i.what, What::Frame { .. });
        items.iter().rev().find(|i| !i.what.is_line() && !frame(i) && within(i, 0.0))
            .or_else(|| items.iter().rev().find(|i| frame(i) && within(i, near) && !within(i, -near)))
            .map(|i| i.id)
    }

    fn end_at(&self, p: Point) -> End {
        self.thing_at(p).map_or(End::loose(p), |id| End::fixed(id, p))
    }

    // ---- Under the hand ------------------------------------------------------------------------------

    /// The hand is over the whole board while a tool is in it.
    pub fn use_tool(&mut self, d: &mut Drag, tx: &mut Tx) {
        if tx.button() != PointerButton::Primary || self.draw.tool == Tool::Hand {
            return self.pan(d, tx);
        }
        let now = self.camera.on_board(d.window);
        if d.phase == Phase::Down {
            self.camera.stop();
            self.draw.from = now;
        }
        if d.phase == Phase::Up && d.cancelled() {
            // A second finger came down, to zoom.
            self.drop_line();
            return tx.instant();
        }
        match self.draw.tool {
            Tool::Pen | Tool::Marker => self.draw_line(d.phase, now, tx),
            Tool::Eraser => self.wipe(d.phase, now, tx),
            Tool::Arrow => self.draw_arrow(d, now, tx),
            _ => self.draw_place(d, now, tx),
        }
    }

    fn draw_line(&mut self, phase: Phase, now: Point, tx: &mut Tx) {
        let zoom = self.camera.zoom.get();
        match phase {
            Phase::Down => {
                self.draw.points = vec![now];
                self.draw.doing = Doing::Line;
            }
            // Points closer than this on screen say nothing new.
            _ => if self.draw.points.last().is_none_or(|p| (p[0] - now[0]).hypot(p[1] - now[1]) * zoom > 1.2) {
                self.draw.points.push(now);
            }
        }
        if phase != Phase::Up {
            self.draw_live();
            return tx.live_only();
        }
        let (points, marker) = (steady(&std::mem::take(&mut self.draw.points)), self.draw.tool == Tool::Marker);
        let Pen { ink, wide } = self.draw.pens[usize::from(marker)];
        if let Some(item) = Item::stroke(Id::default(), &points, 0.35 / zoom, wide, marker, ink) {
            self.board.add(|id| Item { id, ..item });
            self.changed(tx);
        }
        self.drop_line();
        tx.instant();
    }

    /// Takes away the drawn lines it touches: one sweep is one step to undo.
    fn wipe(&mut self, phase: Phase, now: Point, tx: &mut Tx) {
        let (last, zoom) = (std::mem::replace(&mut self.draw.from, now), self.camera.zoom.get());
        if phase == Phase::Down {
            self.board.settle();
        }
        self.draw.doing = if phase == Phase::Up { Doing::Nothing } else { Doing::Wipe(now) };
        self.draw_live();
        let steps = ((last[0] - now[0]).hypot(last[1] - now[1]) * zoom / 8.0).ceil().clamp(1.0, 40.0) as usize;
        let way: Vec<Point> = (1..=steps).map(|n| [0, 1].map(|i| last[i] + (now[i] - last[i]) * n as f32 / steps as f32)).collect();
        let hit: Vec<Id> = self.board.desk().items.iter().filter(|i| !i.locked).filter(|i| {
            let What::Stroke { wide, .. } = i.what else { return false };
            let near = 10.0 / zoom + f32::from(wide) / 2.0;
            let [x, y, w, h] = i.rect();
            let close = way.iter().any(|p| p[0] > x - near && p[0] < x + w + near && p[1] > y - near && p[1] < y + h + near);
            close && { let line = i.drawn_line(); way.iter().any(|p| away(&line, *p) <= near) }
        }).map(|i| i.id).collect();
        let gone = !hit.is_empty() && self.board.remove_all(&hit, Some(Topic::Wipe));
        if gone {
            self.changed(tx);
        }
        if phase == Phase::Up {
            self.board.settle();
        }
        if gone || phase == Phase::Up { tx.instant() } else { tx.live_only() }
    }

    fn draw_arrow(&mut self, d: &mut Drag, now: Point, tx: &mut Tx) {
        let from = self.end_at(self.draw.from);
        let to = self.end_at(now);
        match d.phase {
            Phase::Down => {}
            Phase::Move => self.draw.doing = Doing::Arrow { from, to },
            Phase::Up => {
                let short = d.dx.hypot(d.dy) < 8.0;
                let [x, y] = self.draw.from;
                let to = if short || from.on.is_some() && from.on == to.on { End::loose([x + 180.0, y]) } else { to };
                return self.keep_arrow(from, to, tx);
            }
        }
        self.draw_live();
        tx.live_only();
    }

    fn keep_arrow(&mut self, from: End, to: End, tx: &mut Tx) {
        let mut item = Item::arrow(Id::default(), from, to);
        self.dress(&mut item);
        let id = self.board.add(|id| Item { id, ..item });
        self.made(id, tx);
    }

    /// Something new is there, and the hand picks things up again.
    fn made(&mut self, id: Id, tx: &mut Tx) {
        self.draw.tool = Tool::Select;
        self.drop_line();
        self.pick(id);
        self.changed(tx);
        self.cover();
        tx.focus_when_shown(item_key(id), false);
        tx.instant();
    }

    fn draw_place(&mut self, d: &mut Drag, now: Point, tx: &mut Tx) {
        let (from, short) = (self.draw.from, d.dx.hypot(d.dy) < 8.0);
        let mut rect = between(from, now);
        if tx.mods().shift && self.draw.tool == Tool::Shape {
            let side = rect[2].max(rect[3]);
            rect = between(from, [0, 1].map(|i| from[i] + side * if now[i] < from[i] { -1.0 } else { 1.0 }));
        }
        if d.phase != Phase::Up {
            self.draw.doing = if short { Doing::Nothing } else { Doing::Place(rect) };
            self.draw_live();
            return tx.live_only();
        }
        let Some(make) = self.draw.tool.makes() else { return };
        let mut item = make(Id::default(), from);
        self.dress(&mut item);
        let [w, h] = item.size;
        if !short {
            (item.at, item.size) = ([rect[0], rect[1]], [rect[2], rect[3]]);
        } else if matches!(item.what, What::Words { .. }) {
            // The first letter comes where the hand is.
            item.at = [from[0], from[1] - h / 2.0];
        } else {
            item.at = [from[0] - w / 2.0, from[1] - h / 2.0];
        }
        item.tidy();
        let writes = matches!(item.what, What::Words { .. });
        let id = self.board.add(|id| Item { id, ..item });
        self.made(id, tx);
        if writes {
            self.write(id, Some(Part::Text), tx);
        }
    }

    /// One end of an arrow is taken somewhere else.
    pub fn drag_end(&mut self, id: Id, last: bool, d: &mut Drag, tx: &mut Tx) {
        let end = self.end_at(self.camera.on_board(d.window));
        match d.phase {
            Phase::Down => {
                self.camera.stop();
                tx.live_only();
            }
            Phase::Move => {
                let begins = self.draw.pulled.is_empty();
                self.draw.pulled = vec![id];
                self.draw.doing = Doing::End { id, last, end };
                self.draw_live();
                if begins { tx.instant() } else { tx.live_only() }
            }
            Phase::Up => {
                let moved = !self.draw.pulled.is_empty();
                self.arrived();
                if moved && !d.cancelled() {
                    self.board.update(id, None, |i| if let What::Arrow { from, to, .. } = &mut i.what {
                        // Both ends on one thing would lead nowhere.
                        let other = if last { from.on } else { to.on };
                        let end = if end.on.is_some() && end.on == other { End { on: None, ..end } } else { end };
                        *(if last { to } else { from }) = end;
                    });
                    self.changed(tx);
                }
                tx.instant();
            }
        }
    }

    /// An arrow is pulled out of the side of a thing.
    pub fn pull_arrow(&mut self, id: Id, d: &mut Drag, tx: &mut Tx) {
        let to = self.end_at(self.camera.on_board(d.window));
        let from = End { on: Some(id), ..to };
        match d.phase {
            Phase::Down => self.camera.stop(),
            Phase::Move => {
                self.draw.doing = Doing::Arrow { from, to };
                self.draw_live();
            }
            Phase::Up if d.cancelled() || to.on == Some(id) => self.drop_line(),
            Phase::Up => return self.keep_arrow(from, to, tx),
        }
        tx.live_only();
    }

    // ---- What is being drawn -------------------------------------------------------------------------

    /// Draws it again, where the board is now.
    pub fn draw_live(&self) {
        let (zoom, [px, py]) = (self.camera.zoom.get(), self.camera.pan.get());
        let on_screen = |p: Point| [p[0] * zoom + px, p[1] * zoom + py];
        let rect = |[x, y, w, h]: Rect| {
            let [x, y] = on_screen([x, y]);
            [x, y, w * zoom, h * zoom]
        };
        let light = dark(green_bright);
        let edge = |shape: Shape, [x, y, w, h]: Rect, wide: f32| {
            shape.stroke_with(vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]], true, wide, LineCap::Round, light)
        };
        // What an arrow would hold on to lights up.
        let hold = |shape: Shape, ends: &[&End]| ends.iter().filter_map(|end| self.board.get(end.on?)).fold(shape, |shape, i| {
            let [x, y, w, h] = rect(self.rect_of(i));
            edge(shape, [x - 4.0, y - 4.0, w + 8.0, h + 8.0], 2.0)
        });
        let nudge = self.nudge.get();
        let arrow = |shape: Shape, item: &Item, by: Point| {
            let line: Vec<Point> = drawn::way_of(self, item, by).unwrap_or_default().into_iter().map(on_screen).collect();
            let What::Arrow { tips, .. } = item.what else { return shape };
            drawn::arrow_line(shape, &line, (LINE * zoom).max(1.0), tips, drawn::color_of(self, item))
        };
        self.draw.live.update(|shape| match &self.draw.doing {
            Doing::Nothing => shape,
            Doing::Box(b) => {
                let b = rect(*b);
                edge(shape.rounded_rect(b, 0.0, light.alpha(0.12)), b, 1.5)
            }
            Doing::Place(b) => match self.draw.tool {
                Tool::Shape => {
                    let [x, y, w, h] = rect(*b);
                    let ink = self.draw.ink;
                    drawn::form_shape(shape, [x, y], [w, h], self.draw.form, LINE * zoom, drawn::on_paper(ink), drawn::filled(ink))
                }
                _ => {
                    let b = rect(*b);
                    edge(shape.rounded_rect(b, 0.0, light.alpha(0.08)), b, 2.0)
                }
            },
            Doing::Line => {
                let marker = self.draw.tool == Tool::Marker;
                let Pen { ink, wide } = self.draw.pens[usize::from(marker)];
                let line: Vec<Point> = steady(&self.draw.points).into_iter().map(on_screen).collect();
                drawn::hand_line(shape, &line, f32::from(wide) * zoom, drawn::hand_color(ink, marker, drawn::on_ground(ink)))
            }
            Doing::Arrow { from, to } => {
                let mut item = Item::arrow(Id::default(), *from, *to);
                self.dress(&mut item);
                arrow(hold(shape, &[from, to]), &item, [0.0; 2])
            }
            Doing::End { id, last, end } => {
                let Some(mut item) = self.board.get(*id).map(|i| Item::clone(i)) else { return shape };
                if let What::Arrow { from, to, .. } = &mut item.what {
                    *(if *last { to } else { from }) = *end;
                }
                arrow(hold(shape, &[end]), &item, [0.0; 2])
            }
            Doing::Wipe(p) => {
                let [x, y] = on_screen(*p);
                let r = 10.0;
                let ring: Vec<Point> = (0..28).map(|i| {
                    let a = i as f32 / 28.0 * std::f32::consts::TAU;
                    [x + r * a.cos(), y + r * a.sin()]
                }).collect();
                shape.stroke_with(ring, true, 2.0, LineCap::Round, dark(ink))
            }
            Doing::Moving => self.draw.pulled.iter().filter_map(|id| self.board.get(*id)).fold(shape, |shape, i| arrow(shape, i, nudge)),
        });
    }

    pub fn set_big(&mut self, id: Id, to: Big, tx: &mut Tx) {
        self.board.update(id, None, |i| if let What::Words { big, .. } = &mut i.what {
            // As many words in a line as before.
            let grown = drawn::words_font(to).size / drawn::words_font(*big).size;
            *big = to;
            i.size = i.size.map(|v| v * grown);
        });
        self.tall.remove(&id);
        self.changed(tx);
    }

    /// The letters say how tall they are.
    pub fn words_are(&mut self, id: Id, tall: f32, tx: &mut Tx) {
        let known = self.tall.insert(id, tall).or_else(|| self.board.get(id).map(|i| i.size[1]));
        if known.is_some_and(|known| (known - tall).abs() < 0.5) || !self.is_chosen(id) && self.writing.is_none() {
            tx.live_only();
        }
    }
}

// ---- The bars --------------------------------------------------------------------------------------

/// A button that shows whether it is the one in use.
fn choice(key: String, name: &str, on: bool) -> El {
    let e = tool(key, name.to_string()).checked(on).px(0.0);
    if on { e.fill(green()).hover_fill(green()) } else { e }
}

fn tool_button((t, name, key, i): (Tool, &'static str, &'static str, &'static Icon), s: &State) -> El {
    let on = s.draw.tool == t || t == Tool::Pen && s.draw.tool == Tool::Marker;
    choice(format!("tool-{name}"), name, on).help(format!("{name}  {key}"))
        .on_press(move |s: &mut State, tx: &mut Tx| s.take_tool(if s.draw.tool == t { Tool::Select } else { t }, tx))
        .child(icon(i, 20.0).color(if on { on_green() } else { ink() }))
}

/// Down the left side, where there is room.
pub fn side_bar(s: &State) -> El {
    bengkel_kit::over(rune::col().key("tools").role("toolbar").label("Drawing tools"), panel()).no_window_drag()
        .padding(6.0).gap(4.0).items_center().radius(RADIUS + 2.0)
        .children(Tool::ALL.map(|t| tool_button(t, s)))
}

/// On a phone, in place of the bar below.
pub fn low_bar(s: &State) -> El {
    let close = main_close();
    bar("tools", "Drawing tools").gap(3.0).child(close).children(Tool::ALL.into_iter().skip(1).map(|t| tool_button(t, s).min_w(40.0).shrink()))
}

fn main_close() -> El {
    icon_tool("tools-close", "Done drawing", &icons::CHECK).px(0.0).min_w(40.0).shrink()
        .on_press(|s: &mut State, tx: &mut Tx| {
            s.draw.open = false;
            s.take_tool(Tool::Select, tx);
        })
}

fn dot(ink: Ink, size: f32) -> El {
    el().size(size, size).radius(size / 2.0).fill(drawn::on_ground(ink)).border(1.0, line_2())
}

pub fn ink_name(ink: Ink) -> &'static str {
    match ink {
        Ink::Plain => "Plain",
        Ink::Red => "Red",
        Ink::Amber => "Amber",
        Ink::Green => "Green",
        Ink::Blue => "Blue",
        Ink::Violet => "Violet",
        Ink::Pink => "Pink",
    }
}

fn form_name(form: Form) -> &'static str {
    match form {
        Form::Box => "Box",
        Form::Round => "Pill",
        Form::Circle => "Circle",
        Form::Diamond => "Diamond",
        Form::Triangle => "Triangle",
        Form::Hexagon => "Hexagon",
    }
}

fn big_name(big: Big) -> &'static str {
    match big {
        Big::Small => "Small",
        Big::Medium => "Medium",
        Big::Large => "Large",
        Big::Huge => "Huge",
    }
}

fn bend_name(bend: Bend) -> (&'static str, &'static Icon) {
    match bend {
        Bend::Curve => ("Curved", &icons::CURVED),
        Bend::Straight => ("Straight", &icons::STRAIGHT),
        Bend::Corner => ("With corners", &icons::CORNERED),
    }
}

/// A button that opens a list to choose one from.
pub fn chooser(s: &State, key: &'static str, name: &'static str, face: El, entries: Vec<MenuEntry>, k: &Kit, layer: &mut Vec<El>) -> El {
    let closed = rune_kit::MenuState::default();
    let menu = Menu::new(key).label(name)
        .open_state(s.menus.get(key).unwrap_or(&closed), move |s: &mut State| s.menus.entry(key).or_default())
        .min_width(180.0)
        .trigger(tool(format!("{key}-button"), name).help(name).child(face));
    entries.into_iter().fold(menu, crate::menus::with).build(k, layer)
}

fn inks(now: Ink, set: impl Fn(&mut State, Ink, &mut Tx) + Clone + 'static) -> Vec<MenuEntry> {
    Ink::ALL.iter().map(|ink| {
        let (ink, set) = (*ink, set.clone());
        MenuEntry::item(MenuItem::new(ink_name(ink)).lead(dot(ink, 18.0)).radio(ink == now)
            .on_select_tx(move |s: &mut State, tx: &mut Tx| set(s, ink, tx)))
    }).collect()
}

fn own_ink(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    chooser(s, "own-ink", "Colour", dot(s.draw.ink, 20.0), inks(s.draw.ink, |s, ink, _| s.draw.ink = ink), k, layer)
}

fn words(words: &'static str) -> El {
    text(words).font(WORDS).color(ink_2()).px(10.0)
}

fn rule() -> El {
    el().size(1.0, 26.0).fill(line_2())
}

/// What the tool in hand can be set to.
pub fn options(s: &State, k: &Kit, layer: &mut Vec<El>, narrow: bool) -> Option<El> {
    let b = bar("options", "How the tool draws").transition(rune::Transition::offset(0.0, 8.0));
    // On a phone the bar with Undo in it makes room for the tools.
    let b = if !s.folds() { b } else {
        b.child(crate::controls::faded(icon_tool("undo", "Undo", &icons::UNDO), s.board.can_undo()).on_press(State::undo)).child(rule())
    };
    Some(match s.draw.tool {
        Tool::Select => return None,
        Tool::Words => b.children(Big::ALL.iter().map(|big| {
            let (big, on) = (*big, s.draw.big == *big);
            choice(format!("big-{}", big_name(big)), big_name(big), on).help(big_name(big)).on_press(move |s: &mut State| s.draw.big = big)
                .child(text("A").font(TextSize(big).style()).color(if on { on_green() } else { ink() }))
        })).child(own_ink(s, k, layer)),
        Tool::Shape => {
            let forms = Form::ALL.iter().map(|form| {
                let (form, on) = (*form, s.draw.form == *form);
                choice(format!("form-{}", form_name(form)), form_name(form), on).help(form_name(form)).on_press(move |s: &mut State| s.draw.form = form)
                    .child(drawn::form_icon(form, if on { on_green() } else { ink() }))
            });
            // A phone has no room for all six beside Undo.
            let b = if narrow { b.child(form_chooser(s, s.draw.form, |s, form, _| s.draw.form = form, k, layer)) } else { b.children(forms) };
            b.child(own_ink(s, k, layer))
        }
        Tool::Arrow => b.children(Bend::ALL.iter().map(|bend| {
            let (bend, on, (name, i)) = (*bend, s.draw.bend == *bend, bend_name(*bend));
            choice(format!("bend-{name}"), name, on).help(name).on_press(move |s: &mut State| s.draw.bend = bend)
                .child(icon(i, 20.0).color(if on { on_green() } else { ink() }))
        })).child(own_ink(s, k, layer)),
        Tool::Pen | Tool::Marker => pen_options(s, b, narrow, k, layer),
        t => b.child(words(t.hint())),
    })
}

/// How a size of text looks on its button.
struct TextSize(Big);

impl TextSize {
    fn style(&self) -> rune::TextStyle {
        let size = match self.0 {
            Big::Small => 13.0,
            Big::Medium => 17.0,
            Big::Large => 22.0,
            Big::Huge => 28.0,
        };
        rune::TextStyle { size, ..CARD_TITLE }
    }
}

fn pen_options(s: &State, b: El, narrow: bool, k: &Kit, layer: &mut Vec<El>) -> El {
    let marker = s.draw.tool == Tool::Marker;
    let n = usize::from(marker);
    let Pen { ink: now, wide: width } = s.draw.pens[n];
    let kinds = [(Tool::Pen, "Pen", &icons::PEN), (Tool::Marker, "Marker", &icons::MARKER)].map(|(t, name, i)| {
        let on = s.draw.tool == t;
        choice(format!("kind-{name}"), name, on).help(name).on_press(move |s: &mut State, tx: &mut Tx| s.take_tool(t, tx))
            .child(icon(i, 20.0).color(if on { on_green() } else { ink() }))
    });
    let widths = WIDE[n].map(|wide| {
        let (on, name) = (width == wide, format!("{wide} points wide"));
        let size = if marker { f32::from(wide) * 0.42 + 3.0 } else { f32::from(wide) * 1.4 + 2.0 };
        choice(format!("wide-{wide}"), &name, on).help(name).on_press(move |s: &mut State| s.draw.pens[n].wide = wide)
            .child(el().size(size, size).radius(size / 2.0).fill(if on { on_green() } else { ink() }))
    });
    let b = b.children(kinds);
    if narrow {
        let set = move |s: &mut State, ink, _: &mut Tx| s.draw.pens[n].ink = ink;
        let sizes = WIDE[n].map(|wide| MenuEntry::item(MenuItem::new(format!("{wide} points wide")).radio(width == wide)
            .on_select(move |s: &mut State| s.draw.pens[n].wide = wide)));
        return b.child(chooser(s, "pen-wide", "How wide", el().size(18.0, f32::from(width).clamp(2.0, 16.0)).radius(8.0).fill(ink()), sizes.into(), k, layer))
            .child(chooser(s, "pen-ink", "Colour", dot(now, 20.0), inks(now, set), k, layer));
    }
    let swatches = Ink::ALL.iter().map(|ink| {
        let (ink, on) = (*ink, now == *ink);
        tool(format!("ink-{}", ink_name(ink)), ink_name(ink)).checked(on).px(0.0).min_w(36.0).fill(rune::Color::TRANSPARENT).help(ink_name(ink))
            .on_press(move |s: &mut State| s.draw.pens[n].ink = ink)
            .child(el().size(28.0, 28.0).radius(14.0).center().border(if on { 2.0 } else { 0.0 }, green()).child(dot(ink, 20.0)))
    });
    b.child(rule()).children(widths).child(rule()).children(swatches)
}

pub fn form_chooser(s: &State, now: Form, set: impl Fn(&mut State, Form, &mut Tx) + Clone + 'static, k: &Kit, layer: &mut Vec<El>) -> El {
    let entries = Form::ALL.iter().map(|form| {
        let (form, set) = (*form, set.clone());
        MenuEntry::item(MenuItem::new(form_name(form)).lead(drawn::form_icon(form, ink())).radio(form == now)
            .on_select_tx(move |s: &mut State, tx: &mut Tx| set(s, form, tx)))
    }).collect();
    chooser(s, "own-form", "Shape", drawn::form_icon(now, ink()), entries, k, layer)
}

/// What can be changed about one drawn thing that is picked up: buttons for its bar.
pub fn for_drawn(s: &State, item: &Item, k: &Kit, layer: &mut Vec<El>) -> Vec<El> {
    let id = item.id;
    let mut all = Vec::new();
    match &item.what {
        What::Words { big, .. } => {
            let sizes = Big::ALL.iter().map(|b| {
                let b = *b;
                MenuEntry::item(MenuItem::new(big_name(b)).lead(text("A").font(TextSize(b).style()).color(ink())).radio(b == *big)
                    .on_select_tx(move |s: &mut State, tx: &mut Tx| s.set_big(id, b, tx)))
            }).collect();
            all.push(chooser(s, "size", "Size", text("A").font(TextSize(*big).style()).color(ink()), sizes, k, layer));
        }
        What::Shape { form, .. } => all.push(form_chooser(s, *form, move |s, to, tx| {
            s.board.update(id, None, |i| if let What::Shape { form, .. } = &mut i.what { *form = to });
            s.changed(tx);
        }, k, layer)),
        What::Arrow { bend, tips, .. } => {
            let mut ways: Vec<MenuEntry> = Bend::ALL.iter().map(|b| {
                let (b, (name, i)) = (*b, bend_name(*b));
                MenuEntry::item(MenuItem::new(name).lead(icon(i, 20.0).color(ink_2())).radio(b == *bend).on_select_tx(move |s: &mut State, tx: &mut Tx| {
                    s.board.update(id, None, |i| if let What::Arrow { bend, .. } = &mut i.what { *bend = b });
                    s.changed(tx);
                }))
            }).collect();
            ways.push(MenuEntry::Separator);
            ways.extend(Tips::ALL.iter().map(|t| {
                let (t, name) = (*t, match t { Tips::End => "Point at the end", Tips::Both => "Points at both ends", Tips::None => "Only a line" });
                MenuEntry::item(MenuItem::new(name).radio(t == *tips).on_select_tx(move |s: &mut State, tx: &mut Tx| {
                    s.board.update(id, None, |i| if let What::Arrow { tips, .. } = &mut i.what { *tips = t });
                    s.changed(tx);
                }))
            }));
            all.push(chooser(s, "way", "Way of the arrow", icon(bend_name(*bend).1, 20.0).color(ink()), ways, k, layer));
        }
        _ => {}
    }
    if let Some(now) = item.what.ink() {
        all.push(chooser(s, "ink", "Colour", dot(now, 20.0), inks(now, |s, ink, tx| s.color_chosen(ink, tx)), k, layer));
    }
    all
}

/// Over the whole board while a tool is in the hand.
pub fn sheet(s: &State) -> Option<El> {
    let cursor = match s.draw.tool {
        Tool::Select => return None,
        Tool::Hand => Cursor::Grab,
        Tool::Words => Cursor::Text,
        _ => Cursor::Crosshair,
    };
    Some(el().key("sheet").absolute(0.0, 0.0).w_full().h_full().a11y_hidden().cursor(cursor)
        .pointer_buttons(hands::buttons()).on_drag(State::use_tool))
}

/// Dots at the sides of a thing in hand, to pull an arrow out of.
pub fn handles(id: Id, [w, h]: [f32; 2]) -> Vec<El> {
    [[w / 2.0, -20.0], [w + 20.0, h / 2.0], [w / 2.0, h + 20.0], [-20.0, h / 2.0]].into_iter().enumerate().map(|(n, [x, y])| {
        el().key(format!("pull-{n}")).absolute(x - 13.0, y - 13.0).size(26.0, 26.0).center().cursor(Cursor::Crosshair).a11y_hidden()
            .on_drag(move |s: &mut State, d, tx| s.pull_arrow(id, d, tx))
            .child(row().size(10.0, 10.0).radius(5.0).fill(dark(green_bright)).opacity(0.85).inert())
    }).collect()
}
