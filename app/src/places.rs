//! Where someone is: at the board, in a page, in a database or at the graph. The browser's address says
//! so too, so that Back, a reload and a second tab do what people expect.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use bengkel_model::{Desk, Id, Shelf, plain};
use rune::{LiveRegion, Tx};

use crate::graph::Net;
use crate::pages::Paper;
use crate::state::State;
use crate::tables::Sheet;
use crate::widgets::Lists;

/// Where this browser remembers whether the list stays open beside everything.
const LIST: &str = "kracked-bengkel.list";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum At {
    #[default]
    Board,
    Page(Id),
    Table(Id),
    Graph,
    /// The starter packs.
    Packs,
}

/// What is open beside a database.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Record(Id),
    View,
    Fields,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Here {
    pub at: At,
    pub side: Option<Side>,
    /// The list of everything lies over it: on screens too small to have both.
    pub list: bool,
}

impl Here {
    pub fn address(self) -> String {
        let place = match self.at {
            At::Board => "#board".into(),
            At::Page(id) => format!("#page/{id}"),
            At::Table(id) => format!("#database/{id}"),
            At::Graph => "#graph".into(),
            At::Packs => "#packs".into(),
        };
        let side = match self.side {
            None => String::new(),
            Some(Side::Record(id)) => format!("/record/{id}"),
            Some(Side::View) => "/view".into(),
            Some(Side::Fields) => "/fields".into(),
        };
        format!("{place}{side}{}", if self.list { "/list" } else { "" })
    }

    /// An address nobody wrote here is the board.
    pub fn read(address: &str) -> Here {
        let mut words: Vec<&str> = address.split_once('#').map_or("", |(_, place)| place).split('/').collect();
        let list = words.last() == Some(&"list") && words.pop().is_some();
        let id = |i: usize| words.get(i).and_then(|w| Id::read(w));
        let at = match (words[..].first(), id(1)) {
            (Some(&"page"), Some(id)) => At::Page(id),
            (Some(&"database"), Some(id)) => At::Table(id),
            (Some(&"graph"), _) => At::Graph,
            (Some(&"packs"), _) => At::Packs,
            _ => At::Board,
        };
        let side = match (at, words.get(2), id(3)) {
            (At::Table(_), Some(&"record"), Some(id)) => Some(Side::Record(id)),
            (At::Table(_), Some(&"view"), _) => Some(Side::View),
            (At::Table(_), Some(&"fields"), _) => Some(Side::Fields),
            _ => None,
        };
        Here { at, side, list }
    }

    /// The same place, as far as it is still there.
    fn in_desk(self, desk: &Desk) -> Here {
        let at = match self.at {
            At::Page(id) if desk.page(id).is_none() => At::Board,
            At::Table(id) if desk.table(id).is_none() => At::Board,
            at => at,
        };
        let side = self.side.filter(|side| match (at, side) {
            (At::Table(id), Side::Record(record)) => desk.table(id).is_some_and(|t| t.record(*record).is_some()),
            (At::Table(_), _) => true,
            _ => false,
        });
        Here { at, side, ..self }
    }
}

/// A page in the list, and how it lies there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Twig {
    pub page: Id,
    pub depth: usize,
    /// For a page with others inside: whether they are shown.
    pub open: Option<bool>,
}

/// What the screen shows of everything there is, worked out once for each change instead of for each
/// frame.
#[derive(Default)]
pub struct Look {
    /// What it was worked out from.
    seen: Desk,
    folded: HashSet<Id>,
    pub tree: Vec<Twig>,
    titles: HashMap<String, Option<Id>>,
    pub paper: Option<Paper>,
    pub sheet: Option<Sheet>,
    pub net: Option<Net>,
    /// The records shown on the board, by the widget that shows them.
    pub lists: Lists,
    /// What is in each starter pack, while they are being looked at.
    pub packs: Vec<Desk>,
}

/// Whether nothing among these changed: what didn't is still the very same.
fn same<T>(a: &[Rc<T>], b: &[Rc<T>]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| Rc::ptr_eq(a, b))
}

impl Look {
    /// Whether these are the pages everything here was worked out from.
    pub fn has_same_pages(&self, desk: &Desk) -> bool {
        same(&self.seen.pages, &desk.pages)
    }

    pub fn has_same_items(&self, desk: &Desk) -> bool {
        same(&self.seen.items, &desk.items)
    }

    /// The page a link leads to: `None` for a page not made yet, `Some(None)` when two have that title.
    pub fn titled(&self, title: &str) -> Option<Option<Id>> {
        self.titles.get(&plain(title)).copied()
    }
}

impl State {
    /// Somewhere else, with a step in the browser's history.
    pub fn visit(&mut self, here: Here, tx: &mut Tx) {
        if here == self.here {
            return;
        }
        self.finish(tx);
        self.before = Some(self.here);
        self.here = here;
        let _ = tx.push_url(&here.address());
        self.arrive(tx);
    }

    pub fn go_to(&mut self, at: At, tx: &mut Tx) {
        let here = Here { at, ..Here::default() };
        if at == self.here.at { self.close(here, tx) } else { self.visit(here, tx) }
    }

    /// Where the address leads when the app opens.
    pub fn begin(&mut self, address: &str) {
        let here = Here::read(address);
        let there = here.in_desk(self.board.desk());
        self.wanted = (here != there).then_some(here);
        self.here = there;
        self.look_now();
    }

    /// Closes what lies beside or over a place. Where that was opened last it is a step back, so that
    /// the browser's Back button doesn't open it again.
    pub fn close(&mut self, here: Here, tx: &mut Tx) {
        if here == self.here {
            return;
        }
        self.finish(tx);
        self.here = here;
        if self.before.take() == Some(here) {
            tx.history_back();
        } else {
            let _ = tx.replace_url(&here.address());
        }
        self.arrive(tx);
    }

    /// The browser's Back and Forward, or an address someone typed.
    pub fn follow_address(&mut self, address: &str, tx: &mut Tx) {
        let here = Here::read(address);
        if here != self.here {
            self.finish(tx);
            self.before = None;
            self.here = here;
            self.arrive(tx);
        }
    }

    fn arrive(&mut self, tx: &mut Tx) {
        self.wanted = None;
        self.month = None;
        self.look(tx);
        let desk = self.board.desk();
        let name = |words: &str| if words.trim().is_empty() { "Untitled".to_string() } else { words.trim().to_string() };
        let words = match self.here {
            Here { list: true, .. } => "Everything you have".into(),
            Here { at: At::Table(t), side: Some(Side::Record(id)), .. } => {
                name(desk.table(t).and_then(|t| t.record(id)).map_or("", |r| r.name()))
            }
            Here { side: Some(Side::View), .. } => "This view".into(),
            Here { side: Some(Side::Fields), .. } => "Fields".into(),
            Here { at: At::Board, .. } => "Board".into(),
            Here { at: At::Graph, .. } => "Graph".into(),
            Here { at: At::Packs, .. } => "Starter packs".into(),
            Here { at: At::Page(id), .. } => name(desk.page(id).map_or("", |p| &p.title)),
            Here { at: At::Table(id), .. } => name(desk.table(id).map_or("", |t| &t.name)),
        };
        tx.announce(words, LiveRegion::Polite);
    }

    /// Follows every change: what is shown may have changed, or be gone.
    pub fn look(&mut self, tx: &mut Tx) {
        let desk = self.board.desk().clone();
        if let Some(here) = self.wanted.filter(|here| here.in_desk(&desk) == *here) {
            self.wanted = None;
            self.here = here;
        }
        let here = self.here.in_desk(&desk);
        if here != self.here && self.wanted.is_none() {
            // A page that is gone leads to the one around it.
            let around = match self.here.at {
                At::Page(id) => self.look.seen.around(id).into_iter().rev().map(|p| p.id).find(|id| desk.page(*id).is_some()),
                _ => None,
            };
            self.here = Here { at: around.map_or(here.at, At::Page), ..here };
            let _ = tx.replace_url(&self.here.address());
        }
        self.look_now();
    }

    fn look_now(&mut self) {
        let desk = self.board.desk().clone();
        if !self.look.has_same_pages(&desk) {
            self.look.titles = desk.titles();
            self.look.tree = twigs(&desk, &self.look.folded);
        }
        self.look_at_page(&desk);
        self.look_at_table(&desk);
        self.look_at_graph(&desk);
        self.look_at_widgets(&desk);
        self.look_at_packs();
        self.look.seen = desk;
    }

    pub fn fold(&mut self, id: Id) {
        if !self.look.folded.remove(&id) {
            self.look.folded.insert(id);
        }
        self.look.tree = twigs(self.board.desk(), &self.look.folded);
    }

    pub fn toggle_list(&mut self) {
        self.list_open = !self.list_open;
        // Where nothing can be kept it is simply closed the next time.
        let _ = self.keeper.shelf.set(LIST, if self.list_open { "open" } else { "" });
    }

    pub fn list_was_open(&self) -> bool {
        self.keeper.shelf.get(LIST).ok().flatten().as_deref() == Some("open")
    }

    /// After undoing: shows where it happened, unless that is in view.
    pub fn show_change(&mut self, before: &Desk, tx: &mut Tx) {
        let now = self.board.desk();
        let mut changed: Vec<At> = Vec::new();
        if before.items != now.items {
            changed.push(At::Board);
        }
        changed.extend(now.pages.iter().filter(|p| before.page(p.id) != Some(*p)).map(|p| At::Page(p.id)));
        // A database in a list on the board is seen there too.
        let here = |id: Id| self.here.at == At::Board && self.look.lists.values().any(|rows| rows.table.id == id);
        changed.extend(now.tables.iter().filter(|t| before.table(t.id) != Some(*t))
            .map(|t| if here(t.id) { At::Board } else { At::Table(t.id) }));
        // What is gone now changed the list, and nothing that could be gone to.
        if let Some(at) = changed.first().filter(|_| !changed.contains(&self.here.at)) {
            self.go_to(*at, tx);
        }
    }
}

fn twigs(desk: &Desk, folded: &HashSet<Id>) -> Vec<Twig> {
    let tree = desk.tree();
    let mut all = Vec::with_capacity(tree.len());
    // Pages deeper than this lie in one that is folded.
    let mut deepest = usize::MAX;
    for (i, (depth, page)) in tree.iter().enumerate() {
        if *depth > deepest {
            continue;
        }
        let holds = tree.get(i + 1).is_some_and(|(next, _)| next > depth);
        let open = holds.then(|| !folded.contains(&page.id));
        deepest = if open == Some(false) { *depth } else { usize::MAX };
        all.push(Twig { page: page.id, depth: *depth, open });
    }
    all
}
