//! Widgets: every change to one, and what they show that isn't on the board itself: the records of a
//! database, the time that is left, and today.

use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use bengkel_model::{Amount, Day, Desk, Habit, Id, Item, LONGEST, NAME, Preset, Run, Table, Topic, What};
use rune::{Live, LiveRegion, LiveText, Tx, WakeKey};
use rune_kit::DateFieldState;

use crate::device;
use crate::pages::named;
use crate::places::{At, Here, Side};
use crate::state::{Part, State, item_key, kind_of};
use crate::tables::date_of;

const TICK: WakeKey = WakeKey::new(5);
const DAY: WakeKey = WakeKey::new(6);
/// How often it is asked whether it is tomorrow yet, in seconds.
const ASK_DAY: f64 = 60.0;

/// The records a widget shows.
pub struct Rows {
    pub table: Rc<Table>,
    pub view: Id,
    /// Their places in the table.
    pub shown: Vec<usize>,
    /// Another number whenever any of this is another.
    pub turn: u64,
}

/// What moves in a focus timer. It is drawn from these alone, so a second passing lays nothing out again.
pub struct Clock {
    pub digits: LiveText,
    /// The part of the ring that is left.
    pub ring: Live<[f32; 2]>,
    /// It was running when last looked at.
    going: bool,
}

impl Clock {
    fn new(minutes: u32, run: Run, now: u64) -> Clock {
        let clock = Clock { digits: LiveText::new(""), ring: Live::new([0.0, 1.0]), going: run.is_going(now) };
        clock.show(minutes, run, now, false);
        clock
    }

    fn show(&self, minutes: u32, run: Run, now: u64, glides: bool) {
        let left = run.left(minutes, now);
        self.digits.set(digits(left));
        let part = [0.0, (left as f32 / Run::Still.left(minutes, now) as f32).clamp(0.0, 1.0)];
        if glides { self.ring.set(part) } else { self.ring.snap(part) };
    }
}

/// `24:59`. A second counts until it is over.
pub fn digits(left: u64) -> String {
    let seconds = left.div_ceil(1000);
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// What a thing is called where it has to have a name.
pub fn name_of(s: &State, item: &Item) -> String {
    // Of a long text the beginning is enough.
    let title = item.title().trim().lines().next().unwrap_or_default();
    match &item.what {
        _ if !title.is_empty() => title.into(),
        What::Records { .. } => s.look.lists.get(&item.id).map_or(kind_of(item).into(), |rows| named(&rows.table.name)),
        what if what.is_widget() || what.keeps_size() => kind_of(item).into(),
        _ => "Untitled".into(),
    }
}

/// The last seven days, today last.
pub fn week(today: Day) -> [Day; 7] {
    std::array::from_fn(|i| today.after(i as i32 - 6))
}

pub fn row_key(item: Id, record: Id) -> String {
    format!("row-{item}-{record}")
}

impl State {
    // ---- What they show --------------------------------------------------------------------------

    pub fn look_at_widgets(&mut self, desk: &Desk) {
        let mut had = std::mem::take(&mut self.look.lists);
        let (mut clocks, now) = (std::mem::take(&mut self.clocks), device::now());
        for item in &desk.items {
            match &item.what {
                What::Records { table: Some(table), view, .. } => {
                    let Some(table) = desk.table(*table) else { continue };
                    let view = view.and_then(|v| table.view(v)).unwrap_or(&table.views[0]);
                    let rows = match had.remove(&item.id) {
                        Some(rows) if Rc::ptr_eq(&rows.table, table) && rows.view == view.id => rows,
                        had => Rows {
                            table: table.clone(), view: view.id, shown: table.show(view, ""),
                            turn: had.map_or(0, |rows| rows.turn) + 1,
                        },
                    };
                    self.look.lists.insert(item.id, rows);
                }
                What::Timer { minutes, run, .. } => {
                    let mut clock = clocks.remove(&item.id).unwrap_or_else(|| Clock::new(*minutes, *run, now));
                    clock.show(*minutes, *run, now, true);
                    // One that just ran out is still told about.
                    clock.going = run.is_going(now) || clock.going && run.is_over(now);
                    self.clocks.insert(item.id, clock);
                }
                _ => {}
            }
        }
    }

    /// The page was away, and maybe asleep: asks again what time it is, at once.
    pub fn catch_up_with_time(&mut self) {
        (self.day_at, self.tick_at) = (None, None);
    }

    /// Every second while a timer runs, and every minute for a new day. True when something has to be laid
    /// out again.
    pub fn time_passes(&mut self, at: f64, tx: &mut Tx) -> bool {
        let mut redraw = false;
        if self.day_at.is_none_or(|due| at >= due) {
            self.day_at = Some(at + ASK_DAY);
            tx.wake_after_key(DAY, Duration::from_secs_f64(ASK_DAY));
            let today = device::today();
            redraw = today != self.today;
            self.today = today;
        }
        if !self.clocks.values().any(|clock| clock.going) {
            self.tick_at = None;
        } else if self.tick_at.is_none_or(|due| at >= due) {
            redraw |= self.tick_clocks(at, tx);
        }
        redraw
    }

    fn tick_clocks(&mut self, at: f64, tx: &mut Tx) -> bool {
        let now = device::now();
        let (mut over, mut next) = (Vec::new(), None::<u64>);
        for item in &self.board.desk().items {
            let What::Timer { minutes, run, .. } = &item.what else { continue };
            let Some(clock) = self.clocks.get_mut(&item.id).filter(|clock| clock.going) else { continue };
            clock.show(*minutes, *run, now, false);
            if run.is_going(now) {
                // Right after the second it shows is over.
                let rest = (run.left(*minutes, now) - 1) % 1000 + 2;
                next = Some(next.map_or(rest, |n| n.min(rest)));
            } else {
                clock.going = false;
                over.push(item.clone());
            }
        }
        self.tick_at = next.map(|ms| at + ms as f64 / 1000.0);
        if let Some(ms) = next {
            tx.wake_after_key(TICK, Duration::from_millis(ms));
        }
        for item in &over {
            let what = item.title().trim();
            let words = if what.is_empty() { "Time’s up".to_string() } else { format!("{what}: time’s up") };
            self.tell(words, false, tx);
            self.tell_until_closed();
        }
        !over.is_empty()
    }

    // ---- Records of a database ---------------------------------------------------------------------

    /// Done, or not after all.
    pub fn tick_row(&mut self, item: Id, record: Id, tx: &mut Tx) {
        let Some(rows) = self.look.lists.get(&item) else { return };
        let (table, view) = (rows.table.clone(), rows.view);
        let Some(done) = table.done() else { return };
        let place = rows.shown.iter().position(|i| table.records[*i].id == record);
        let Some(r) = table.record(record) else { return };
        let (name, was) = (named(r.name()), r.get(done.field) == done.value);
        self.board.update_record(table.id, record, None, |r| {
            let to = if r.get(done.field) == done.value { &done.before } else { &done.value };
            r.set(done.field, to);
        });
        self.changed(tx);
        let Some(rows) = self.look.lists.get(&item).filter(|rows| rows.view == view) else { return };
        if rows.shown.iter().any(|i| rows.table.records[*i].id == record) {
            return;
        }
        // It left the list: the keyboard goes on with the one that took its place.
        let next = place.and_then(|i| rows.shown.get(i.min(rows.shown.len().saturating_sub(1))));
        let next = next.map_or(item_key(item), |i| format!("done-{item}-{}", rows.table.records[*i].id));
        tx.focus_when_shown(next, false);
        self.tell(format!("“{name}” is {}", if was { "not done any more" } else { "done" }), true, tx);
    }

    /// Goes to a record in its database. Done leads back to the board.
    pub fn open_row(&mut self, item: Id, record: Id, tx: &mut Tx) {
        let Some((table, view)) = self.look.lists.get(&item).map(|rows| (rows.table.id, rows.view)) else { return };
        self.current = Some(item);
        self.views.insert(table, view);
        self.visit(Here { at: At::Table(table), side: Some(Side::Record(record)), list: false }, tx);
    }

    pub fn open_rows(&mut self, item: Id, tx: &mut Tx) {
        let Some((table, view)) = self.look.lists.get(&item).map(|rows| (rows.table.id, rows.view)) else { return };
        self.current = Some(item);
        self.views.insert(table, view);
        self.go_to(At::Table(table), tx);
    }

    pub fn add_row(&mut self, item: Id, tx: &mut Tx) {
        self.finish(tx);
        let Some(rows) = self.look.lists.get(&item) else { return };
        let table = rows.table.clone();
        let cells = table.view(rows.view).map_or_else(Default::default, |view| table.fitting(view));
        let new = self.new_record(table.id, cells.clone());
        self.changed(tx);
        self.open_row(item, new, tx);
        self.fresh = Some((new, cells));
        tx.focus_when_shown(crate::tables::Slot::Cell(NAME).key(), false);
    }

    pub fn choose_table(&mut self, item: Id, to: Option<Id>, tx: &mut Tx) {
        let first = to.and_then(|to| self.board.desk().table(to)).map(|t| t.views[0].id);
        self.board.update(item, None, |i| {
            if let What::Records { table, view, .. } = &mut i.what {
                (*table, *view) = (to, first);
            }
        });
        self.changed(tx);
    }

    pub fn choose_view(&mut self, item: Id, to: Id, tx: &mut Tx) {
        self.board.update(item, None, |i| {
            if let What::Records { view, .. } = &mut i.what {
                *view = Some(to);
            }
        });
        self.changed(tx);
    }

    /// A first database, for someone who has none to show.
    pub fn add_table_for(&mut self, item: Id, tx: &mut Tx) {
        self.board.change(None, |desk, ids| {
            let new = Table::new(ids.next(), "Projects", Preset::Projects, ids);
            if let Some(i) = desk.items.iter_mut().find(|i| i.id == item)
                && let What::Records { table, view, .. } = &mut Rc::make_mut(i).what
            {
                (*table, *view) = (Some(new.id), Some(new.views[0].id));
            }
            desk.tables.push(Rc::new(new));
        });
        self.changed(tx);
        tx.focus_when_shown("write-table-trigger", false);
    }

    // ---- Focus timer -------------------------------------------------------------------------------

    fn on_timer(&mut self, id: Id, f: impl FnOnce(&mut u32, &mut Run), tx: &mut Tx) {
        self.board.update(id, None, |i| {
            if let What::Timer { minutes, run, .. } = &mut i.what {
                f(minutes, run);
            }
        });
        self.changed(tx);
    }

    /// Starts it, or goes on from where it was paused.
    pub fn start_timer(&mut self, id: Id, tx: &mut Tx) {
        let now = device::now();
        self.on_timer(id, |minutes, run| *run = run.go(*minutes, now), tx);
        self.tick_at = None;
        tx.wake_after_key(TICK, Duration::ZERO);
        tx.announce("Started", LiveRegion::Polite);
    }

    pub fn pause_timer(&mut self, id: Id, tx: &mut Tx) {
        let now = device::now();
        self.on_timer(id, |_, run| *run = run.pause(now), tx);
        let left = self.clocks.get(&id).map_or(String::new(), |clock| clock.digits.get().to_string());
        tx.announce(format!("Paused with {left} left"), LiveRegion::Polite);
    }

    pub fn reset_timer(&mut self, id: Id, tx: &mut Tx) {
        self.on_timer(id, |_, run| *run = Run::Still, tx);
        tx.focus_when_shown(format!("go-{id}"), false);
        tx.announce("Back to the start", LiveRegion::Polite);
    }

    /// Another length. One that is running goes on until its end; a paused one begins again.
    pub fn set_minutes(&mut self, id: Id, to: u32, topic: Option<Topic>, tx: &mut Tx) {
        let now = device::now();
        self.board.update(id, topic, |i| {
            if let What::Timer { minutes, run, .. } = &mut i.what {
                *minutes = to.clamp(1, LONGEST);
                if !run.is_going(now) {
                    *run = Run::Still;
                }
            }
        });
        self.changed(tx);
    }

    /// Five minutes more or less, by whole fives.
    pub fn step_minutes(&mut self, id: Id, more: bool, tx: &mut Tx) {
        let Some(What::Timer { minutes, .. }) = self.board.get(id).map(|i| &i.what) else { return };
        let to = stepped(*minutes, more);
        self.set_minutes(id, to, None, tx);
        tx.announce(format!("{to} minutes"), LiveRegion::Polite);
    }

    // ---- Goal, countdown, habits and links -----------------------------------------------------------

    pub fn count(&mut self, id: Id, up: bool, tx: &mut Tx) {
        let mut said = String::new();
        self.board.update(id, None, |i| {
            if let What::Goal { now, target, step, unit, .. } = &mut i.what {
                *now = if up { now.plus(*step) } else { now.minus(*step) };
                said = format!("{} of {}", counted(*now, unit), counted(*target, unit));
            }
        });
        self.changed(tx);
        tx.announce(said, LiveRegion::Polite);
    }

    pub fn choose_day(&mut self, id: Id, to: Option<Day>, tx: &mut Tx) {
        self.board.update(id, None, |i| {
            if let What::Countdown { day, .. } = &mut i.what {
                *day = to;
            }
        });
        self.changed(tx);
    }

    /// The field for a countdown's day says what the board says, unless someone is halfway through it.
    pub fn follow_day(&mut self) {
        let item = self.writing.as_ref().and_then(|w| self.board.get(w.id));
        let Some(What::Countdown { day, .. }) = item.map(|i| &i.what) else { return };
        let now = day.and_then(|d| date_of(&d.write()));
        if self.when.value() != now && !self.when.has_draft() {
            self.when = DateFieldState::new(now);
        }
    }

    pub fn tick_day(&mut self, id: Id, habit: Id, day: Day, tx: &mut Tx) {
        self.board.update(id, None, |i| {
            if let What::Habits { habits, .. } = &mut i.what {
                let all = habits.iter_mut().filter(|h| h.id == habit);
                all.for_each(|h: &mut Habit| if !h.days.remove(&day) { h.days.insert(day); });
            }
        });
        self.changed(tx);
    }

    pub fn open_link(&mut self, id: Id, line: Id, tx: &mut Tx) {
        let Some(What::Links { links, .. }) = self.board.get(id).map(|i| &i.what) else { return };
        let Some(link) = links.iter().find(|l| l.id == line).cloned() else { return };
        self.current = Some(id);
        match link.target() {
            Some(_) if link.is_own() && title_of(self.board.desk(), &link.address).is_none() => {
                self.tell("What this link leads to isn’t there any more.", false, tx);
            }
            Some(to) => self.follow_link(&to, tx),
            None => self.tell(format!("“{}” isn’t an address, so it can’t be opened.", link.address.trim()), false, tx),
        }
    }

    /// A page or a database of one's own among the links.
    pub fn add_own_link(&mut self, id: Id, address: &str, tx: &mut Tx) {
        let line = self.board.ids.next();
        self.board.update(id, None, |i| i.add_line(line, address));
        self.changed(tx);
        self.show_open(tx);
        tx.scroll_to_bottom("write-tasks");
        tx.announce("Link added", LiveRegion::Polite);
    }

    // ---- Being written in ----------------------------------------------------------------------------

    /// What writing in a thing begins with: a field, or the first control.
    pub fn first_field(&self, item: &Item) -> String {
        let part = match &item.what {
            What::Card { title, .. } if title.is_empty() => Part::Title,
            What::Card { .. } | What::Note { .. } => Part::Text,
            What::List { title, tasks } if title.is_empty() && tasks.is_empty() => Part::Title,
            What::List { .. } | What::Habits { .. } | What::Links { .. } => Part::NewLine,
            What::Records { .. } if self.board.desk().tables.is_empty() => return "first-database".into(),
            What::Records { .. } => return "write-table-trigger".into(),
            What::Timer { .. } => Part::Minutes,
            What::Goal { title, .. } if !title.is_empty() => Part::Now,
            What::Goal { .. } | What::Countdown { .. } | What::Frame { .. } | What::File { .. } => Part::Title,
            What::Words { .. } | What::Shape { .. } | What::Arrow { .. } | What::Stroke { .. } => Part::Text,
        };
        part.key()
    }

    /// What was typed in one of a widget's smaller fields. What can't be kept stays in the field alone.
    pub fn wrote_part(&mut self, id: Id, part: Part, words: &str, tx: &mut Tx) {
        if !part.takes(words) {
            return self.changed(tx);
        }
        let topic = |n: u8| Some(Topic::Part(id, n));
        let number = Amount::read(words).unwrap_or_default();
        let on_goal = |board: &mut bengkel_model::Board, n, f: &dyn Fn(&mut What)| {
            board.update(id, topic(n), |i| f(&mut i.what));
        };
        match part {
            Part::Minutes => return self.set_minutes(id, words.trim().parse().unwrap_or(25), topic(0), tx),
            Part::Now => on_goal(&mut self.board, 1, &|w| if let What::Goal { now, .. } = w { *now = number }),
            Part::Target => on_goal(&mut self.board, 2, &|w| if let What::Goal { target, .. } = w { *target = number }),
            Part::Step => on_goal(&mut self.board, 3, &|w| if let What::Goal { step, .. } = w { *step = number }),
            Part::Unit => on_goal(&mut self.board, 4, &|w| if let What::Goal { unit, .. } = w { *unit = words.into() }),
            Part::Address(line) => {
                self.board.update(id, Some(Topic::Part(line, 0)), |i| i.set_address(line, words));
            }
            Part::Title | Part::Text | Part::Line(_) | Part::NewLine => return,
        }
        self.changed(tx);
    }
}

/// The next whole five, or the one before.
fn stepped(minutes: u32, more: bool) -> u32 {
    if more { (minutes / 5 + 1) * 5 } else { (minutes.saturating_sub(1) / 5 * 5).max(1) }.min(LONGEST)
}

/// The title of the page or the database an address of one's own leads to.
pub fn title_of(desk: &Desk, address: &str) -> Option<String> {
    let id = |start: &str| address.strip_prefix(start).and_then(Id::read);
    let page = id("#page/").and_then(|id| desk.page(id)).map(|p| named(&p.title));
    page.or_else(|| id("#database/").and_then(|id| desk.table(id)).map(|t| named(&t.name)))
}

/// A number with what it counts: `RM 1,250`, `$20`, `35%`, `12 books`.
pub fn counted(amount: Amount, unit: &str) -> String {
    let (n, unit) = (amount.grouped(), unit.trim());
    let money = (2..=3).contains(&unit.len()) && unit.bytes().all(|b| b.is_ascii_uppercase());
    match unit {
        "" => n,
        "%" => format!("{n}%"),
        _ if money => format!("{unit} {n}"),
        _ if unit.chars().all(|c| !c.is_alphanumeric()) => format!("{unit}{n}"),
        _ => format!("{n} {unit}"),
    }
}

/// Lists by the widget that shows them.
pub type Lists = HashMap<Id, Rows>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_and_numbers_read_as_people_write_them() {
        assert_eq!([0, 1, 1000, 1001, 59_000, 60_000, 1_500_000, 43_200_000].map(digits),
            ["0:00", "0:01", "0:01", "0:02", "0:59", "1:00", "25:00", "720:00"]);
        let n = Amount::read("1250.5").unwrap();
        assert_eq!(["", "RM", "$", "%", "books", " km "].map(|unit| counted(n, unit)),
            ["1,250.5", "RM 1,250.5", "$1,250.5", "1,250.5%", "1,250.5 books", "1,250.5 km"]);
    }

    #[test]
    fn minutes_go_by_whole_fives() {
        assert_eq!([25, 52, 5, 1, 718, 720].map(|m| stepped(m, true)), [30, 55, 10, 5, 720, 720]);
        assert_eq!([25, 52, 5, 1, 6, 720].map(|m| stepped(m, false)), [20, 50, 1, 1, 5, 715]);
    }

    #[test]
    fn a_week_ends_today() {
        let today = Day::read("2026-03-02").unwrap();
        assert_eq!(week(today).map(Day::write)[0], "2026-02-24");
        assert_eq!(week(today)[6], today);
    }
}
