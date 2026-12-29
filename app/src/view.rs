//! The whole screen: the board, and the bars that float above it.

use bengkel_kit::{bar, icon_tool, icons, lift, main_tool, theme::*, tool};
use bengkel_model::{Item, Trouble};
use rune::{Align, Cursor, Cx, El, Icon, LiveRegion, Shape, Tx, canvas_live, col, el, icon, row, text};
use rune_kit::{Kit, Menu, MenuItem};

use crate::camera::Camera;
use crate::device;
use crate::state::{NARROW, State};
use crate::things::thing;

/// One screenful of dots, wide enough for the largest gap between them.
fn draw_dots([w, h]: [f32; 2]) -> Shape {
    let gap = Camera::dot_gap();
    let (columns, rows) = ((w / gap) as usize + 3, (h / gap) as usize + 3);
    let mut shape = Shape::new();
    for i in 0..columns * rows {
        let (x, y) = ((i % columns) as f32 * gap, (i / columns) as f32 * gap);
        shape = shape.rect([x - 0.75, y - 0.75, 1.5, 1.5], dot());
    }
    shape
}

fn board(s: &State, edges: [f32; 4]) -> El {
    let dots = canvas_live(&s.dots).key("dots").absolute(0.0, 0.0).size(4096.0, 4096.0)
        .origin(0.0, 0.0).live_scale(&s.camera.dots_zoom).live_offset(&s.camera.dots_pan)
        .a11y_hidden().inert();
    let items = &s.board.desk().items;
    let of = items.len();
    // The one in hand lies on top, and stays there however far the board moves.
    let on_top = |i: &Item| s.picked == Some(i.id);
    let near = |i: &Item| s.current == Some(i.id) || s.scene.shows(s.rect_of(i));
    let things = items.iter().enumerate().filter(|(_, i)| !on_top(i) && near(i))
        .chain(items.iter().enumerate().filter(|(_, i)| on_top(i)))
        .map(|(n, i)| thing(s, i, n + 1, of));
    let world = el().key("world").absolute(0.0, 0.0).size(1.0, 1.0).origin(0.0, 0.0)
        .live_scale(&s.camera.zoom).live_offset(&s.camera.pan)
        .children(things);
    el().key("board").role("group").label("Board")
        .description("Arrow keys move the board. Plus and minus zoom. Zero shows everything. C adds a card, N a note, T a task list.")
        .absolute(0.0, 0.0).w_full().h_full().clip_soft(0.0).focusable(true)
        .focus_ring(2.0, -3.0, green_bright()).cursor(Cursor::Grab)
        .on_layout_tx(move |s: &mut State, [_, _, w, h], tx| {
            let first = s.camera.resize([w, h]);
            s.camera.cover(edges);
            s.dots.set(draw_dots([w, h]));
            if first {
                let start = s.start_place();
                s.camera.set(start.zoom, start.pan);
            }
            s.moved(tx);
        })
        .on_drag(State::drag_board).on_wheel(State::wheel).on_magnify(State::pinch)
        .on_key(State::board_key)
        .child(dots).child(world)
        .children((of == 0).then(empty))
}

fn empty() -> El {
    col().key("empty").absolute(0.0, 0.0).w_full().h_full().center().gap(6.0).inert()
        .child(text("Nothing here yet").font(TITLE).color(ink()))
        .child(text("Add a card, a note or a task list to begin.").font(WORDS).color(ink_2()))
}

fn faded(e: El, on: bool) -> El {
    if on { e } else { e.opacity(0.4).disabled(true) }
}

fn toolbar(s: &State, k: &Kit, layer: &mut Vec<El>, narrow: bool) -> El {
    let percent = text("100%").key("percent").font(NUMBER).color(ink()).w(44.0)
        .align(Align::Center).live_text(&s.camera.percent);
    let kind = |name: &'static str, i: &'static Icon, key: &'static str, make: fn(bengkel_model::Id, [f32; 2]) -> Item| {
        MenuItem::new(name).lead(icon(i, 20.0).color(green())).shortcut(key)
            .on_select_tx(move |s: &mut State, tx: &mut Tx| s.add(make, tx))
    };
    let add = Menu::new("add").label("Add to the board")
        .open_state(&s.add_menu, |s: &mut State| &mut s.add_menu)
        .min_width(200.0)
        .trigger(main_tool("add-button", "Add to the board")
            .child(icon(&icons::PLUS, 20.0).color(on_green()))
            .child(text("Add").font(CARD_TITLE).color(on_green())))
        .item(kind("Card", &icons::CARD, "C", Item::card))
        .item(kind("Note", &icons::NOTE, "N", Item::note))
        .item(kind("Task list", &icons::LIST, "T", Item::list))
        .build(k, layer);
    let b = bar("toolbar", "Board tools")
        .child(faded(icon_tool("undo", "Undo", &icons::UNDO), s.board.can_undo()).on_press(State::undo))
        .child(faded(icon_tool("redo", "Do again", &icons::REDO), s.board.can_redo()).on_press(State::redo));
    // Two fingers zoom on a phone, where there is no room for buttons that do.
    let b = if narrow { b } else {
        b.child(icon_tool("zoom-out", "Zoom out", &icons::MINUS)
                .on_press(|s: &mut State, tx: &mut Tx| s.zoom_by(0.8, tx)))
            .child(tool("zoom-reset", "Back to full size").px(2.0).child(percent).on_press(State::full_size))
            .child(icon_tool("zoom-in", "Zoom in", &icons::PLUS)
                .on_press(|s: &mut State, tx: &mut Tx| s.zoom_by(1.25, tx)))
    };
    b.child(icon_tool("show-all", "Show everything", &icons::ALL).on_press(State::show_all)).child(add)
}

/// What can be done with the thing in hand.
fn in_hand(s: &State) -> Option<El> {
    let id = s.picked.filter(|_| s.writing.is_none() && s.dragged.is_none())?;
    s.board.get(id)?;
    let words = |key, name, i: &'static Icon, short: &'static str| {
        tool(key, name).gap(6.0).child(icon(i, 18.0).color(ink()))
            .child(text(short).font(CARD_TITLE).color(ink()))
    };
    Some(bar("in-hand", "The thing you picked up")
        .transition(rune::Transition::offset(0.0, 8.0))
        .child(words("write", "Write in it", &icons::PENCIL, "Write")
            .on_press(move |s: &mut State, tx: &mut Tx| s.write(id, None, tx)))
        .child(words("copy", "Make a copy", &icons::COPY, "Copy")
            .on_press(move |s: &mut State, tx: &mut Tx| s.copy(id, tx)))
        .child(words("remove", "Remove it", &icons::BIN, "Remove")
            .on_press(move |s: &mut State, tx: &mut Tx| s.remove(id, tx))))
}

fn told(s: &State) -> Option<El> {
    let t = s.told.as_ref()?;
    let undo = t.can_undo.then(|| {
        tool("told-undo", "Undo").h(36.0).fill(green().alpha(0.14)).hover_fill(green().alpha(0.24))
            .child(text("Undo").font(CARD_TITLE).color(green())).on_press(State::undo)
    });
    let close = tool("told-close", "Close").h(36.0).min_w(36.0).px(8.0).fill(raised())
        .child(icon(&icons::CLOSE, 18.0).color(ink_2())).on_press(|s: &mut State| s.told = None);
    Some(lift(row().key("told")).no_window_drag().max_w(420.0).padding(6.0).gap(6.0).items_center()
        .radius(RADIUS).fill(raised()).border(1.0, line_2())
        .transition(rune::Transition::offset(0.0, 8.0))
        .child(text(t.words.clone()).font(WORDS).color(ink()).px(10.0).wrap().shrink())
        .children(undo).child(close))
}

fn header(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let (dot, words) = match s.trouble {
        None => (green(), "Saved on this device"),
        Some(_) => (red(), "Not saved"),
    };
    let state = row().key("saved").gap(6.0).items_center()
        .child(el().size(6.0, 6.0).radius(3.0).fill(dot))
        .child(text(words).font(SMALL).color(if s.trouble.is_some() { red() } else { ink_2() }));
    let brand = lift(col().key("brand")).no_window_drag().px(14.0).h(52.0).justify_center().gap(2.0)
        .radius(RADIUS).fill(panel()).border(1.0, line_2())
        .child(text("Kracked Bengkel").font(BRAND).color(ink()).role("heading").level(1))
        .child(state);
    let kept = !s.keeper.unreadable().is_empty();
    let menu = Menu::new("more").label("More")
        .open_state(&s.more_menu, |s: &mut State| &mut s.more_menu)
        .min_width(240.0)
        .trigger(lift(icon_tool("more-button", "More", &icons::MORE)).size(52.0, 52.0).radius(RADIUS)
            .fill(panel()).border(1.0, line_2()))
        .item(MenuItem::new("Download a copy").lead(icon(&icons::DOWN, 20.0).color(ink_2()))
            .on_select(State::download))
        .item(MenuItem::new("Open a copy").lead(icon(&icons::UP, 20.0).color(ink_2()))
            .on_select(State::choose_file));
    let menu = if kept {
        menu.item(MenuItem::new("Download the unreadable board").lead(icon(&icons::DOWN, 20.0).color(red()))
            .on_select(State::download_unreadable))
    } else {
        menu
    };
    let menu = menu.separator()
        .item(MenuItem::new("Empty the board").danger(true).lead(icon(&icons::BIN, 20.0).color(red()))
            .on_select_tx(State::clear))
        .build(k, layer);
    row().key("header").w_full().gap(8.0).items_center().child(brand).child(el().grow(1.0).inert()).child(menu)
}

/// Why nothing is saved, and what helps.
fn trouble(s: &State) -> Option<El> {
    let (words, name) = match s.trouble? {
        Trouble::Full => ("This browser has no room left for your board. Download a copy so nothing is lost, then remove what you no longer need.", "Download a copy"),
        Trouble::Blocked => ("This browser keeps nothing for this page, as in a private window. Download a copy before you close it.", "Download a copy"),
        Trouble::Newer => ("A newer Kracked Bengkel has saved this board. Reload the page to go on with it.", "Reload"),
    };
    let newer = s.trouble == Some(Trouble::Newer);
    Some(lift(col().key("trouble")).no_window_drag().live_region(LiveRegion::Assertive).max_w(460.0)
        .padding(14.0).gap(10.0).radius(RADIUS).fill(panel_2().mix(red(), 0.03)).border(1.0, red().alpha(0.5))
        .child(text(words).font(WORDS.lh(20.0)).color(ink()).wrap().w_full())
        .child(row().child(tool("trouble-help", name).fill(raised())
            .on_press(move |s: &mut State| if newer { device::reload() } else { s.download() })
            .child(text(name).font(CARD_TITLE).color(ink())))))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    cx.focus_ring(2.0, 2.0, green_bright());
    let narrow = cx.window_size().0 < NARROW;
    let [top, right, bottom, left] = cx.safe_area();
    let side = 12.0;
    let edges = [top + 76.0, right, bottom + 84.0, left];
    let (k, mut layer) = (bengkel_kit::kit(), Vec::new());
    let above = col().pin(Some(side + left), Some(12.0 + top), Some(side + right), None).gap(8.0)
        .child(header(s, &k, &mut layer)).children(trouble(s));
    let below = col().pin(Some(side + left), None, Some(side + right), Some(16.0 + bottom)).gap(8.0)
        .items_center().children(told(s)).children(in_hand(s)).child(toolbar(s, &k, &mut layer, narrow));
    let page = el().w_full().h_full().fill(bg()).child(board(s, edges)).child(above).child(below);
    rune_kit::root(page, layer)
}
