//! Pages: read the way they are meant to look, and written with a few plain signs. The buttons under the
//! text put those signs there for whoever doesn't know them.

use std::rc::Rc;

use bengkel_kit::{bar, icon_tool, icons, main_tool, theme::*, tool};
use bengkel_model::words::{self, Block, Dress, Kind, Look, Put};
use bengkel_model::{Desk, Id, Page, Topic};
use rune::{Cursor, El, Icon, Link, LinkPaint, Span, TextEdit, TextStyle, Tx, col, el, icon, rich, row, text, text_input};
use rune_kit::{Kit, Menu, MenuItem, Placement};

use crate::controls::{faded, link_row, pick, small_heading};
use crate::device;
use crate::places::At;
use crate::state::{State, field, refresh};
use crate::things::tick_box;

/// The page being shown, taken apart.
pub struct Paper {
    pub page: Rc<Page>,
    pub blocks: Vec<Block>,
    around: Vec<(Id, String)>,
    inside: Vec<(Id, String)>,
    linking: Vec<(Id, String)>,
    /// Which of the blocks are in view.
    seen: (usize, usize),
    pub pen: Option<Pen>,
}

/// The fields of a page being written.
pub struct Pen {
    pub title: TextEdit,
    pub text: TextEdit,
    /// The title that links to this page still have.
    linked: String,
}

pub const TITLE_KEY: &str = "page-title";
pub const TEXT_KEY: &str = "page-text";

pub fn named(title: &str) -> String {
    let title = title.trim();
    if title.is_empty() { "Untitled".into() } else { title.into() }
}

impl State {
    fn pen(&mut self) -> Option<&mut Pen> {
        self.look.paper.as_mut()?.pen.as_mut()
    }

    pub fn is_writing_page(&self) -> bool {
        self.look.paper.as_ref().is_some_and(|p| p.pen.is_some())
    }

    pub fn look_at_page(&mut self, desk: &Desk) {
        let had = self.look.paper.take();
        let At::Page(id) = self.here.at else { return };
        let Some(page) = desk.page(id) else { return };
        let had = had.filter(|p| p.page.id == id);
        if had.is_some() && self.look.has_same_pages(desk) {
            return self.look.paper = had;
        }
        let names = |pages: Vec<&Rc<Page>>| pages.into_iter().map(|p| (p.id, named(&p.title))).collect::<Vec<_>>();
        let (seen, mut pen) = had.map_or(((0, usize::MAX), None), |p| (p.seen, p.pen));
        if let Some(pen) = &mut pen {
            refresh(&mut pen.title, &page.title);
            refresh(&mut pen.text, &page.text);
        }
        // Nobody sees the rest while writing, so it needn't be worked out for every letter.
        let reads = pen.is_none();
        self.look.paper = Some(Paper {
            page: page.clone(),
            blocks: if reads { words::blocks(&page.text) } else { Vec::new() },
            around: names(desk.around(id)),
            inside: names(desk.tree().into_iter().map(|(_, p)| p).filter(|p| reads && p.within == Some(id)).collect()),
            linking: if reads { names(desk.linking_to(id)) } else { Vec::new() },
            seen,
            pen,
        });
    }

    pub fn add_page(&mut self, within: Option<Id>, title: &str, tx: &mut Tx) {
        self.finish(tx);
        let mut new = None;
        self.board.change(None, |desk, ids| {
            let page = Page { title: title.into(), ..Page::new(ids.next(), within) };
            new = Some(page.id);
            desk.pages.push(Rc::new(page));
        });
        let Some(id) = new else { return };
        if self.look.tree.iter().any(|t| Some(t.page) == within && t.open == Some(false)) {
            within.into_iter().for_each(|id| self.fold(id));
        }
        self.changed(tx);
        self.go_to(At::Page(id), tx);
        self.write_page(title.is_empty(), tx);
    }

    /// Opens the page for writing, near what was being read.
    pub fn write_page(&mut self, at_title: bool, tx: &mut Tx) {
        let Some(paper) = self.look.paper.as_mut().filter(|p| p.pen.is_none()) else { return };
        let mut text = field(&paper.page.text);
        let (first, last) = paper.seen;
        if last < paper.blocks.len()
            && let Some(block) = paper.blocks.get(first + 1)
        {
            let to = paper.page.text.split_inclusive('\n').take(block.line + 1).map(str::len).sum::<usize>();
            text.set_caret(paper.page.text[..to].trim_end_matches(['\n', '\r']).len());
        }
        paper.pen = Some(Pen { title: field(&paper.page.title), text, linked: paper.page.title.clone() });
        tx.focus_when_shown(if at_title { TITLE_KEY } else { TEXT_KEY }, false);
    }

    /// Done writing. A page nothing was written in goes.
    pub fn finish_page(&mut self, tx: &mut Tx) {
        self.settle_title();
        let Some(paper) = self.look.paper.as_mut() else { return };
        if paper.pen.take().is_none() {
            return;
        }
        let id = paper.page.id;
        self.look.paper = None;
        self.board.settle();
        let desk = self.board.desk();
        if desk.page(id).is_some_and(|p| p.is_empty()) && !desk.pages.iter().any(|p| p.within == Some(id)) {
            self.board.change(None, |desk, _| desk.pages.retain(|p| p.id != id));
        }
        self.changed(tx);
    }

    /// Links follow the page to a new title once that is written, not at every letter: half of it could
    /// be another page's title.
    fn settle_title(&mut self) {
        let Some(paper) = &mut self.look.paper else { return };
        let (id, title) = (paper.page.id, paper.page.title.clone());
        let Some(pen) = &mut paper.pen else { return };
        if pen.linked != title && !title.trim().is_empty() {
            let old = std::mem::replace(&mut pen.linked, title.clone());
            self.board.change(Some(Topic::Title(id)), |desk, _| desk.rename_links(&old, &title));
        }
    }

    pub fn page_title_wrote(&mut self, tx: &mut Tx) {
        let Some(words) = self.pen().map(|p| p.title.text.clone()) else { return };
        let Some(id) = self.look.paper.as_ref().map(|p| p.page.id) else { return };
        self.board.update_page(id, Some(Topic::Title(id)), |p| p.title = words);
        self.changed(tx);
    }

    pub fn page_wrote(&mut self, tx: &mut Tx) {
        let Some(Paper { page, pen: Some(pen), .. }) = &mut self.look.paper else { return };
        let (was, edit) = (&page.text, &mut pen.text);
        let (from, to) = edit.range();
        // Only Enter was pressed: a list goes on.
        let entered = from == to && from > 0 && edit.text.len() == was.len() + 1 && edit.text[..from].ends_with('\n')
            && was.get(..from - 1) == edit.text.get(..from - 1) && was.get(from - 1..) == edit.text.get(from..);
        if entered && words::link_at(was, from - 1).is_some() {
            // Inside a link Enter takes the first of the pages offered.
            let (now, before) = (edit.text.clone(), was.clone());
            edit.replace_text_recorded(before);
            edit.set_caret(from - 1);
            if let Some(title) = self.meant().and_then(|(typed, all)| all.into_iter().next().or(Some(typed))).filter(|t| !t.is_empty()) {
                return self.complete_link(&title, tx);
            }
            let Some(pen) = self.pen() else { return };
            pen.text.replace_text_recorded(now);
            pen.text.set_caret(from);
            return self.page_wrote_as_is(tx);
        }
        if let Some((range, more)) = words::after_enter(&edit.text, from).filter(|_| entered) {
            edit.set_selection(range.start, range.end);
            edit.insert(&more);
        }
        self.page_wrote_as_is(tx);
    }

    fn page_wrote_as_is(&mut self, tx: &mut Tx) {
        let Some(Paper { page, pen: Some(pen), .. }) = &self.look.paper else { return };
        let (id, edit) = (page.id, &pen.text);
        let words = edit.text.clone();
        self.board.update_page(id, Some(Topic::Text(id)), |p| p.text = words);
        self.changed(tx);
    }

    /// One of the buttons under the text.
    pub fn put(&mut self, what: Put, tx: &mut Tx) {
        let Some(pen) = self.pen() else { return };
        let (from, to) = pen.text.range();
        let (words, from, to) = words::put(what, &pen.text.text, from, to);
        pen.text.replace_text_recorded(words);
        pen.text.set_selection(from, to);
        self.page_wrote(tx);
        tx.focus(TEXT_KEY, false);
    }

    /// The pages someone may mean while they type a link, and what they typed of it.
    fn meant(&self) -> Option<(String, Vec<String>)> {
        let edit = &self.look.paper.as_ref()?.pen.as_ref()?.text;
        let (from, to) = edit.range();
        let typed = edit.text[words::link_at(&edit.text, to).filter(|_| from == to)?].trim().to_string();
        let start = typed.to_lowercase();
        let here = self.look.paper.as_ref()?.page.id;
        let mut all: Vec<(bool, &str)> = self.board.desk().pages.iter()
            .filter(|p| p.id != here && !p.title.trim().is_empty() && !p.title.contains(['[', ']', '|', '#']))
            .map(|p| (p.title.trim().to_lowercase(), p.title.trim()))
            .filter(|(plain, _)| plain.contains(&start))
            .map(|(plain, title)| (!plain.starts_with(&start), title))
            .collect();
        all.sort_by_key(|(later, _)| *later);
        Some((typed, all.into_iter().take(8).map(|(_, t)| t.to_string()).collect()))
    }

    pub fn complete_link(&mut self, title: &str, tx: &mut Tx) {
        let Some(pen) = self.pen() else { return };
        let Some(typed) = words::link_at(&pen.text.text, pen.text.range().1) else { return };
        let (words, caret) = words::complete(&pen.text.text, typed, title);
        pen.text.replace_text_recorded(words);
        pen.text.set_caret(caret);
        self.page_wrote(tx);
        tx.focus(TEXT_KEY, false);
    }

    pub fn tick_line(&mut self, line: usize, tx: &mut Tx) {
        let Some(page) = self.look.paper.as_ref().map(|p| p.page.clone()) else { return };
        if let Some(words) = words::tick(&page.text, line) {
            self.board.update_page(page.id, None, |p| p.text = words);
            self.changed(tx);
        }
    }

    /// A link in a page: a title behind `page:`, or an address of the web.
    pub fn follow_link(&mut self, to: &str, tx: &mut Tx) {
        if let Some(id) = to.strip_prefix("#page/").and_then(Id::read) {
            return self.go_to(At::Page(id), tx);
        }
        if let Some(id) = to.strip_prefix("#database/").and_then(Id::read) {
            return self.go_to(At::Table(id), tx);
        }
        let Some(title) = to.strip_prefix(TITLED).map(from_address) else {
            let _ = tx.open_url(to);
            return;
        };
        let title = title.as_str();
        match self.look.titled(title) {
            Some(Some(id)) => self.go_to(At::Page(id), tx),
            Some(None) => self.tell(format!("Two pages are called “{title}”. Give one of them another title."), false, tx),
            // Written down before the page itself was made.
            None => {
                let within = self.look.paper.as_ref().and_then(|p| p.page.within);
                self.add_page(within, title, tx);
            }
        }
    }

    pub fn move_page(&mut self, id: Id, within: Option<Id>, tx: &mut Tx) {
        if within.is_none_or(|to| !self.board.desk().with_all_inside(id).contains(&to)) {
            self.board.update_page(id, None, |p| p.within = within);
            self.changed(tx);
        }
    }

    pub fn remove_page(&mut self, id: Id, tx: &mut Tx) {
        self.finish(tx);
        let gone = self.board.desk().with_all_inside(id);
        if gone.is_empty() {
            return;
        }
        self.board.change(None, |desk, _| desk.pages.retain(|p| !gone.contains(&p.id)));
        self.changed(tx);
        let words = match gone.len() {
            1 => "Page removed".to_string(),
            2 => "Page removed, with the one inside it".into(),
            n => format!("Page removed, with the {} inside it", n - 1),
        };
        self.tell(words, true, tx);
    }

    pub fn download_page(&mut self) {
        if let Some(paper) = &self.look.paper {
            let text = format!("# {}\n\n{}\n", named(&paper.page.title), paper.page.text.trim_end());
            device::download(&device::file_name(&paper.page.title, "page"), "md", &text);
        }
    }
}

// ---- What it looks like ------------------------------------------------------------------------

const TEXT: TextStyle = FIELD.lh(26.0);

pub fn page(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let Some(paper) = &s.look.paper else { return el() };
    let page = &paper.page;
    let around = (!paper.around.is_empty()).then(|| {
        let names = paper.around.iter().map(|(id, name)| {
            let id = *id;
            row().key(format!("around-{id}")).role("link").label(name.clone()).focusable(true).h(44.0).px(6.0)
                .items_center().radius(8.0).cursor(Cursor::Pointer).hover_fill(raised()).motion(SNAPPY).press_on_return()
                .on_press(move |s: &mut State, tx: &mut Tx| s.go_to(At::Page(id), tx))
                .child(text(name.clone()).font(BODY).color(ink_2()).truncate())
        });
        row().key("around").w_full().ml(-6.0).items_center().scroll_x()
            .child(row().items_center().children(names.flat_map(|n| [n, icon(&icons::RIGHT, 14.0).color(muted())])))
    });
    let column = col().key("sheet").w_full().max_w(760.0).px(20.0).pt(8.0).pb(132.0).children(around);
    let column = match &paper.pen {
        Some(pen) => column.gap(12.0).children(writing(s, page.id, pen, k, layer)),
        None => column.children(reading(s, paper)),
    };
    // The caret and whatever has the keyboard's focus stay clear of the bar below.
    let all = col().key("page").w_full().h_full().scroll(Default::default()).scroll_margin_sides([16.0, 0.0, 112.0, 0.0])
        .child(col().w_full().items_center().child(column));
    if paper.pen.is_some() { all.on_escape(|s: &mut State, tx| { s.put_down(tx); }) } else { all }
}

fn reading(s: &State, paper: &Paper) -> Vec<El> {
    let page = &paper.page;
    let title = text(named(&page.title)).key("title").font(PAGE_TITLE).color(ink()).wrap().w_full()
        .selectable(true).role("heading").level(2);
    // As far down as while writing, so that nothing jumps.
    let mut all = vec![el().w_full().py(6.0).child(title), el().key("under-title").h(1.0)];
    if paper.blocks.is_empty() {
        all.push(text("Nothing is written here yet.").key("nothing").font(TEXT).color(muted()));
    } else {
        all.push(col().key("blocks").w_full()
            .virtual_rows(paper.blocks.len(), 36.0, |_: &State, i| format!("block-{i}").into(), block)
            .virtual_rows_version(page.id.to_string())
            .on_visible_rows(|s: &mut State, seen| {
                if let Some(paper) = &mut s.look.paper {
                    paper.seen = (seen.start, seen.end);
                }
                false
            }));
    }
    let mut group = |key: &'static str, name: &'static str, pages: &[(Id, String)]| {
        if !pages.is_empty() {
            let rows = pages.iter().map(|(id, name)| {
                let id = *id;
                link_row(format!("{key}-{id}"), &icons::PAGE, name)
                    .on_press(move |s: &mut State, tx: &mut Tx| s.go_to(At::Page(id), tx))
            });
            all.push(col().key(key).w_full().pt(28.0).gap(2.0).child(small_heading(name)).children(rows));
        }
    };
    group("inside", "Inside this page", &paper.inside);
    group("linking", "Pages that link here", &paper.linking);
    let _ = s;
    all
}

fn block(s: &State, i: usize) -> El {
    let Some(b) = s.look.paper.as_ref().and_then(|p| p.blocks.get(i)) else { return el() };
    let line = b.line;
    let put = |style: TextStyle, color| inline(s, b, style).color(color).wrap().w_full().selectable(true);
    // A list item: its sign, and the words beside it.
    let item = |sign: El, words: El| {
        row().w_full().pl(b.depth as f32 * 22.0).gap(10.0).items_start()
            .child(el().w(24.0).h(26.0).center().child(sign)).child(words.grow(1.0).min_w(0.0).shrink())
    };
    match b.kind {
        Kind::Text => el().w_full().py(5.0).child(put(TEXT, ink_2().mix(ink(), 0.5))),
        Kind::Heading(level) => {
            let size = [25.0, 21.0, 18.0, 16.0][(level as usize - 1).min(3)];
            let style = TextStyle { size, ..TITLE }.lh((size * 1.3).round());
            el().w_full().pt(if i == 0 { 4.0 } else { 20.0 }).pb(4.0)
                .child(put(style, ink()).role("heading").level((level as usize + 2).min(6) as _))
        }
        Kind::Bullet => item(el().size(5.0, 5.0).radius(2.5).fill(green()), put(TEXT, ink())).py(2.0),
        Kind::Number(n) => item(text(format!("{n}.")).font(NUMBER).color(green()), put(TEXT, ink())).py(2.0),
        Kind::Task(done) => {
            let words = put(TEXT, if done { muted() } else { ink() });
            let words = if done { words.strike(0, b.text.len(), Some(muted())) } else { words };
            item(tick_box(done), words).role("checkbox").label(b.text.clone()).checked(done).focusable(true)
                .py(9.0).radius(10.0).hover_fill(panel()).cursor(Cursor::Pointer).motion(SNAPPY).press_on_return()
                .on_press(move |s: &mut State, tx: &mut Tx| s.tick_line(line, tx))
        }
        Kind::Quote => el().w_full().py(6.0)
            .child(el().w_full().px(16.0).py(12.0).radius(10.0).fill(panel_2()).child(put(TEXT, ink_2()))),
        Kind::Code => el().w_full().py(6.0).child(
            el().w_full().radius(10.0).fill(panel()).border(1.0, line_2()).scroll_x()
                .child(el().px(16.0).py(12.0).child(text(b.text.clone()).font(BODY.lh(20.0)).color(ink()).selectable(true)))),
        Kind::Rule => el().w_full().py(14.0).child(el().w_full().h(1.0).fill(line_2())),
    }
}

/// Links to a title that no page has, or that two have. Rune only shows screen readers a link when it
/// has a proper address.
const TITLED: &str = "#titled/";

fn to_address(title: &str) -> String {
    title.bytes().fold(TITLED.to_string(), |mut to, b| {
        if b.is_ascii_alphanumeric() { to.push(b as char) } else { to += &format!("%{b:02X}") }
        to
    })
}

fn from_address(to: &str) -> String {
    let mut parts = to.split('%');
    let mut bytes = parts.next().unwrap_or_default().as_bytes().to_vec();
    for part in parts {
        let (hex, rest) = part.split_at_checked(2).unwrap_or((part, ""));
        bytes.extend(u8::from_str_radix(hex, 16));
        bytes.extend(rest.as_bytes());
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn inline(s: &State, b: &Block, style: TextStyle) -> El {
    let mut spans = Vec::with_capacity(b.marks.len());
    let mut links = Vec::new();
    for m in &b.marks {
        let span = Span::new(m.from, m.to);
        spans.push(match &m.look {
            Look::Bold => span.bold(),
            Look::Italic => span.italic(),
            Look::Struck => continue,
            Look::Code => Span { bg: Some(raised()), bg_pad: 3.0, ..span }.color(green_bright()),
            Look::Page(title) => {
                let page = s.look.titled(title);
                let there = page.is_some();
                let to = page.flatten().map_or_else(|| to_address(title), |id| format!("#page/{id}"));
                let link = Link::new(m.from..m.to, to).hover(LinkPaint::new().color(green_bright()));
                links.push(if there { link } else { link.help("This page isn’t made yet. Press to begin it.") });
                Span { underline: (!there).then(|| muted()), ..span }.color(if there { green() } else { ink_2() })
            }
            Look::Web(address) => {
                links.push(Link::new(m.from..m.to, address.clone()).hover(LinkPaint::new().color(ink())));
                Span { underline: Some(blue().alpha(0.5)), ..span }.color(blue())
            }
        });
    }
    let mut words = rich(b.text.clone(), spans).font(style);
    for m in b.marks.iter().filter(|m| m.look == Look::Struck) {
        words = words.strike(m.from, m.to, Some(muted()));
    }
    let linked = !links.is_empty();
    let words = links.into_iter().fold(words, El::link);
    if linked { words.on_link(State::follow_link) } else { words }
}

fn writing(s: &State, id: Id, pen: &Pen, k: &Kit, layer: &mut Vec<El>) -> Vec<El> {
    let title = text_input(&pen.title, PAGE_TITLE).key(TITLE_KEY).label("Page title").placeholder("Title", muted())
        .color(ink()).caret(green(), green().alpha(0.3)).w_full().single_line().py(6.0)
        .on_edit_opt(|s: &mut State| s.pen().map(|p| &mut p.title))
        .on_input_change(State::page_title_wrote)
        .on_focus_change(|s: &mut State, on, tx| if !on { s.settle_title(); s.changed(tx) })
        .on_submit(|_: &mut State, tx| tx.focus(TEXT_KEY, false));
    let desk = s.board.desk();
    let within = (desk.pages.len() > 1).then(|| {
        let own = desk.with_all_inside(id);
        let places = std::iter::once((String::new(), "At the top".to_string())).chain(
            desk.tree().into_iter().filter(|(_, p)| !own.contains(&p.id))
                .map(|(depth, p)| (p.id.to_string(), format!("{}{}", "    ".repeat(depth.min(5)), named(&p.title)))));
        let now = desk.page(id).and_then(|p| p.within).map_or(String::new(), |id| id.to_string());
        row().key("within").w_full().gap(10.0).items_center()
            .child(text("Lies in").font(WORDS).color(muted()))
            .child(el().w(240.0).child(pick(s, "within-pick", "The page it lies in", places, &now,
                move |s: &mut State, to, tx| s.move_page(id, Id::read(to), tx), k, layer)))
    });
    let spans: Vec<Span> = words::dress(&pen.text.text).into_iter()
        .map(|(r, dress)| {
            let span = Span::new(r.start, r.end);
            match dress {
                Dress::Heading => span.bold(),
                Dress::Sign => span.color(muted()),
                Dress::Link => span.color(green()),
            }
        })
        .collect();
    let words = text_input(&pen.text, TEXT).key(TEXT_KEY).label("Page text").placeholder("Write something", muted())
        .color(ink()).caret(green(), green().alpha(0.3)).w_full().min_h(280.0).autocorrect(true)
        .return_inserts_newline(true).spans(spans)
        .on_edit_opt(|s: &mut State| s.pen().map(|p| &mut p.text))
        .on_input_change(State::page_wrote)
        .on_submit(|s: &mut State, tx| { s.put_down(tx); });
    [Some(title), within, Some(words)].into_iter().flatten().collect()
}

/// The bar under a page.
pub fn page_bar(s: &State, k: &Kit, layer: &mut Vec<El>, narrow: bool) -> Vec<El> {
    let Some(paper) = &s.look.paper else { return Vec::new() };
    let id = paper.page.id;
    if paper.pen.is_some() {
        let sign = |key: &'static str, name: &'static str, i: &'static Icon, what: Put| {
            icon_tool(key, name, i).preserve_focus_on_press(true)
                .on_press(move |s: &mut State, tx: &mut Tx| s.put(what, tx))
        };
        let signs = [
            Some(sign("put-heading", "Heading", &icons::HEADING, Put::Heading)),
            Some(sign("put-bold", "Bold", &icons::BOLD, Put::Bold)),
            (!narrow).then(|| sign("put-italic", "Italic", &icons::ITALIC, Put::Italic)),
            Some(sign("put-bullet", "List", &icons::BULLETS, Put::Bullet)),
            Some(sign("put-task", "Task", &icons::TASK, Put::Task)),
            Some(sign("put-link", "Link to a page", &icons::LINK, Put::Link)),
        ];
        let done = main_tool("done", "Done writing").child(text("Done").font(CARD_TITLE).color(on_green()))
            .on_press(|s: &mut State, tx: &mut Tx| { s.put_down(tx); });
        let bar = bar("page-tools", "Page tools").children(signs.into_iter().flatten()).child(done);
        return s.meant().and_then(|m| titles(m)).into_iter().chain([bar]).collect();
    }
    let more = Menu::new("page-more").label("More about this page").placement(Placement::TopEnd).min_width(230.0)
        .open_state(&s.place_menu, |s: &mut State| &mut s.place_menu)
        .trigger(icon_tool("page-more-button", "More about this page", &icons::MORE))
        .item(MenuItem::new("Add a page inside").lead(icon(&icons::PLUS, 20.0).color(ink_2()))
            .on_select_tx(move |s: &mut State, tx: &mut Tx| s.add_page(Some(id), "", tx)))
        .item(MenuItem::new("Download this page").lead(icon(&icons::DOWN, 20.0).color(ink_2()))
            .on_select(State::download_page))
        .separator()
        .item(MenuItem::new("Remove this page").danger(true).lead(icon(&icons::BIN, 20.0).color(red()))
            .on_select_tx(move |s: &mut State, tx: &mut Tx| s.remove_page(id, tx)))
        .build(k, layer);
    vec![bar("page-tools", "Page tools")
        .child(faded(icon_tool("undo", "Undo", &icons::UNDO), s.board.can_undo()).on_press(State::undo))
        .child(faded(icon_tool("redo", "Do again", &icons::REDO), s.board.can_redo()).on_press(State::redo))
        .child(more)
        .child(main_tool("write-page", "Write in this page").child(icon(&icons::PENCIL, 20.0).color(on_green()))
            .child(text("Write").font(CARD_TITLE).color(on_green()))
            .on_press(|s: &mut State, tx: &mut Tx| s.write_page(false, tx)))]
}

/// Titles to press instead of typing the rest of one.
fn titles((typed, all): (String, Vec<String>)) -> Option<El> {
    let none = all.is_empty();
    // The one Enter takes is the brighter one.
    let choice = |key: String, words: String, title: String, first: bool| {
        tool(key, words.clone()).preserve_focus_on_press(true).fill(if first { raised() } else { panel_2() })
            .border(1.0, if first { green().alpha(0.5) } else { panel_2() })
            .on_press(move |s: &mut State, tx: &mut Tx| s.complete_link(&title, tx))
            .child(text(words).font(WORDS).color(if first { ink() } else { ink_2() }).max_w(220.0).truncate())
    };
    let new = !typed.is_empty() && !all.iter().any(|t| t.to_lowercase() == typed.to_lowercase());
    if all.is_empty() && !new {
        return None;
    }
    let made = new.then(|| choice("link-new".into(), format!("New page “{typed}”"), typed.clone(), none));
    Some(bengkel_kit::over(row().key("titles"), panel()).role("group").label("Pages to link to").no_window_drag().max_w(620.0).padding(6.0)
        .radius(RADIUS).scroll_x()
        .child(row().gap(6.0).children(all.into_iter().enumerate()
            .map(|(i, t)| choice(format!("link-{i}"), t.clone(), t, i == 0))).children(made)))
}

#[cfg(test)]
mod address_tests {
    use super::*;

    #[test]
    fn a_title_comes_back_out_of_its_address() {
        for title in ["Budget 2027", "50% off", "100%", "é 你好 🎉", "a/b#c?d", "%41"] {
            let to = to_address(title);
            assert!(to.bytes().all(|b| b.is_ascii_alphanumeric() || b"#/%".contains(&b)), "{to}");
            assert_eq!(from_address(to.strip_prefix(TITLED).unwrap()), title);
        }
    }
}
