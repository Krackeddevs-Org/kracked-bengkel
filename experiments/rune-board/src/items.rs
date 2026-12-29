//! What is on the board: 200 cards, one note and one task list.

use rune::{Live, TextEdit};

use crate::camera::Rect;

pub const CARDS: usize = 200;
const COLUMNS: usize = 20;
const GAP: f32 = 28.0;
pub const CARD: [f32; 2] = [240.0, 136.0];
pub const NOTE: Rect = [0.0, 0.0, 340.0, 336.0];
pub const TASKS: Rect = [NOTE[2] + GAP, 0.0, 340.0, 336.0];

pub const TAGS: [&str; 5] = ["Event", "Guild", "Bug", "Idea", "Design"];

pub struct Card {
    pub title: String,
    pub body: &'static str,
    pub tag: usize,
    /// How far along it is, 0 to 1.
    pub progress: f32,
    pub at: [f32; 2],
    /// Where a drag in progress has taken it, on top of `at`.
    pub nudge: Live<[f32; 2]>,
}

impl Card {
    pub fn rect(&self) -> Rect {
        [self.at[0], self.at[1], CARD[0], CARD[1]]
    }
}

pub struct Task {
    pub id: u32,
    pub text: String,
    pub done: bool,
}

pub fn cards() -> Vec<Card> {
    const DO: [&str; 8] =
        ["Plan", "Fix", "Design", "Write", "Test", "Review", "Record", "Launch"];
    const WHAT: [&str; 9] = [
        "the Penang meetup", "guild invites", "the profile card", "a welcome note",
        "the wiki search", "event reminders", "the demo video", "badge artwork", "the map page",
    ];
    const BODY: [&str; 6] = [
        "Ask who can help this week, then share the first draft in the group.",
        "Works on a laptop. Still jumps on small phones when the keyboard opens.",
        "Keep it short and friendly. Two pictures are enough.",
        "Waiting for a reply from the venue. Check again on Friday.",
        "Collect three examples we like before we start drawing.",
        "Done on dev. Needs one more pair of eyes before it goes out.",
    ];
    (0..CARDS)
        .map(|i| {
            let (column, row) = (i % COLUMNS, i / COLUMNS);
            let pitch = [CARD[0] + GAP, CARD[1] + GAP];
            let middle = (TASKS[0] + TASKS[2]) / 2.0;
            let left = middle - (COLUMNS as f32 * pitch[0] - GAP) / 2.0;
            // Five rows above the note and the tasks, five below.
            let y = if row < 5 {
                (row as f32 - 5.0) * pitch[1]
            } else {
                NOTE[3] + GAP + (row as f32 - 5.0) * pitch[1]
            };
            Card {
                title: format!("{} {}", DO[i % DO.len()], WHAT[i * 7 % WHAT.len()]),
                body: BODY[i * 5 % BODY.len()],
                tag: i * 3 % TAGS.len(),
                progress: (i * 37 % 101) as f32 / 100.0,
                at: [left + column as f32 * pitch[0], y],
                nudge: Live::new([0.0; 2]),
            }
        })
        .collect()
}

pub fn tasks() -> Vec<Task> {
    [("Book the hall", true), ("Send the invites", false), ("Print name tags", false)]
        .into_iter()
        .zip(1..)
        .map(|((text, done), id)| Task { id, text: text.into(), done })
        .collect()
}

pub fn note() -> TextEdit {
    TextEdit::new(
        "Meetup ideas\n\nShort talks, then food. Ask two people to show what they built this month.",
    )
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Towards {
    Left,
    Right,
    Up,
    Down,
}

/// The nearest card in one direction, for the arrow keys.
pub fn nearest(cards: &[Card], from: usize, towards: Towards) -> Option<usize> {
    let [x, y] = cards.get(from)?.at;
    let cost = |c: &Card| {
        let (dx, dy) = (c.at[0] - x, c.at[1] - y);
        let (ahead, aside) = match towards {
            Towards::Left => (-dx, dy),
            Towards::Right => (dx, dy),
            Towards::Up => (-dy, dx),
            Towards::Down => (dy, dx),
        };
        (ahead > 1.0).then(|| ahead + 2.0 * aside.abs())
    };
    cards
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != from)
        .filter_map(|(i, c)| cost(c).map(|cost| (i, cost)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_overlaps_at_the_start() {
        let cards = cards();
        assert_eq!(cards.len(), CARDS);
        let mut all: Vec<Rect> = cards.iter().map(Card::rect).collect();
        all.extend([NOTE, TASKS]);
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                let apart = a[0] + a[2] <= b[0] || b[0] + b[2] <= a[0]
                    || a[1] + a[3] <= b[1] || b[1] + b[3] <= a[1];
                assert!(apart, "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn arrow_keys_reach_every_card() {
        let cards = cards();
        let mut seen = vec![false; cards.len()];
        let mut next = vec![0];
        while let Some(i) = next.pop() {
            if !std::mem::replace(&mut seen[i], true) {
                for way in [Towards::Left, Towards::Right, Towards::Up, Towards::Down] {
                    next.extend(nearest(&cards, i, way));
                }
            }
        }
        assert!(seen.iter().all(|s| *s));
        assert_eq!(nearest(&cards, 0, Towards::Right), Some(1));
        assert_eq!(nearest(&cards, 0, Towards::Down), Some(20));
        assert_eq!(nearest(&cards, 0, Towards::Left), None);
        // Across the note and the tasks, straight down.
        assert_eq!(nearest(&cards, 85, Towards::Down), Some(105));
    }
}
