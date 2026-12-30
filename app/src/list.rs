//! The list of everything: the board, the pages one inside the other, the databases and the graph.

use bengkel_kit::{icon_tool, icons, theme::*};
use bengkel_model::Preset;
use rune::{Color, Current, Cursor, El, Icon, Tx, col, el, icon, row, text};
use rune_kit::{Kit, Menu, MenuItem};

use crate::controls::quiet;
use crate::pages::named;
use crate::places::At;
use crate::state::State;

/// One place to go to.
fn place(key: String, i: &'static Icon, name: &str, depth: usize, to: At, on: bool) -> El {
    let e = row().key(key);
    let e = if on { e.current(Current::Page) } else { e };
    e.role("link").label(name.to_string()).focusable(true).h(44.0).grow(1.0).min_w(0.0)
        .pl(10.0 + 16.0 * depth.min(8) as f32).pr(6.0).gap(10.0).items_center().radius(10.0)
        .cursor(Cursor::Pointer).motion(SNAPPY).press_on_return().focus_ring(2.0, -2.0, green_bright())
        .on_press(move |s: &mut State, tx: &mut Tx| s.go_to(to, tx))
        .child(icon(i, 18.0).color(if on { green() } else { muted() }))
        .child(text(name.to_string()).font(WORDS).color(if on { ink() } else { ink_2() }).truncate().shrink())
}

/// The ground of the place someone is at, so that it stands out from the others.
fn ground(e: El, on: bool) -> El {
    row().w_full().h(44.0).radius(10.0).fill(if on { raised() } else { Color::TRANSPARENT }).hover_fill(raised()).child(e)
}

fn twig(s: &State, i: usize) -> El {
    let Some((twig, page)) = s.look.tree.get(i).and_then(|t| Some((t, s.board.desk().page(t.page)?))) else { return el() };
    let id = twig.page;
    let on = s.here.at == At::Page(id);
    let title = named(&page.title);
    let fold = twig.open.map(|open| {
        let name = format!("{} what is inside {title}", if open { "Hide" } else { "Show" });
        el().key(format!("fold-{id}")).role("button").label(name).expanded(open).focusable(true).size(40.0, 44.0).center()
            .radius(10.0).cursor(Cursor::Pointer).press_on_return().focus_ring(2.0, -2.0, green_bright())
            .on_press(move |s: &mut State| s.fold(id))
            .child(icon(if open { &icons::OPENED } else { &icons::RIGHT }, 16.0).color(muted()))
    });
    ground(place(format!("to-page-{id}"), &icons::PAGE, &title, twig.depth, At::Page(id), on), on).children(fold)
}

/// `whole`: it has the screen to itself.
pub fn list(s: &State, k: &Kit, layer: &mut Vec<El>, whole: bool) -> El {
    let head = |name: &'static str, add: El| {
        row().w_full().h(44.0).pl(10.0).mt(10.0).items_center()
            .child(text(name).font(SMALL).color(muted()).role("heading").level(2).grow(1.0)).child(add)
    };
    let add_page = icon_tool("add-page", "Add a page", &icons::PLUS).fill(Color::TRANSPARENT)
        .on_press(|s: &mut State, tx: &mut Tx| s.add_page(None, "", tx));
    let kind = |name: &'static str, more: &'static str, preset| {
        MenuItem::new(name).description(more).on_select_tx(move |s: &mut State, tx: &mut Tx| s.add_table(preset, tx))
    };
    let add_table = Menu::new("add-table").label("Add a database").min_width(230.0)
        .open_state(&s.table_menu, |s: &mut State| &mut s.table_menu)
        .trigger(icon_tool("add-table-button", "Add a database", &icons::PLUS).fill(Color::TRANSPARENT))
        .item(kind("Projects", "Status, date and who does it", Preset::Projects))
        .item(kind("Contacts", "Company, email and more", Preset::Contacts))
        .item(kind("Empty", "Only a name to begin with", Preset::Blank))
        .build(k, layer);
    let at = s.here.at;
    let pages = s.look.tree.len();
    let desk = s.board.desk();
    let tables = desk.tables.iter().map(|t| {
        let on = at == At::Table(t.id);
        ground(place(format!("to-table-{}", t.id), &icons::TABLE, &named(&t.name), 0, At::Table(t.id), on), on)
    });
    let all = col().w_full().padding(8.0).pb(if whole { 120.0 } else { 16.0 })
        .child(ground(place("to-board".into(), &icons::BOARD, "Board", 0, At::Board, at == At::Board), at == At::Board))
        .child(ground(place("to-graph".into(), &icons::GRAPH, "Graph", 0, At::Graph, at == At::Graph), at == At::Graph))
        .child(ground(place("to-packs".into(), &icons::PACKS, "Starter packs", 0, At::Packs, at == At::Packs), at == At::Packs))
        .child(head("Pages", add_page))
        .child(col().key("tree").w_full().virtual_rows(pages, 44.0,
            |s: &State, i| s.look.tree.get(i).map_or("gone".into(), |t| t.page.to_string().into()), twig))
        .children((pages == 0).then(|| row().child(quiet("first-page", "Write your first page", &icons::PLUS)
            .on_press(|s: &mut State, tx: &mut Tx| s.add_page(None, "", tx)))))
        .child(head("Databases", add_table))
        .children(tables)
        .children(desk.tables.is_empty().then(|| row().child(quiet("first-table", "Plan a project", &icons::PLUS)
            .on_press(|s: &mut State, tx: &mut Tx| s.add_table(Preset::Projects, tx)))));
    let e = col().key("list-of-all").role("navigation").label("Pages and databases").no_window_drag().w_full().h_full()
        .scroll(Default::default()).child(all);
    if whole { e } else { bengkel_kit::over(e, panel()).radius(RADIUS) }
}
