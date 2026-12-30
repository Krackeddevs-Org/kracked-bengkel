//! The whole screen: the board, and the bars that float above it.

use bengkel_kit::{bar, icon_tool, icons, main_tool, over, theme::*, tool};
use bengkel_model::{Item, Trouble, What};
use rune::{Align, Cursor, Cx, El, Icon, LiveRegion, PointerButton, Tx, col, el, icon, row, text};
use rune_kit::{Kit, Menu, MenuItem};

use crate::controls::faded;
use crate::draw::{self, Tool};
use crate::ground;
use crate::places::{At, Here};
use crate::state::{Kept, LOW, NARROW, State};
use crate::things::thing;
use crate::{device, graph, hands, list, map, menus, packs, pages, pictures, present, settings, side, table_view};

/// From this width on the list lies beside everything else.
const ROOMY: f32 = 760.0;
const LIST: f32 = 272.0;
/// How wide a record or the parts of a view are, beside their database.
const SIDE: f32 = 372.0;

fn board(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let items = &s.board.desk().items;
    let of = items.len();
    // The one in hand lies on top, and stays there however far the board moves.
    let frame = |i: &Item| matches!(i.what, What::Frame { .. });
    let on_top = |i: &Item| s.picked == Some(i.id) && !frame(i);
    let near = |i: &Item| s.current == Some(i.id) || s.scene.shows(s.rect_of(i));
    // Frames lie under everything, a large one under the small ones in it.
    let mut frames: Vec<_> = items.iter().enumerate().filter(|(_, i)| frame(i) && near(i)).collect();
    frames.sort_by(|(_, a), (_, b)| (b.size[0] * b.size[1]).total_cmp(&(a.size[0] * a.size[1])));
    let things = frames.into_iter()
        .chain(items.iter().enumerate().filter(|(_, i)| !frame(i) && !on_top(i) && near(i)))
        .chain(items.iter().enumerate().filter(|(_, i)| on_top(i)))
        .map(|(n, i)| thing(s, i, n + 1, of, k, layer));
    let world = el().key("world").absolute(0.0, 0.0).size(1.0, 1.0).origin(0.0, 0.0)
        .live_scale(&s.camera.zoom).live_offset(&s.camera.pan)
        .children(things);
    // A browser shows its own menu in a text field only where nothing around the field drags with the right button.
    // So while someone writes, the ground and the other things do that themselves.
    let bare = s.writing.as_ref().map(|_| {
        let bare = el().key("bare").absolute(0.0, 0.0).w_full().h_full().a11y_hidden();
        menus::held(bare.pointer_buttons(hands::buttons()).on_drag(State::drag_board), None)
    });
    let board = el().key("board");
    let board = if s.writing.is_some() { board } else { menus::held(board, None) };
    board.role("group").label("Board")
        .description("Arrow keys move the board. Plus and minus zoom. Zero shows everything. C adds a card, N a note, K a task list, I a picture or a file. T, S, A, F and P are for text, shapes, arrows, frames and the pen.")
        .absolute(0.0, 0.0).w_full().h_full().clip_soft(0.0).focusable(true)
        .focus_ring(2.0, -3.0, green_bright())
        .cursor(if hands::right_drags() { Cursor::Default } else { Cursor::Grab })
        .on_layout_tx(|s: &mut State, [_, _, w, h], tx| {
            let before = s.camera.resize([w, h]);
            if before == [0.0; 2] {
                s.camera.lamp.snap([w * 0.5, h * 0.36]);
                let start = s.start_place();
                s.show_next = None;
                s.camera.set(start.zoom, start.pan);
                s.map_window();
            }
            if before == [w, h] { s.moved(tx) } else { s.resized(tx) }
        })
        .on_pointer_move_local(|s: &mut State, e: rune::PointerEvent, tx: &mut Tx| {
            // Only the lamp follows the hand; the other grounds have nothing to draw again.
            if look() == Look::Lamp {
                s.camera.lamp.set([e.x, e.y]);
            }
            tx.live_only();
        })
        .pointer_buttons(if s.writing.is_some() { vec![PointerButton::Middle] } else { hands::buttons() })
        .on_drag(State::drag_board).on_wheel(State::wheel).on_magnify(State::pinch)
        .on_key(State::board_key)
        .on_secondary_press_local(|s: &mut State, p, tx| s.click_menu(None, p, tx))
        .child(ground::ground(&s.camera)).children(bare).child(world)
        .children(ground::lamp(&s.camera))
        .children((of == 0 && s.draw.tool == Tool::Select).then(empty))
        .children(draw::sheet(s))
        .child(el().key("live").absolute(0.0, 0.0).w_full().h_full().inert().live_shape(&s.draw.live))
        .children(dark(|| present::stage(s)))
        // While Space is held a hand lies over everything, and moves all of it.
        .children(s.space.map(|_| {
            el().key("hand").absolute(0.0, 0.0).w_full().h_full().a11y_hidden().cursor(Cursor::Grab).on_drag(State::drag_by_hand)
        }))
}

fn empty() -> El {
    // Written on the mat itself, not on paper.
    dark(|| col().key("empty").absolute(0.0, 0.0).w_full().h_full().center().gap(6.0)
        .child(text("Nothing here yet").font(TITLE).color(ink()).inert())
        .child(text("Add a card, a note or a widget to begin.").font(WORDS).color(ink_2()).inert())
        .child(over(tool("empty-packs", "Look at starter packs"), panel()).mt(10.0)
            .child(icon(&icons::PACKS, 18.0).color(green()))
            .child(text("Look at starter packs").font(CARD_TITLE).color(ink()))
            .on_press(|s: &mut State, tx: &mut Tx| s.go_to(At::Packs, tx))))
}

fn toolbar(s: &State, k: &Kit, layer: &mut Vec<El>, narrow: bool) -> El {
    let percent = text("100%").key("percent").font(NUMBER).color(ink()).w(44.0)
        .align(Align::Center).live_text(&s.camera.percent);
    type Make = fn(bengkel_model::Id, [f32; 2]) -> Item;
    let kind = |name: &'static str, i: &'static Icon, make: Make| {
        MenuItem::new(name).lead(icon(i, 20.0).color(green()))
            .on_select_tx(move |s: &mut State, tx: &mut Tx| s.add(make, tx))
    };
    let add = Menu::new("add").label("Add to the board")
        .open_state(&s.add_menu, |s: &mut State| &mut s.add_menu)
        .min_width(200.0)
        .trigger(main_tool("add-button", "Add to the board")
            .child(icon(&icons::PLUS, 20.0).color(on_green()))
            .child(text("Add").font(CARD_TITLE).color(on_green())))
        .item(kind("Card", &icons::CARD, Item::card).shortcut("C"))
        .item(kind("Note", &icons::NOTE, Item::note).shortcut("N"))
        .item(kind("Task list", &icons::LIST, Item::list).shortcut("K"))
        .item(MenuItem::new("Picture or file").lead(icon(&icons::PICTURE, 20.0).color(green())).shortcut("I")
            .on_select(|s: &mut State| s.choose_files(None)))
        .separator()
        .item(kind("Database list", &icons::ROWS, Item::records))
        .item(kind("Focus timer", &icons::TIMER, Item::timer))
        .item(kind("Countdown", &icons::FLAG, Item::countdown))
        .item(kind("Goal", &icons::GOAL, Item::goal))
        .item(kind("Habits", &icons::HABITS, Item::habits))
        .item(kind("Links", &icons::LINK, Item::links))
        .separator()
        .item(MenuItem::new("Starter packs").lead(icon(&icons::PACKS, 20.0).color(green()))
            .on_select_tx(|s: &mut State, tx: &mut Tx| s.go_to(At::Packs, tx)))
        .build(k, layer);
    if s.draw.open && s.folds() {
        return draw::low_bar(s);
    }
    let draw = s.folds().then(|| icon_tool("draw", "Draw", &icons::PEN).on_press(|s: &mut State| s.draw.open = true));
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
    b.child(icon_tool("show-all", "Show everything", &icons::ALL).on_press(State::show_all)).children(draw).child(add)
}

/// What can be done with the thing in hand.
fn in_hand(s: &State, k: &Kit, layer: &mut Vec<El>, narrow: bool) -> Option<El> {
    if s.draw.tool != Tool::Select {
        return draw::options(s, k, layer, narrow);
    }
    if s.many_in_hand() {
        return Some(many_in_hand(s, k, layer, narrow));
    }
    let item = s.in_hand()?;
    let (id, widget) = (item.id, item.what.is_widget());
    let short = narrow && item.what.keeps_size();
    let words = |key, name, i, word| words_tool(key, name, i, word, short);
    let b = bar("in-hand", "The thing you picked up").transition(rune::Transition::offset(0.0, 8.0));
    if item.locked {
        return Some(b.child(words_tool("unlock", "Unlock it", &icons::UNLOCK, "Unlock", false).on_press(|s: &mut State, tx: &mut Tx| s.lock(false, tx)))
            .child(words_tool("copy", "Make a copy", &icons::COPY, "Copy", false).on_press(State::copy_chosen)));
    }
    let b = match item.what {
        What::Frame { .. } => {
            b.child(words("present", "Present from here", &icons::PRESENT, "Present").on_press(move |s: &mut State, tx: &mut Tx| s.present(Some(id), tx)))
                .child(words("write", "Rename it", &icons::PENCIL, "Rename").on_press(move |s: &mut State, tx: &mut Tx| s.write(id, None, tx)))
        }
        What::Stroke { .. } => b,
        What::File { .. } => b.child(words("write", "Rename it", &icons::PENCIL, "Rename").on_press(move |s: &mut State, tx: &mut Tx| s.write(id, None, tx)))
            .child(pictures::save_button(id, short)),
        _ => b
                    .child(if widget { words("write", "Change it", &icons::PENCIL, "Change") } else { words("write", "Write in it", &icons::PENCIL, "Write") }
            .on_press(move |s: &mut State, tx: &mut Tx| s.write(id, None, tx))),
    };
    Some(b.children(draw::for_drawn(s, item, k, layer))
        .child(words("copy", "Make a copy", &icons::COPY, "Copy").on_press(State::copy_chosen))
        .child(words("remove", "Remove it", &icons::BIN, "Remove")
            .on_press(move |s: &mut State, tx: &mut Tx| s.remove(id, tx))))
}

fn words_tool(key: &'static str, name: &'static str, i: &'static Icon, word: &'static str, short: bool) -> El {
    let e = tool(key, name).gap(6.0).child(icon(i, 18.0).color(ink()));
    if short { e.help(name) } else { e.child(text(word).font(CARD_TITLE).color(ink())) }
}

/// What can be done with several things.
fn many_in_hand(s: &State, k: &Kit, layer: &mut Vec<El>, narrow: bool) -> El {
    let count = text(format!("{} picked", s.many.len())).font(CARD_TITLE).color(ink()).px(8.0);
    let line = row().gap(6.0).items_center().child(icon(&icons::TO_LEFT, 18.0).color(ink()))
        .children((!narrow).then(|| text("Line up").font(CARD_TITLE).color(ink())));
    let lines = draw::chooser(s, "line-up", "Line up", line, menus::lines(s), k, layer);
    bar("in-hand", "The things you picked up").transition(rune::Transition::offset(0.0, 8.0)).child(count).child(lines)
        .children(s.pair().map(|_| words_tool("connect", "Connect them with an arrow", &icons::ARROW, "Connect", narrow).on_press(State::connect)))
        .child(words_tool("copy", "Make copies", &icons::COPY, "Copy", narrow).on_press(State::copy_chosen))
        .child(words_tool("remove", "Remove them", &icons::BIN, "Remove", narrow).on_press(State::remove_chosen))
}

fn told(s: &State) -> Option<El> {
    let t = s.told.as_ref()?;
    let undo = t.can_undo.then(|| {
        tool("told-undo", "Undo").h(36.0).fill(green().alpha(0.14)).hover_fill(green().alpha(0.24))
            .child(text("Undo").font(CARD_TITLE).color(green())).on_press(State::undo)
    });
    let close = tool("told-close", "Close").h(36.0).min_w(36.0).px(8.0).fill(raised())
        .child(icon(&icons::CLOSE, 18.0).color(ink_2())).on_press(|s: &mut State| s.told = None);
    Some(over(row().key("told"), raised()).no_window_drag().max_w(420.0).padding(6.0).gap(6.0).items_center()
        .radius(RADIUS)
        .transition(rune::Transition::offset(0.0, 8.0))
        .child(text(t.words.clone()).font(WORDS).color(ink()).px(10.0).wrap().shrink())
        .children(undo).child(close))
}

fn header(s: &State, k: &Kit, layer: &mut Vec<El>, w: f32) -> El {
    let (dot, words) = match s.kept() {
        Kept::Nowhere => (red(), "Not saved"),
        Kept::Device => (green(), "Saved on this device"),
    };
    let state = row().key("saved").gap(6.0).items_center()
        .child(el().size(6.0, 6.0).radius(3.0).fill(dot))
        .child(text(words).font(SMALL).color(if s.kept() == Kept::Nowhere { red() } else { ink_2() }));
    let brand = over(col().key("brand"), panel()).no_window_drag().px(14.0).h(52.0).justify_center().gap(2.0)
        .radius(RADIUS)
        .child(text("Kracked Bengkel").font(BRAND).color(ink()).role("heading").level(1))
        .child(state);
    let kept = !s.keeper.unreadable().is_empty();
    let menu = Menu::new("more").label("More")
        .open_state(&s.more_menu, |s: &mut State| &mut s.more_menu)
        .min_width(240.0)
        .trigger(over(icon_tool("more-button", "More", &icons::MORE), panel()).size(52.0, 52.0).radius(RADIUS))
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
    let menu = if s.here.at != At::Board { menu } else {
        let menu = menu.separator().item(MenuItem::new("Present the frames").key("open-present").lead(icon(&icons::PRESENT, 20.0).color(ink_2()))
            .on_select_tx(|s: &mut State, tx: &mut Tx| s.present(None, tx)));
        menu.separator().item(MenuItem::new("Empty the board").danger(true).lead(icon(&icons::BIN, 20.0).color(red()))
            .on_select_tx(State::clear))
    };
    let menu = menu.separator().item(MenuItem::new("Look and controls").key("open-settings").lead(icon(&icons::SLIDERS, 20.0).color(ink_2()))
        .on_select_tx(|s: &mut State, tx: &mut Tx| s.show_settings(true, tx))).build(k, layer);
    // Something to show, and room for a button to show it with.
    let show = (s.here.at == At::Board && w >= ROOMY && present::can(s)).then(|| {
        over(tool("present-all", "Present the frames"), panel()).h(52.0).px(16.0).radius(RADIUS).child(icon(&icons::PRESENT, 20.0).color(green()))
            .child(text("Present").font(CARD_TITLE).color(ink())).on_press(|s: &mut State, tx: &mut Tx| s.present(None, tx))
    });
    row().key("header").w_full().gap(8.0).items_center().child(list_button(s, w >= ROOMY)).child(brand).child(el().grow(1.0).inert()).children(show).child(menu)
}

fn list_button(s: &State, roomy: bool) -> El {
    // Over the rest, on a screen without room for both, it is a step in the browser's history.
    let on = s.here.list || s.list_open;
    over(icon_tool("list-button", "Pages and databases", &icons::PANEL), if on { raised() } else { panel() })
        .size(52.0, 52.0).radius(RADIUS).expanded(on)
        .on_press(move |s: &mut State, tx: &mut Tx| {
            let there = Here { list: !s.here.list, ..s.here };
            match (s.here.list, roomy) {
                (true, _) => s.close(there, tx),
                (false, true) => s.toggle_list(),
                (false, false) => s.visit(there, tx),
            }
        })
}

/// Why the board isn't saved where it should be, and what helps.
fn trouble(s: &State) -> Option<El> {
    const COPY: &str = "Download a copy";
    const RELOAD: &str = "Reload";
    let (color, words, help) = match (s.kept(), s.trouble) {
        (Kept::Nowhere, Some(Trouble::Full)) => (red(), "This browser has no room left for your board. Download a copy so nothing is lost, then remove what you no longer need.", COPY),
        (Kept::Nowhere, Some(Trouble::Blocked)) => (red(), "This browser keeps nothing for this page, as in a private window. Download a copy before you close it.", COPY),
        (Kept::Nowhere, Some(Trouble::Newer)) => (red(), "A newer Kracked Bengkel has saved this board. Reload the page to go on with it.", RELOAD),
        _ => return None,
    };
    Some(over(col().key("trouble"), solid(panel_2()).mix(color, 0.03)).no_window_drag().live_region(LiveRegion::Assertive).max_w(460.0)
        .padding(14.0).gap(10.0).radius(RADIUS).border(1.0, color.alpha(0.5))
        .child(text(words).font(WORDS.lh(20.0)).color(ink()).wrap().w_full())
        .child(row().child(tool("trouble-help", help).fill(raised())
            .on_press(move |s: &mut State| match help {
                RELOAD => device::reload(),
                _ => s.download(),
            })
            .child(text(help).font(CARD_TITLE).color(ink())))))
}

/// The bar for what is being shown, and what floats just above it.
fn tools(s: &State, k: &Kit, layer: &mut Vec<El>, narrow: bool) -> Vec<El> {
    match s.here.at {
        At::Board => in_hand(s, k, layer, narrow).into_iter().chain([toolbar(s, k, layer, narrow)]).collect(),
        At::Page(_) => pages::page_bar(s, k, layer, narrow),
        At::Table(_) => vec![table_view::table_bar(s, k, layer)],
        At::Packs => Vec::new(),
        At::Graph => vec![bar("graph-tools", "Graph tools")
            .child(icon_tool("graph-out", "Zoom out", &icons::MINUS)
                .on_press(|s: &mut State, tx: &mut Tx| s.zoom_graph(0.8, tx)))
            .child(icon_tool("graph-in", "Zoom in", &icons::PLUS)
                .on_press(|s: &mut State, tx: &mut Tx| s.zoom_graph(1.25, tx)))
            .child(icon_tool("graph-all", "Show everything", &icons::ALL).on_press(State::show_whole_graph))],
    }
}

#[cfg(test)]
thread_local! {
    /// How often everything was laid out.
    pub static DRAWN: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    #[cfg(test)]
    DRAWN.set(DRAWN.get() + 1);
    cx.focus_ring(2.0, 2.0, green_bright());
    let (w, h) = cx.window_size();
    let narrow = w < NARROW;
    s.camera.window([w, h]);
    let [top, right, bottom, left] = cx.safe_area();
    // Pages and databases end where a phone's keyboard begins, also where it lies over the app.
    let bottom = if s.here.at == At::Board { bottom } else { bottom.max(cx.keyboard_inset()) };
    let gap = 12.0;
    let (k, mut layer) = (bengkel_kit::kit(), Vec::new());

    // Beside the rest where there is room for both, else over it.
    let tight = s.here.at == At::Board && s.tight();
    let listed = !tight && (s.here.list || s.list_open);
    let whole = s.here.list && w < ROOMY;
    let beside = listed && w >= ROOMY;
    let left_edge = left + if beside { LIST + gap } else { 0.0 };
    let room = w - left_edge - right;
    let side = side::side(s, &k, &mut layer).filter(|_| !whole);
    let side_beside = side.is_some() && room >= SIDE + 480.0;
    let covered = whole || side.is_some() && !side_beside;
    let settings = s.settings && s.here.at == At::Board && !covered;
    let right_edge = right + if side_beside { SIDE + gap } else if settings && !narrow { settings::WIDE + gap } else { 0.0 };

    s.safe.set([top, right, bottom, left_edge]);
    s.full.set(cx.is_full_screen());
    s.cover();
    if s.show.is_some() && s.here.at == At::Board {
        return rune_kit::root(el().w_full().h_full().fill(bg()).child(board(s, &k, &mut layer)), layer);
    }
    if tight {
        return rune_kit::root(el().w_full().h_full().fill(bg()).child(board(s, &k, &mut layer)), layer);
    }
    // With a keyboard up there is little left to see, so the name and the menu step aside too.
    let alone = h - bottom < LOW && !whole && (s.is_writing_page() || side.is_some() && covered);
    let head = top + if alone { 8.0 } else { 72.0 };
    let edges = [top + 76.0, right, bottom + 84.0, left_edge];
    let under_header = |left: f32, right: f32, e: El| {
        el().key("content").pin(Some(left), Some(head), Some(right), Some(bottom)).child(e)
    };
    let content = match s.here.at {
        _ if whole => under_header(left, right, list::list(s, &k, &mut layer, true)),
        _ if covered => el(),
        At::Board => board(s, &k, &mut layer),
        At::Packs => under_header(left_edge, right_edge, packs::packs(s, room)),
        At::Graph => graph::graph(s, edges),
        At::Page(_) => under_header(left_edge, right_edge, pages::page(s, &k, &mut layer)),
        At::Table(_) => {
            let size = [room - (right_edge - right), h - head - bottom];
            under_header(left_edge, right_edge, table_view::table(s, &k, &mut layer, size, narrow))
        }
    };
    let list = beside.then(|| {
        el().key("list-place").pin(Some(gap + left), Some(top + 76.0), None, Some(16.0 + bottom)).w(LIST)
            .child(list::list(s, &k, &mut layer, false))
    });
    let side = side.map(|e| {
        let place = el().key("side-place");
        let place = if side_beside {
            place.pin(None, Some(top + 76.0), Some(gap + right), Some(16.0 + bottom)).w(SIDE)
        } else {
            place.pin(Some(gap + left_edge), Some(head + 4.0), Some(gap + right), Some(gap + bottom))
        };
        place.child(e)
    });
    let above = (!alone).then(|| {
        col().key("above").pin(Some(gap + left), Some(gap + top), Some(gap + right), None).gap(8.0)
            .transition(rune::Transition::offset(0.0, -8.0))
            .child(dark(|| header(s, &dark(bengkel_kit::kit), &mut layer, w))).children(dark(|| trouble(s)))
    });
    let below = col().key("below").pin(Some(gap + left_edge), None, Some(gap + right_edge), Some(16.0 + bottom)).gap(8.0)
        .transition(rune::Transition::offset(0.0, 8.0)).items_center().children(dark(|| told(s)));
    let below = if covered { below } else { below.children(dark(|| tools(s, &dark(bengkel_kit::kit), &mut layer, narrow))) };
    dark(|| menus::click_menu(s, &dark(bengkel_kit::kit), &mut layer));
    let settings = settings.then(|| {
        let place = el().key("settings-place");
        let place = if narrow {
            place.pin(Some(gap + left), None, Some(gap + right), Some(gap + bottom)).h((h - top - bottom) * settings::LOWER)
        } else {
            place.pin(None, Some(top + 76.0), Some(gap + right), Some(16.0 + bottom)).w(settings::WIDE)
        };
        place.child(settings::panel_of(s, narrow))
    });
    // The drawing tools and the small map keep to the sides of the board.
    let plain = s.here.at == At::Board && !whole && !covered;
    let tools_place = (plain && !s.folds()).then(|| {
        rune::row().key("tools-place").pin(Some(gap + left_edge), Some(top + 76.0), None, Some(16.0 + bottom)).items_center()
            .child(dark(|| draw::side_bar(s)))
    });
    let map_place = (plain && settings.is_none() && !s.folds() && room - (right_edge - right) >= map::ROOM).then(|| dark(|| map::map(s))).flatten()
        .map(|e| el().key("map-place").pin(None, None, Some(gap + right_edge), Some(16.0 + bottom)).child(e));
    let page = el().w_full().h_full().fill(bg()).child(content).children(tools_place).children(map_place).children(list).children(side).children(above).child(below).children(settings).children(pictures::drop_here(s));
    rune_kit::root(page, layer)
}
