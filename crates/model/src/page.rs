//! Pages: longer writing than fits on the board, one inside the other where that helps.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use serde::{Deserialize, Serialize};

use crate::{Desk, Id, words};

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Page {
    pub id: Id,
    pub title: String,
    /// Markdown: see [`crate::words`].
    pub text: String,
    /// The page it lies in, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub within: Option<Id>,
}

impl Page {
    pub fn new(id: Id, within: Option<Id>) -> Page {
        Page { id, title: String::new(), text: String::new(), within }
    }

    pub fn is_empty(&self) -> bool {
        self.title.trim().is_empty() && self.text.trim().is_empty()
    }
}

/// How two titles are compared: links don't mind capitals or spaces around them.
pub fn plain(title: &str) -> String {
    title.trim().to_lowercase()
}

impl Desk {
    pub fn page(&self, id: Id) -> Option<&Rc<Page>> {
        self.pages.iter().find(|p| p.id == id)
    }

    /// Every page with how deep it lies, in the order a list shows them.
    pub fn tree(&self) -> Vec<(usize, &Rc<Page>)> {
        let mut inside: HashMap<Option<Id>, Vec<&Rc<Page>>> = HashMap::new();
        for page in self.pages.iter().rev() {
            inside.entry(page.within).or_default().push(page);
        }
        let mut next: Vec<_> = inside.remove(&None).unwrap_or_default().into_iter().map(|p| (0, p)).collect();
        let mut all = Vec::with_capacity(self.pages.len());
        while let Some((depth, page)) = next.pop() {
            all.push((depth, page));
            next.extend(inside.remove(&Some(page.id)).unwrap_or_default().into_iter().map(|p| (depth + 1, p)));
        }
        all
    }

    /// The pages around this one, the outermost first.
    pub fn around(&self, id: Id) -> Vec<&Rc<Page>> {
        let mut all = Vec::new();
        let mut at = self.page(id).and_then(|p| p.within);
        while let Some(page) = at.and_then(|id| self.page(id)) {
            all.push(page);
            at = page.within;
        }
        all.reverse();
        all
    }

    /// This page and every one inside it.
    pub fn with_all_inside(&self, id: Id) -> HashSet<Id> {
        let mut all = HashSet::new();
        let mut within = usize::MAX;
        for (depth, page) in self.tree() {
            if page.id == id {
                within = depth;
            } else if within != usize::MAX && depth <= within {
                break;
            }
            if within != usize::MAX {
                all.insert(page.id);
            }
        }
        all
    }

    /// The one page with this title. Of two with the same title neither is meant, rather than either.
    pub fn page_called(&self, title: &str) -> Option<&Rc<Page>> {
        let title = plain(title);
        let mut found = self.pages.iter().filter(|p| !title.is_empty() && plain(&p.title) == title);
        found.next().filter(|_| found.next().is_none())
    }

    /// Every title in the form [`plain`] gives it, and the page it leads to: none for a title that two
    /// pages have.
    pub fn titles(&self) -> HashMap<String, Option<Id>> {
        let mut all = HashMap::with_capacity(self.pages.len());
        for page in &self.pages {
            all.entry(plain(&page.title)).and_modify(|id| *id = None).or_insert(Some(page.id));
        }
        all.remove("");
        all
    }

    /// The pages with a link to this one.
    pub fn linking_to(&self, id: Id) -> Vec<&Rc<Page>> {
        let Some(title) = self.page(id).map(|p| p.title.clone()) else { return Vec::new() };
        if self.page_called(&title).is_none_or(|p| p.id != id) {
            return Vec::new();
        }
        let title = plain(&title);
        self.pages.iter()
            .filter(|p| p.id != id && words::links(&p.text).iter().any(|l| plain(l) == title))
            .collect()
    }

    /// Links follow a page to its new title, unless another page still has the old one.
    pub fn rename_links(&mut self, old: &str, new: &str) {
        let (old, new) = (plain(old), new.trim());
        // A title with these in it can't be linked to at all.
        if old.is_empty() || new.is_empty() || new.contains(['[', ']', '|', '#']) {
            return;
        }
        if self.pages.iter().any(|p| plain(&p.title) == old) {
            return;
        }
        for page in &mut self.pages {
            if let Some(text) = words::rename(&page.text, &old, new) {
                Rc::make_mut(page).text = text;
            }
        }
    }

    /// Two devices can each put one page inside the other, or remove the page around one. Such a
    /// page goes to the top, so that it can always be found.
    pub(crate) fn tidy_pages(&mut self) {
        let around: HashMap<Id, Option<Id>> = self.pages.iter().map(|p| (p.id, p.within)).collect();
        let mut fine: HashSet<Id> = HashSet::new();
        let mut loose: HashSet<Id> = HashSet::new();
        for page in &self.pages {
            let mut path = vec![page.id];
            let mut last = page.id;
            while !fine.contains(&last) && !loose.contains(&last) {
                match around.get(&last).copied().flatten() {
                    Some(next) if around.contains_key(&next) && !path.contains(&next) => {
                        path.push(next);
                        last = next;
                    }
                    Some(_) => {
                        loose.insert(last);
                    }
                    None => break,
                }
            }
            fine.extend(path);
        }
        for page in self.pages.iter_mut().filter(|p| loose.contains(&p.id)) {
            Rc::make_mut(page).within = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn desk(pages: &[(u64, &str, &str, Option<u64>)]) -> Desk {
        let page = |&(id, title, text, within): &(u64, &str, &str, Option<u64>)| {
            Rc::new(Page { id: Id(id), title: title.into(), text: text.into(), within: within.map(Id) })
        };
        Desk { pages: pages.iter().map(page).collect(), ..Desk::default() }
    }

    fn tree(d: &Desk) -> Vec<(usize, &str)> {
        d.tree().into_iter().map(|(depth, p)| (depth, p.title.as_str())).collect()
    }

    #[test]
    fn pages_are_listed_with_what_is_inside_them() {
        let d = desk(&[
            (1, "Trip", "", None), (2, "Food", "", Some(1)), (3, "Work", "", None),
            (4, "Snacks", "", Some(2)), (5, "Hotel", "", Some(1)),
        ]);
        assert_eq!(tree(&d), [(0, "Trip"), (1, "Food"), (2, "Snacks"), (1, "Hotel"), (0, "Work")]);
        assert_eq!(d.with_all_inside(Id(1)), [1, 2, 4, 5].map(Id).into());
        assert_eq!(d.with_all_inside(Id(5)), [5].map(Id).into());
        let around: Vec<_> = d.around(Id(4)).iter().map(|p| p.title.as_str()).collect();
        assert_eq!(around, ["Trip", "Food"]);
    }

    #[test]
    fn a_page_in_a_ring_or_in_a_removed_page_is_still_found() {
        let mut d = desk(&[
            (1, "A", "", Some(2)), (2, "B", "", Some(1)), (3, "C", "", Some(2)),
            (4, "D", "", Some(99)), (5, "E", "", Some(4)), (6, "F", "", Some(6)),
        ]);
        d.tidy_pages();
        assert_eq!(d.tree().len(), 6);
        assert_eq!(d.page(Id(5)).unwrap().within, Some(Id(4)));
        let once = d.clone();
        d.tidy_pages();
        assert_eq!(d, once);
    }

    #[test]
    fn links_find_their_page_and_follow_its_title() {
        let mut d = desk(&[
            (1, "Launch plan", "", None),
            (2, "Notes", "See [[launch plan]] and [[Launch Plan|the plan]], not `[[Launch plan]]`.", None),
            (3, "Same", "", None), (4, "same ", "[[Same]]", None),
        ]);
        assert_eq!(d.page_called(" LAUNCH PLAN ").unwrap().id, Id(1));
        assert_eq!(d.page_called("Same"), None);
        assert_eq!(d.linking_to(Id(1)).len(), 1);
        assert_eq!(d.linking_to(Id(3)).len(), 0);
        let before = d.pages[1].text.clone();
        // Another page still has the old title: then that is the one they mean.
        d.rename_links("Launch plan", "Launch day");
        assert_eq!(d.pages[1].text, before);
        Rc::make_mut(&mut d.pages[0]).title = "Launch day".into();
        d.rename_links("Launch plan", "Launch day");
        assert_eq!(
            d.page(Id(2)).unwrap().text,
            "See [[Launch day]] and [[Launch day|the plan]], not `[[Launch plan]]`."
        );
    }
}
