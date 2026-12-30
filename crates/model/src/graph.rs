//! How everything is connected: every page, and what on the board links to one, with a line for each
//! link and for each page inside another.

use std::collections::{HashMap, HashSet};

use crate::{Desk, Id, page::plain, words};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Spot {
    Page(Id),
    /// A card or a note on the board.
    Item(Id),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub spot: Spot,
    pub title: String,
    pub at: [f32; 2],
    /// How many lines end here.
    pub lines: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Graph {
    pub nodes: Vec<Node>,
    /// Places in `nodes`, each pair once.
    pub lines: Vec<(usize, usize)>,
}

/// How far apart two linked pages end up.
const APART: f32 = 150.0;

impl Desk {
    pub fn graph(&self) -> Graph {
        let mut nodes = Vec::new();
        let mut places: HashMap<Id, usize> = HashMap::new();
        // Of two pages with the same title neither is meant.
        let mut titles: HashMap<String, Option<usize>> = HashMap::new();
        for (_, page) in self.tree() {
            places.insert(page.id, nodes.len());
            titles.entry(plain(&page.title)).and_modify(|t| *t = None).or_insert(Some(nodes.len()));
            nodes.push(Node { spot: Spot::Page(page.id), title: page.title.clone(), at: [0.0; 2], lines: 0 });
        }
        titles.remove("");
        let to = |text: &str| -> Vec<usize> {
            words::links(text).iter().filter_map(|l| titles.get(&plain(l)).copied().flatten()).collect()
        };
        let mut seen = HashSet::new();
        let mut lines = Vec::new();
        let mut add = |a: usize, b: usize| {
            if a != b && seen.insert((a.min(b), a.max(b))) {
                lines.push((a.min(b), a.max(b)));
            }
        };
        for page in &self.pages {
            let from = places[&page.id];
            page.within.and_then(|id| places.get(&id)).into_iter().for_each(|b| add(from, *b));
            to(&page.text).into_iter().for_each(|b| add(from, b));
        }
        for item in &self.items {
            let linked = item.text().map(to).unwrap_or_default();
            if !linked.is_empty() {
                linked.into_iter().for_each(|b| add(nodes.len(), b));
                nodes.push(Node { spot: Spot::Item(item.id), title: item.title().into(), at: [0.0; 2], lines: 0 });
            }
        }
        for (a, b) in &lines {
            nodes[*a].lines += 1;
            nodes[*b].lines += 1;
        }
        let mut graph = Graph { nodes, lines };
        graph.arrange();
        graph
    }
}

impl Graph {
    /// Linked pages pull at each other, close ones push each other away, and all of them stay around
    /// the middle. The same pages always end up in the same places.
    fn arrange(&mut self) {
        /// Names need more room beside each other than below.
        const TALL: f32 = 1.35;
        const NEAR: f32 = 260.0;
        let n = self.nodes.len();
        // Starts as a spiral of evenly spread seeds, pages inside one another next to each other.
        let mut at: Vec<[f32; 2]> = (0..n)
            .map(|i| {
                let (far, turn) = (APART * 0.62 * (i as f32).sqrt(), i as f32 * 2.399_963);
                [far * turn.cos(), far * turn.sin()]
            })
            .collect();
        let steps = if n < 2 { 0 } else { (90_000 / n).clamp(40, 300) };
        let mut push = vec![[0.0f32; 2]; n];
        for step in 0..steps {
            push.iter_mut().for_each(|p| *p = [0.0; 2]);
            // Only those close by push, found through a grid, so thousands of pages stay quick.
            let cell = |p: [f32; 2]| ((p[0] / NEAR).floor() as i32, (p[1] / NEAR).floor() as i32);
            let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
            at.iter().enumerate().for_each(|(i, p)| grid.entry(cell(*p)).or_default().push(i));
            for i in 0..n {
                let (cx, cy) = cell(at[i]);
                for (x, y) in (-1..=1).flat_map(|x| (-1..=1).map(move |y| (cx + x, cy + y))) {
                    for &j in grid.get(&(x, y)).into_iter().flatten().filter(|j| **j != i) {
                        let (dx, dy) = (at[i][0] - at[j][0], (at[i][1] - at[j][1]) * TALL);
                        let far = dx.hypot(dy).max(1.0);
                        let force = (1.0 - far / NEAR).max(0.0) * 46.0;
                        push[i][0] += dx / far * force;
                        push[i][1] += dy / far * force / TALL;
                    }
                }
                push[i][0] -= at[i][0] * 0.012;
                push[i][1] -= at[i][1] * 0.016;
            }
            for &(a, b) in &self.lines {
                let (dx, dy) = (at[b][0] - at[a][0], at[b][1] - at[a][1]);
                let far = dx.hypot(dy).max(1.0);
                let force = (far - APART) * 0.12;
                // Something with many lines doesn't jump at each of them.
                for (i, way) in [(a, 1.0), (b, -1.0)] {
                    let pull = way * force / far / (self.nodes[i].lines as f32).sqrt();
                    push[i][0] += dx * pull;
                    push[i][1] += dy * pull;
                }
            }
            let most = 40.0 * (1.0 - step as f32 / steps as f32) + 1.0;
            for (p, by) in at.iter_mut().zip(&push) {
                let slower = (most / by[0].hypot(by[1]).max(0.01)).min(1.0);
                *p = [p[0] + by[0] * slower, p[1] + by[1] * slower];
            }
        }
        self.nodes.iter_mut().zip(at).for_each(|(node, [x, y])| node.at = [x.round(), y.round()]);
    }

    /// The smallest rectangle around all of it.
    pub fn bounds(&self) -> Option<[f32; 4]> {
        let first = self.nodes.first()?.at;
        let [x0, y0, x1, y1] = self.nodes.iter().fold([first[0], first[1], first[0], first[1]], |[a, b, c, d], n| {
            [a.min(n.at[0]), b.min(n.at[1]), c.max(n.at[0]), d.max(n.at[1])]
        });
        Some([x0, y0, x1 - x0, y1 - y0])
    }

    /// Taller than wide, or the other way round, whichever fits the screen it is shown on. What lies
    /// next to what stays the same.
    pub fn stand(&mut self, tall: bool) -> bool {
        let turn = self.bounds().is_some_and(|[_, _, w, h]| w != h && (h > w) != tall);
        if turn {
            self.nodes.iter_mut().for_each(|n| n.at.swap(0, 1));
        }
        turn
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::*;
    use crate::{Item, Page};

    fn desk(n: u64, text: impl Fn(u64) -> String, within: impl Fn(u64) -> Option<u64>) -> Desk {
        let page = |i| Rc::new(Page { id: Id(i), title: format!("Page {i}"), text: text(i), within: within(i).map(Id) });
        Desk { pages: (1..=n).map(page).collect(), ..Desk::default() }
    }

    #[test]
    fn links_and_pages_inside_pages_become_lines() {
        let mut d = desk(4, |i| if i == 1 { "[[page 2]] [[Page 2]] [[Page 1]] [[Nowhere]]".into() } else { String::new() }, |i| (i == 3).then_some(2));
        let mut note = Item::note(Id(50), [0.0; 2]);
        note.set_text("About [[Page 4]]");
        d.items = vec![Rc::new(note), Rc::new(Item::card(Id(51), [0.0; 2]))];
        let g = d.graph();
        assert_eq!(g.nodes.len(), 5);
        let spot = |id| g.nodes.iter().position(|n| matches!(n.spot, Spot::Page(i) | Spot::Item(i) if i == Id(id))).unwrap();
        let mut lines: Vec<_> = [(1, 2), (2, 3), (4, 50)].map(|(a, b)| (spot(a).min(spot(b)), spot(a).max(spot(b)))).into();
        let mut had = g.lines.clone();
        lines.sort();
        had.sort();
        assert_eq!(had, lines);
        assert_eq!(g.nodes[spot(2)].lines, 2);
        assert_eq!(Desk::default().graph(), Graph::default());
    }

    #[test]
    fn everything_can_be_told_apart_and_stays_where_it_was() {
        for n in [2, 7, 40, 400] {
            let d = desk(n, |i| format!("[[Page {}]]", i / 3), |i| (i % 5 == 0).then_some(1));
            let g = d.graph();
            assert_eq!(g, d.graph());
            let mut closest = f32::MAX;
            for (i, a) in g.nodes.iter().enumerate() {
                for b in &g.nodes[i + 1..] {
                    closest = closest.min((a.at[0] - b.at[0]).hypot(a.at[1] - b.at[1]));
                }
            }
            assert!(closest > 40.0, "{n}: {closest}");
            let [_, _, w, h] = g.bounds().unwrap();
            assert!(w.max(h) < 260.0 * (n as f32).sqrt() + 300.0, "{n}: {w} {h}");
        }
    }
}
