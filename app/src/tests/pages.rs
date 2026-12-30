//! Pages, the list of everything, the graph, and what the browser's address says.

use std::rc::Rc;

use bengkel_model::{Clash, Page, merge};

use super::*;
use crate::places::{At, Here, Side};

impl Screen {
    fn page(&self, title: &str) -> &Rc<Page> {
        self.state().board.desk().pages.iter().find(|p| p.title == title).unwrap_or_else(|| panic!("no page “{title}”"))
    }

    /// A page with this in it, being read.
    fn new_page(&mut self, title: &str, text: &str) -> Id {
        let before = self.state().here;
        self.act(|s, tx| s.add_page(None, title, tx));
        self.act(|s, tx| {
            let Some(pen) = s.look.paper.as_mut().and_then(|p| p.pen.as_mut()) else { panic!("not writing") };
            pen.text.replace_text(text);
            s.page_wrote(tx);
            s.finish(tx);
        });
        let id = self.page(title).id;
        self.act(|s, tx| s.visit(before, tx));
        id
    }

    fn go(&mut self, at: At) {
        self.act(|s, tx| s.go_to(at, tx));
    }

    pub fn address(&self) -> String {
        self.0.current_url().and_then(|url| url.split_once('#').map(|(_, a)| a.to_string())).unwrap_or_default()
    }
}

fn open_at(size: (f32, f32), address: &str) -> Screen {
    ADDRESS.set(address.into());
    let s = Screen::again(size);
    ADDRESS.set(String::new());
    s
}

#[test]
fn a_page_is_made_from_the_list_and_written_with_a_keyboard() {
    let mut s = Screen::first(LAPTOP);
    s.click("list-button");
    s.click("add-page");
    assert_eq!(s.focus(), "page-title");
    s.write("Shopping");
    s.key(Key::Enter);
    assert_eq!(s.focus(), "page-text");
    s.click("put-task");
    s.write("Milk");
    // The list goes on by itself, and ends at an empty line.
    s.key(Key::Enter);
    s.write("Bread");
    s.key(Key::Enter);
    s.key(Key::Enter);
    s.write("Done by noon");
    assert_eq!(s.page("Shopping").text, "- [ ] Milk\n- [ ] Bread\nDone by noon");
    s.click("done");
    assert!(!s.shows("page-text") && s.shows("write-page"));
    s.wait(1.0);
    assert_eq!(kept().unwrap().pages[0].title, "Shopping");
    // One press ticks a task while reading.
    s.click("block-1");
    assert!(s.page("Shopping").text.contains("- [x] Bread"));
    s.click("undo");
    assert!(s.page("Shopping").text.contains("- [ ] Bread"));
    // The list stays open the next time too, and shows the page.
    let again = Screen::again(LAPTOP);
    assert!(again.shows(&format!("to-page-{}", again.page("Shopping").id)));
}

#[test]
fn buttons_put_signs_around_what_is_chosen() {
    let mut s = Screen::first(LAPTOP);
    s.act(|s, tx| s.add_page(None, "", tx));
    s.write("Signs");
    s.key(Key::Enter);
    s.write("one two");
    s.act(|s, _| s.look.paper.as_mut().unwrap().pen.as_mut().unwrap().text.set_selection(4, 7));
    s.click("put-bold");
    assert_eq!(s.page("Signs").text, "one **two**");
    s.click("put-heading");
    assert_eq!(s.page("Signs").text, "# one **two**");
    assert_eq!(s.focus(), "page-text");
    // Letters that are shortcuts elsewhere are letters here.
    s.write("bgp");
    assert!(matches!(s.state().here.at, At::Page(_)));
}

#[test]
fn a_page_nothing_was_written_in_goes_away() {
    let mut s = Screen::first(LAPTOP);
    s.click("list-button");
    s.click("first-page");
    assert!(matches!(s.state().here.at, At::Page(_)));
    s.key(Key::Escape);
    assert!(s.state().board.desk().pages.is_empty());
    assert_eq!(s.state().here.at, At::Board);
    s.wait(1.0);
    assert!(kept().is_none_or(|d| d.pages.is_empty()));
}

#[test]
fn links_are_completed_followed_and_kept_when_a_page_is_renamed() {
    let mut s = Screen::first(LAPTOP);
    let plan = s.new_page("Launch plan", "First this.");
    let notes = s.new_page("Notes", "");
    s.go(At::Page(notes));
    s.click("write-page");
    s.write("See [[lau");
    assert!(s.shows("link-0") && s.shows("link-new"));
    s.click("link-0");
    assert_eq!(s.page("Notes").text, "See [[Launch plan]]");
    // Enter takes the first one offered, or what was typed when there is none like it.
    s.write(" [[lau");
    s.key(Key::Enter);
    assert_eq!(s.page("Notes").text, "See [[Launch plan]] [[Launch plan]]");
    s.write(" [[Bud");
    s.key(Key::Enter);
    assert_eq!(s.page("Notes").text, "See [[Launch plan]] [[Launch plan]] [[Bud]]");
    s.write(" and [[Budget]].");
    s.click("done");
    // Renaming: the link follows once the title is done.
    s.go(At::Page(plan));
    assert!(s.shows(&format!("linking-{notes}")));
    s.click("write-page");
    s.click("page-title");
    s.key(Key::End);
    s.write(" 2027");
    assert_eq!(s.page("Notes").text, "See [[Launch plan]] [[Launch plan]] [[Bud]] and [[Budget]].");
    s.click("done");
    assert_eq!(s.page("Notes").text, "See [[Launch plan 2027]] [[Launch plan 2027]] [[Bud]] and [[Budget]].");
    s.click(&format!("linking-{notes}"));
    s.act(|s, tx| s.follow_link("#titled/launch%20plan%202027", tx));
    assert_eq!(s.state().here.at, At::Page(plan));
    // A link to a page nobody made yet makes it.
    s.act(|s, tx| s.follow_link("#titled/Budget", tx));
    assert_eq!(s.state().here.at, At::Page(s.page("Budget").id));
    assert_eq!(s.focus(), "page-text");
}

#[test]
fn pages_lie_in_each_other_and_fold_away() {
    let mut s = Screen::first(LAPTOP);
    let (a, b) = (s.new_page("A", "a"), s.new_page("B", "b"));
    s.click("list-button");
    s.act(|s, tx| s.move_page(b, Some(a), tx));
    // Not into itself, nor into what lies in it.
    s.act(|s, tx| s.move_page(a, Some(b), tx));
    assert_eq!(s.page("A").within, None);
    assert_eq!(s.page("B").within, Some(a));
    let row = format!("to-page-{b}");
    assert!(s.shows(&row));
    s.click(&format!("fold-{a}"));
    assert!(!s.shows(&row));
    s.click(&format!("fold-{a}"));
    s.click(&row);
    assert!(s.shows(&format!("around-{a}")));
    // The outer one goes with what is in it, and one step brings both back.
    s.act(|s, tx| s.remove_page(a, tx));
    assert!(s.state().board.desk().pages.is_empty());
    assert_eq!(s.state().here.at, At::Board);
    s.click("told-undo");
    assert_eq!(s.state().board.desk().pages.len(), 2);
    assert!(matches!(s.state().here.at, At::Page(_)));
}

#[test]
fn an_address_says_where_someone_is() {
    let id = |n: &str| Id::read(n).unwrap();
    for here in [
        Here::default(),
        Here { list: true, ..Here::default() },
        Here { at: At::Graph, ..Here::default() },
        Here { at: At::Page(id("ab12")), ..Here::default() },
        Here { at: At::Table(id("5")), side: Some(Side::View), list: false },
        Here { at: At::Table(id("5")), side: Some(Side::Fields), list: true },
        Here { at: At::Table(id("5")), side: Some(Side::Record(id("77"))), list: false },
    ] {
        assert_eq!(Here::read(&format!("https://example.test/new/{}", here.address())), here);
    }
    for other in ["", "https://example.test/", "#", "#page", "#page/zz", "#nowhere/12", "#database//view"] {
        assert_eq!(Here::read(other), Here::default(), "{other}");
    }
}

#[test]
fn a_reload_opens_the_same_page_and_back_leaves_it() {
    let mut s = Screen::first(LAPTOP);
    let id = s.new_page("Here", "Words");
    s.go(At::Page(id));
    assert_eq!(s.address(), format!("page/{id}"));
    s.wait(1.0);
    let mut s = open_at(LAPTOP, &format!("https://example.test/#page/{id}"));
    assert!(s.shows("write-page"));
    // The browser's own Back button.
    s.0.notify_url_change("https://example.test/#board");
    s.wait(0.3);
    assert_eq!(s.state().here.at, At::Board);
    assert!(s.shows("toolbar"));
    // The board was never shown before: it finds its place now.
    let (x, y) = s.middle(&s.items()[0].title().to_string());
    assert!((0.0..1280.0).contains(&x) && (0.0..800.0).contains(&y));
    // An address of something that isn't there leads to the board.
    let s = open_at(LAPTOP, "https://example.test/#page/123");
    assert_eq!(s.state().here.at, At::Board);
}

#[test]
fn on_a_phone_the_list_has_the_screen_and_back_closes_it() {
    let mut s = Screen::first(PHONE);
    let id = s.new_page("Small", "Words");
    s.click("list-button");
    assert!(s.shows("list-of-all") && !s.shows("toolbar"));
    assert_eq!(s.address(), "board/list");
    s.click(&format!("to-page-{id}"));
    assert!(!s.shows("list-of-all") && s.shows("page-tools"));
    s.click("list-button");
    s.key(Key::Escape);
    assert!(!s.shows("list-of-all"));
    // It is a step back, not one more step on.
    assert_eq!(s.0.take_history_back_requests(), 1);
}

#[test]
fn the_bar_lies_above_the_keyboard_of_a_phone() {
    let mut s = Screen::first(PHONE);
    let id = s.new_page("Small", "Words");
    s.go(At::Page(id));
    s.click("write-page");
    s.0.set_keyboard_inset(300.0);
    s.wait(0.5);
    let (_, y) = s.0.find("done").unwrap();
    assert!(y < PHONE.1 - 300.0 && y > PHONE.1 - 380.0, "{y}");
    let (_, y) = s.0.find("page-text").unwrap();
    assert!(y < PHONE.1 - 300.0, "{y}");
}

#[test]
fn a_page_has_the_whole_height_while_a_keyboard_is_up() {
    for height in [300.0, 371.0, 471.0] {
        let mut s = Screen::first(PHONE);
        let id = s.new_page("Small", "Words");
        s.go(At::Page(id));
        s.click("write-page");
        assert!(s.shows("brand"));
        keyboard(&mut s, height);
        assert!(!s.shows("brand"), "at {height}");
        let ([_, y, _, h], [_, text, _, _]) = (seen(&s, "done"), seen(&s, "page-text"));
        assert!(y + h <= height && text >= 0.0 && text + 44.0 < y, "at {height}: the text from {text}, Done from {y}");
        s.write(" and more");
        assert_eq!(s.page("Small").text, "Words and more");
        s.click("done");
        assert!(s.shows("brand"), "at {height}");
    }
}

#[test]
fn a_caret_stays_at_its_words_when_another_window_writes_too() {
    let mut s = Screen::first(LAPTOP);
    let id = s.new_page("Together", "first\nlast");
    s.go(At::Page(id));
    s.click("write-page");
    s.key(Key::End);
    s.write("!");
    let caret = |s: &Screen| s.state().look.paper.as_ref().unwrap().pen.as_ref().unwrap().text.range().1;
    s.wait(1.0);
    let base = s.state().board.desk().clone();
    let words = s.page("Together").text.clone();
    let after = words[caret(&s)..].to_string();
    // Someone adds a line at the top.
    let mut theirs = base.clone();
    Rc::make_mut(&mut theirs.pages[0]).text = format!("zero\n{words}");
    let merged = merge(&base, &base, &theirs, Clash::KeepBoth, &mut bengkel_model::Ids::new(9));
    s.act(|s, tx| {
        s.board.take(merged);
        s.changed(tx);
    });
    let now = s.page("Together").text.clone();
    assert!(now.starts_with("zero\n"));
    assert_eq!(now[caret(&s)..], after);
}

#[test]
fn a_very_long_page_only_draws_what_is_in_view() {
    let mut s = Screen::first(LAPTOP);
    let text = (0..3000).map(|i| format!("## Part {i}\n\nSome **words** and a [[Link {i}]].\n")).collect::<String>();
    let id = s.new_page("Long", &text);
    s.go(At::Page(id));
    let drawn = s.0.elements().iter().filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("block-"))).count();
    assert!((10..120).contains(&drawn), "{drawn}");
}

#[test]
fn the_graph_opens_what_is_pressed() {
    let mut s = Screen::first(LAPTOP);
    s.go(At::Graph);
    assert!(s.shows("no-graph"));
    let a = s.new_page("A", "to [[B]]");
    s.new_page("B", "");
    s.act(|s, tx| {
        let first = s.board.desk().items[0].id;
        s.board.update(first, None, |i| i.set_text("See [[A]]"));
        s.changed(tx);
    });
    s.wait(0.5);
    let card = s.items()[0].id;
    s.click(&format!("node-item-{card}"));
    assert_eq!((s.state().here.at, s.state().picked), (At::Board, Some(card)));
    s.key(Key::Escape);
    s.key(Key::Text("g".into()));
    assert_eq!(s.address(), "graph");
    s.click("graph-in");
    // On a screen that is taller than wide it stands up.
    let wide = |s: &Screen| {
        let [_, _, w, h] = s.state().look.net.as_ref().unwrap().graph.bounds().unwrap();
        w > h
    };
    assert!(wide(&s));
    let phone = open_at(PHONE, "#graph");
    assert!(phone.shows(&format!("node-{a}")) && !wide(&phone));
    s.click(&format!("node-{a}"));
    assert_eq!(s.state().here.at, At::Page(a));
}

#[test]
fn undo_shows_what_it_changed() {
    let mut s = Screen::first(LAPTOP);
    let id = s.new_page("Plan", "- [ ] One");
    s.go(At::Page(id));
    s.click("block-0");
    s.go(At::Board);
    s.ctrl('z', false);
    assert_eq!(s.state().here.at, At::Page(id));
    assert_eq!(s.page("Plan").text, "- [ ] One");
}

#[test]
fn a_page_can_be_downloaded() {
    let mut s = Screen::first(LAPTOP);
    let id = s.new_page("Shopping: week 1", "- Milk");
    s.go(At::Page(id));
    FILES.take();
    s.act(|s, _| s.download_page());
    assert_eq!(FILES.take(), [("shopping-week-1.md".to_string(), "# Shopping: week 1\n\n- Milk\n".to_string())]);
}

#[test]
fn a_backup_of_the_older_bengkel_comes_next_to_what_is_here() {
    let old = r#"{"format":"bengkel.workspace/3","config":{
        "pages":{"home":{"id":"home","name":"Home"},"plan":{"id":"plan","name":"Plan","notes":"See [[Home]]"}},
        "databases":[{"id":"d","name":"Books","fields":[{"id":"title","name":"Title","type":"title"}],
            "rows":[{"id":"r","values":{"title":"One"}}],"views":[{"id":"v","name":"All","type":"table"}]}]}}"#;
    let mut s = Screen::first(LAPTOP);
    s.act(|s, tx| s.open_file(old, tx));
    let words = &s.state().told.as_ref().unwrap().words;
    assert!(words.starts_with("Added ") && words.contains("older Bengkel"), "{words}");
    assert_eq!(s.items().len(), 4);
    assert_eq!(s.state().board.desk().tables[0].records.len(), 1);
    let pages = s.state().board.desk().pages.len();
    // A second time adds nothing twice.
    s.act(|s, tx| s.open_file(old, tx));
    let desk = s.state().board.desk();
    assert_eq!((desk.pages.len(), desk.tables.len()), (pages, 1));
}
