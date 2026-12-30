//! Widgets on the board, and the starter packs.

use bengkel_model::{Amount, Day, NAME, PACKS, Preset, Run, What};

use super::*;
use crate::camera::READABLE;
use crate::device::pretend::TODAY;
use crate::places::{At, Side};
use crate::tables::Slot;

type Make = fn(Id, [f32; 2]) -> Item;

impl Screen {
    /// Adds a widget from the menu, the way someone does.
    fn widget(&mut self, name: &str) -> Id {
        let had: Vec<Id> = self.items().iter().map(|i| i.id).collect();
        self.click("add-button");
        self.0.click_by_role("menuitem", name);
        self.wait(0.6);
        self.items().iter().map(|i| i.id).find(|id| !had.contains(id)).unwrap_or_else(|| panic!("no {name} was added"))
    }

    fn what(&self, id: Id) -> &What {
        &self.state().board.get(id).expect("on the board").what
    }

    /// Everything written on a thing.
    fn words(&self, key: &str) -> String {
        self.0.find_text(key)
    }

    /// Whether something with this key lies within the window, below what covers it.
    fn in_reach(&self, key: &str, size: (f32, f32)) -> bool {
        self.0.find(key).is_some_and(|(x, y)| (0.0..size.0).contains(&x) && (0.0..size.1).contains(&y))
    }
}

trait FindText {
    fn find_text(&self, key: &str) -> String;
}

impl FindText for Runtime<State> {
    fn find_text(&self, key: &str) -> String {
        self.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).and_then(|e| e.label).unwrap_or_default()
    }
}

fn day(words: &str) -> Day {
    Day::read(words).unwrap()
}

/// A board with one projects database: three records, one of them done.
fn with_projects(size: (f32, f32)) -> (Screen, Id) {
    let mut s = Screen::first(size);
    s.act(|s, tx| s.clear(tx));
    s.act(|s, tx| s.add_table(Preset::Projects, tx));
    let table = s.state().board.desk().tables[0].clone();
    let field = |name: &str| table.fields.iter().find(|f| f.name == name).expect("a field").id;
    let (status, date) = (field("Status"), table.fields.iter().find(|f| f.kind == bengkel_model::Kind::Date).unwrap().id);
    for (name, state, due) in [("Paint the door", "Doing", "2026-12-28"), ("Order chairs", "To do", "2026-12-31"), ("Call Mira", "Done", "")] {
        s.act(|s, tx| {
            let cells = [(NAME, name), (status, state), (date, due)].into_iter().filter(|(_, w)| !w.is_empty());
            s.new_record(table.id, cells.map(|(f, w)| (f, w.to_string())).collect());
            s.changed(tx);
        });
    }
    s.act(|s, tx| s.go_to(At::Board, tx));
    (s, table.id)
}

#[test]
fn a_database_list_shows_ticks_and_opens_records() {
    for size in [LAPTOP, PHONE] {
        let (mut s, table) = with_projects(size);
        let list = s.widget("Database list");
        assert!(matches!(s.what(list), What::Records { table: Some(t), view: Some(_), .. } if *t == table));
        assert_eq!(s.focus(), "write-table-trigger");
        s.click("done");
        let records: Vec<Id> = s.state().board.desk().table(table).unwrap().records.iter().map(|r| r.id).collect();
        let row = |r: Id| format!("row-{list}-{r}");
        assert!(s.words(&row(records[0])).contains("2 days late"), "{}", s.words(&row(records[0])));
        assert!(s.words(&row(records[1])).contains("Tomorrow"));

        // A tick sets the status, and undo takes it back without leaving the board.
        s.click(&format!("done-{list}-{}", records[1]));
        let status = |s: &Screen, i: usize| {
            let t = s.state().board.desk().table(table).unwrap().clone();
            t.records[i].get(t.fields.iter().find(|f| f.name == "Status").unwrap().id).to_string()
        };
        assert_eq!(status(&s, 1), "Done");
        s.ctrl('z', false);
        assert_eq!((status(&s, 1).as_str(), s.state().here.at), ("To do", At::Board));

        // A press opens the record, and Done leads back to the board and the same row.
        s.click(&row(records[0]));
        assert_eq!((s.state().here.at, s.state().here.side), (At::Table(table), Some(Side::Record(records[0]))));
        s.click("side-done");
        s.wait(0.3);
        assert_eq!((s.state().here.at, s.state().here.side), (At::Board, None));
        assert_eq!(s.focus(), row(records[0]));

        // One more is written in its database. Left empty it goes again.
        s.click(&format!("add-row-{list}"));
        assert_eq!(s.focus(), Slot::Cell(NAME).key());
        s.key(Key::Escape);
        assert_eq!((s.state().here.at, s.state().board.desk().tables[0].records.len()), (At::Board, 3));
        s.click(&format!("add-row-{list}"));
        s.write("Sweep");
        s.key(Key::Escape);
        assert_eq!(s.state().board.desk().tables[0].records.len(), 4);
        s.click(&format!("open-{list}"));
        assert_eq!((s.state().here.at, s.state().here.side), (At::Table(table), None));
    }
}

#[test]
fn a_ticked_record_leaves_a_list_of_what_is_left_and_the_keyboard_goes_on() {
    let mut s = Screen::first(LAPTOP);
    s.act(|s, tx| s.clear(tx));
    s.act(|s, tx| s.add_pack(0, tx));
    let table = s.state().board.desk().tables[0].clone();
    assert_eq!(table.name, "Assignments");
    let new: Vec<Id> = ["Essay", "Lab report"].map(|name| {
        let mut id = None;
        s.act(|s, tx| {
            id = Some(s.new_record(table.id, [(NAME, name.to_string())].into()));
            s.changed(tx);
        });
        id.unwrap()
    }).into();
    let list = s.id("What’s due");
    s.click(&format!("done-{list}-{}", new[0]));
    assert!(!s.shows(&format!("row-{list}-{}", new[0])));
    assert!(s.shows("told"));
    assert_eq!(s.focus(), format!("done-{list}-{}", new[1]));
    s.click("told-undo");
    assert!(s.shows(&format!("row-{list}-{}", new[0])) && s.state().here.at == At::Board);
    s.click(&format!("done-{list}-{}", new[0]));
    s.click(&format!("done-{list}-{}", new[1]));
    assert_eq!(s.focus(), item_key(list));
    assert_eq!(s.state().told.as_ref().unwrap().words, "“Lab report” is done");

    // A list of what is done says the other thing.
    let field = s.state().board.desk().table(table.id).unwrap().done().unwrap().field;
    s.act(|s, tx| {
        s.board.change(None, |desk, _| {
            let t = desk.tables.iter_mut().find(|t| t.id == table.id).unwrap();
            let view = &mut std::rc::Rc::make_mut(t).views[0];
            view.any = false;
            view.filters = vec![bengkel_model::Filter { field, op: bengkel_model::Op::Is, value: "Done".into() }];
        });
        s.changed(tx);
    });
    s.click(&format!("done-{list}-{}", new[0]));
    assert_eq!(s.state().told.as_ref().unwrap().words, "“Essay” is not done any more");
}

#[test]
fn a_list_offers_a_first_database_and_says_when_its_own_is_gone() {
    let mut s = Screen::first(PHONE);
    let list = s.widget("Database list");
    assert_eq!(s.focus(), "first-database");
    s.click("first-database");
    assert_eq!(s.state().board.desk().tables.len(), 1);
    s.click("done");
    assert!(s.shows(&format!("add-row-{list}")));
    let table = s.state().board.desk().tables[0].id;
    s.act(|s, tx| {
        s.board.change(None, |desk, _| desk.tables.retain(|t| t.id != table));
        s.changed(tx);
    });
    assert!(s.shows(&format!("choose-{list}")));
    // Without a database chosen, a new one that was left alone goes away again.
    let count = s.items().len();
    s.widget("Database list");
    s.key(Key::Escape);
    assert_eq!(s.items().len(), count);
}

#[test]
fn a_focus_timer_runs_pauses_and_says_when_it_is_over() {
    let mut s = Screen::first(LAPTOP);
    let id = s.widget("Focus timer");
    assert!(s.state().writing.is_none(), "it can start as it is");
    let digits = |s: &Screen| s.state().clocks[&id].digits.get().to_string();
    assert_eq!(digits(&s), "25:00");
    s.click(&format!("shorter-{id}"));
    s.click(&format!("longer-{id}"));
    s.click(&format!("shorter-{id}"));
    assert_eq!(digits(&s), "20:00");
    s.act(|s, tx| s.set_minutes(id, 1, None, tx));
    s.click(&format!("go-{id}"));
    s.wait(9.6);
    assert_eq!(digits(&s), "0:50");
    assert_eq!(s.focus(), format!("go-{id}"));
    s.click(&format!("go-{id}"));
    assert!(matches!(s.what(id), What::Timer { run: Run::Left(_), .. }));
    let paused = digits(&s);
    s.wait(3.0);
    assert_eq!(digits(&s), paused);

    // Closed while it runs, it goes on: the end is a moment, not a count.
    s.click(&format!("go-{id}"));
    s.wait(1.0);
    let mut s = Screen::again(LAPTOP);
    assert!(!s.shows("told"));
    s.wait(20.0);
    let left = digits(&s);
    assert!(("0:26"..="0:29").contains(&left.as_str()), "{left}");
    s.wait(31.0);
    assert_eq!(digits(&s), "0:00");
    assert_eq!(s.state().told.as_ref().map(|t| t.words.as_str()), Some("Time’s up"));
    // It stays until it is closed: nobody may be looking.
    s.wait(12.0);
    s.click("told-close");
    // Opened again later it says nothing more.
    s.wait(1.0);
    let mut s = Screen::again(LAPTOP);
    s.wait(3.0);
    assert!(!s.shows("told"));
    s.click(&format!("reset-{id}"));
    assert!(matches!(s.what(id), What::Timer { run: Run::Still, .. }) && digits(&s) == "1:00");
}

#[test]
fn a_running_timer_lays_nothing_out_again() {
    let mut s = Screen::first(LAPTOP);
    let id = s.widget("Focus timer");
    s.click(&format!("go-{id}"));
    s.wait(1.0);
    let before = s.state().clocks[&id].digits.get();
    let views = crate::view::DRAWN.get();
    s.wait(5.0);
    assert_ne!(s.state().clocks[&id].digits.get(), before);
    assert_eq!(crate::view::DRAWN.get(), views, "only the digits and the ring move");
}

#[test]
fn a_timer_takes_only_whole_minutes() {
    let mut s = Screen::first(PHONE);
    let id = s.widget("Focus timer");
    s.act(|s, tx| s.write(id, None, tx));
    assert_eq!(s.focus(), "write-minutes");
    let now = |s: &Screen| if let What::Timer { minutes, .. } = s.what(id) { *minutes } else { 0 };
    s.ctrl('a', false);
    for (typed, minutes, right) in [("4", 4, true), ("5", 45, true), ("x", 45, false)] {
        s.write(typed);
        assert_eq!((now(&s), !s.state().writing.as_ref().unwrap().is_wrong(Part::Minutes)), (minutes, right), "{typed}");
    }
    s.click("minutes-50");
    assert_eq!(now(&s), 50);
    assert_eq!(s.state().writing.as_ref().unwrap().edit(Part::Minutes).unwrap().text, "50");
}

#[test]
fn a_countdown_counts_to_a_day_and_moves_on_at_midnight() {
    let mut s = Screen::first(LAPTOP);
    let id = s.widget("Countdown");
    assert_eq!(s.focus(), "write-title");
    s.write("Launch");
    s.act(|s, tx| s.choose_day(id, Some(day("2027-01-23")), tx));
    assert_eq!(s.state().when.value().map(|d| (d.month(), d.day())), Some((1, 23)));
    s.key(Key::Escape);
    let label = |s: &Screen| s.words(&item_key(id));
    assert!(label(&s).starts_with("Launch. Countdown. 24 days to go."), "{}", label(&s));
    TODAY.set(day("2026-12-31"));
    s.wait(61.0);
    assert!(label(&s).contains("23 days to go"), "{}", label(&s));
    // Coming back to the page asks at once.
    TODAY.set(day("2027-01-24"));
    s.act(|s, _| s.catch_up_with_time());
    assert!(label(&s).contains("1 day ago"), "{}", label(&s));
}

#[test]
fn a_goal_counts_and_keeps_only_numbers() {
    for size in [LAPTOP, PHONE] {
        let mut s = Screen::first(size);
        let id = s.widget("Goal");
        s.write("Income");
        s.key(Key::Enter);
        assert_eq!(s.focus(), "write-now");
        let numbers = |s: &Screen| match s.what(id) {
            What::Goal { now, target, step, unit, .. } => format!("{now} {target} {step} {unit}"),
            _ => String::new(),
        };
        s.ctrl('a', false);
        s.write("1250.5");
        s.key(Key::Enter);
        s.ctrl('a', false);
        s.write("5000,");
        assert_eq!(numbers(&s), "1250.5 5000 1 ");
        assert!(s.state().writing.as_ref().unwrap().is_wrong(Part::Target));
        s.key(Key::Backspace);
        s.key(Key::Enter);
        s.ctrl('a', false);
        s.write("100");
        s.key(Key::Enter);
        s.write("RM");
        s.key(Key::Enter);
        assert!(s.state().writing.is_none());
        assert_eq!(numbers(&s), "1250.5 5000 100 RM");
        s.click(&format!("more-{id}"));
        s.click(&format!("more-{id}"));
        s.click(&format!("less-{id}"));
        assert_eq!(numbers(&s), "1350.5 5000 100 RM");
        assert!(s.words(&item_key(id)).contains("RM 1,350.5 of RM 5,000"));
        // Each press is one step back.
        s.ctrl('z', false);
        s.ctrl('z', false);
        assert_eq!(numbers(&s), "1350.5 5000 100 RM");
        s.wait(1.0);
        assert!(matches!(kept().unwrap().get(id).unwrap().what, What::Goal { now, .. } if now == Amount::read("1350.5").unwrap()));
    }
}

#[test]
fn habits_are_added_ticked_and_counted_in_a_row() {
    for size in [LAPTOP, PHONE] {
        TODAY.set(day("2026-12-30"));
        let mut s = Screen::first(size);
        let id = s.widget("Habits");
        assert_eq!(s.focus(), "write-new-task");
        for words in ["Read", "Walk"] {
            s.write(words);
            s.key(Key::Enter);
        }
        s.click("done");
        let habit = |s: &Screen, i: usize| match s.what(id) { What::Habits { habits, .. } => habits[i].clone(), _ => unreachable!() };
        let read = habit(&s, 0).id;
        for d in ["2026-12-28", "2026-12-29", "2026-12-30"] {
            let key = format!("day-{read}-{d}");
            assert!(s.in_reach(&key, size), "{key}");
            s.click(&key);
        }
        assert_eq!(habit(&s, 0).in_a_row(day("2026-12-30")), 3);
        s.click(&format!("day-{read}-2026-12-29"));
        assert_eq!(habit(&s, 0).in_a_row(day("2026-12-30")), 1);
        assert_eq!(habit(&s, 1).days.len(), 0);
        s.wait(1.0);
        let s = Screen::again(size);
        assert_eq!(habit(&s, 0).days.len(), 2);
    }
}

#[test]
fn links_open_the_web_and_pages_and_say_what_is_no_address() {
    let mut s = Screen::first(LAPTOP);
    s.act(|s, tx| s.add_page(None, "Recipes", tx));
    let page = s.state().board.desk().pages[0].id;
    s.act(|s, tx| s.go_to(At::Board, tx));
    let id = s.widget("Links");
    assert_eq!(s.focus(), "write-new-task");
    s.write("krackeddevs.com/labs");
    s.key(Key::Enter);
    s.write("not one");
    s.click("add-new-line");
    s.act(|s, tx| s.add_own_link(id, &format!("#page/{page}"), tx));
    let line = |s: &Screen, i: usize| match s.what(id) { What::Links { links, .. } => links[i].id, _ => unreachable!() };
    let lines = [0, 1, 2].map(|i| line(&s, i));
    s.act(|s, tx| tx_focus(s, tx, Part::Line(lines[0])));
    s.write("KD");
    s.click("done");
    assert_eq!(s.words(&format!("link-{}", lines[0])), "KD. krackeddevs.com");
    assert_eq!(s.words(&format!("link-{}", lines[2])), "Recipes. Page");
    let _ = s.0.take_url_requests();
    s.click(&format!("link-{}", lines[0]));
    assert_eq!(s.0.take_url_requests(), ["https://krackeddevs.com/labs"]);
    s.click(&format!("link-{}", lines[1]));
    assert!(s.state().told.as_ref().is_some_and(|t| t.words.contains("isn’t an address")));
    assert!(s.0.take_url_requests().is_empty());
    s.click(&format!("link-{}", lines[2]));
    assert_eq!(s.state().here.at, At::Page(page));
    // The page goes, and the link says so instead of leading nowhere.
    s.act(|s, tx| s.remove_page(page, tx));
    s.act(|s, tx| s.go_to(At::Board, tx));
    s.click(&format!("link-{}", lines[2]));
    assert_eq!(s.state().here.at, At::Board);
    assert!(s.state().told.as_ref().is_some_and(|t| t.words.contains("isn’t there any more")));
}

fn tx_focus(_: &mut State, tx: &mut Tx, part: Part) {
    tx.focus_when_shown_and_reveal(part.key(), false);
}

#[test]
fn every_widget_can_be_reached_and_changed_on_a_phone_with_its_keyboard_up() {
    let makes: [(Make, &str); 6] = [
        (Item::records, "write-table-trigger"), (Item::timer, "write-minutes"), (Item::countdown, "write-title"),
        (Item::goal, "write-title"), (Item::habits, "write-new-task"), (Item::links, "write-new-task"),
    ];
    for (make, first) in makes {
        let (mut s, _) = with_projects(PHONE);
        s.act(|s, tx| s.add(make, tx));
        let id = s.items().last().unwrap().id;
        // A timer waits to be asked.
        if s.state().writing.is_none() {
            s.act(|s, tx| s.write(id, None, tx));
        }
        assert_eq!(s.focus(), first);
        keyboard(&mut s, 400.0);
        for key in [first, "done"] {
            assert!(s.in_reach(key, (PHONE.0, 400.0)), "{first}: {key} at {:?}", s.0.find(key));
        }
        keyboard(&mut s, PHONE.1);
        s.click("done");
        assert!(s.state().writing.is_none());
    }
}

#[test]
fn a_pack_is_added_beside_what_is_there_and_undone_at_once() {
    for size in [LAPTOP, PHONE] {
        for (i, pack) in PACKS.iter().enumerate() {
            let mut s = Screen::first(size);
            let before = s.state().board.desk().clone();
            s.act(|s, tx| s.go_to(At::Packs, tx));
            assert!(s.shows(&format!("pack-{}", pack.key)));
            s.act(|s, tx| s.add_pack(i, tx));
            assert_eq!(s.state().here.at, At::Board);
            let desk = s.state().board.desk();
            assert_eq!(desk.items[..4], before.items[..]);
            assert!(desk.items.len() >= 9 && !desk.tables.is_empty() && desk.pages.len() >= 4, "{}", pack.name);
            // Its first thing is in view.
            let first = s.state().current.unwrap();
            assert!(s.in_reach(&item_key(first), size), "{} {size:?}", pack.name);
            s.wait(1.0);
            assert_eq!(kept().as_ref(), Some(s.state().board.desk()));
            s.ctrl('z', false);
            assert_eq!(s.state().board.desk(), &before);
            // And what is left is in view again, not just an edge of it.
            s.wait(0.6);
            let whole = |i: &Item| {
                let [x, y, w, h] = seen(&s, &item_key(i.id));
                x >= 0.0 && y >= 0.0 && x + w <= size.0 && y + h <= size.1
            };
            assert!(before.items.iter().any(|i| s.shows(&item_key(i.id)) && whole(i)), "{} {size:?}", pack.name);
        }
    }
}

#[test]
fn a_pack_can_be_added_right_after_the_app_opened_at_the_packs() {
    ADDRESS.set("https://example.test/#packs".into());
    let mut s = Screen::first(LAPTOP);
    ADDRESS.set(String::new());
    assert_eq!(s.state().here.at, At::Packs);
    s.act(|_, tx| tx.scroll_into_view("add-pack-founder"));
    s.click("add-pack-founder");
    let list = s.id("Follow up");
    assert!(s.in_reach(&item_key(list), LAPTOP));
    let page = s.state().board.desk().page_called("Campaign brief").unwrap().id;
    let What::Links { links, .. } = &s.titled("Pages to fill in").what else { panic!() };
    let line = links[0].id;
    s.click(&format!("link-{line}"));
    assert_eq!(s.state().here.at, At::Page(page));
}

/// Adds one of each kind, copies it, and asks each time whether all of it lies between the bars. Where that
/// would make it too small to read, it begins right below the upper bar, as large as it was.
fn what_is_new_lies_clear(size: (f32, f32)) {
    let kinds: [(&str, Make); 9] = [
        ("card", Item::card), ("note", Item::note), ("task list", Item::list), ("database list", Item::records),
        ("focus timer", Item::timer), ("countdown", Item::countdown), ("goal", Item::goal), ("habits", Item::habits),
        ("links", Item::links),
    ];
    let mut wrong = Vec::new();
    for (name, make) in kinds {
        let (mut s, _) = with_projects(size);
        s.act(|s, tx| s.go_to(At::Board, tx));
        // Something to lie beside, as on a board in use.
        for at in [[0.0, 0.0], [380.0, 0.0], [0.0, 400.0]] {
            s.act(|s, _| { s.board.add(|id| Item::note(id, at)); });
        }
        let mut clear = |s: &Screen, when: &str, id: Id| {
            let [x, y, w, h] = seen(s, &item_key(id));
            let start = if s.shows("brand") { let [_, y, _, h] = seen(s, "brand"); y + h } else { 0.0 };
            let end = ["in-hand", "toolbar"].into_iter().find(|bar| s.shows(bar)).map_or(size.1, |bar| seen(s, bar)[1]);
            let too_tall = s.state().board.get(id).unwrap().size[1] * READABLE > end - start - 48.0;
            let ends = if too_tall { y <= start + 40.0 } else { y + h <= end };
            if x < 0.0 || x + w > size.0 || y < start || !ends {
                wrong.push(format!("{name}, {when}: {x:.0} to {:.0} and {y:.0} to {:.0}, free is {start:.0} to {end:.0}", x + w, y + h));
            }
        };
        s.act(|s, tx| s.add(make, tx));
        s.wait(0.6);
        let id = s.state().picked.expect("what is new is in hand");
        if s.state().writing.is_some() {
            clear(&s, "open", id);
            // Left empty, it would go.
            s.act(|s, _| { s.board.update(id, None, |i| i.set_title("New")); });
            // A phone's keyboard is still there when Done is pressed, and goes then.
            let upright = size.0 < size.1;
            if upright {
                s.0.set_viewport((size.0, 471.0), 1.0);
                s.wait(0.6);
            }
            s.act(|s, tx| { s.put_down(tx); });
            s.0.set_viewport(size, 1.0);
            s.wait(0.6);
            if upright {
                assert_eq!(s.state().camera.zoom.get(), 1.0, "{name} has room enough without the keyboard");
            }
        }
        assert!(s.shows("in-hand"), "{name} is still in hand");
        clear(&s, "added", id);
        s.act(|s, tx| s.copy(id, tx));
        s.wait(0.6);
        clear(&s, "copied", s.state().picked.expect("the copy is in hand"));
    }
    assert!(wrong.is_empty(), "{size:?}, {} lie under a bar:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn what_is_new_lies_clear_on_a_laptop() {
    what_is_new_lies_clear(LAPTOP);
}

#[test]
fn what_is_new_lies_clear_in_kds_page_on_a_laptop() {
    what_is_new_lies_clear((1280.0, 640.0));
}

#[test]
fn what_is_new_lies_clear_in_a_low_window() {
    what_is_new_lies_clear((1366.0, 540.0));
}

#[test]
fn what_is_new_lies_clear_in_a_small_window() {
    what_is_new_lies_clear((800.0, 480.0));
}

#[test]
fn what_is_new_lies_clear_on_a_phone() {
    what_is_new_lies_clear(PHONE);
}

#[test]
fn what_is_new_lies_clear_in_kds_page_on_a_phone() {
    what_is_new_lies_clear((393.0, 640.0));
}

#[test]
fn what_is_new_lies_clear_on_a_phone_on_its_side() {
    what_is_new_lies_clear((740.0, 360.0));
}

#[test]
fn what_fits_is_never_made_smaller_and_a_long_list_stays_where_it_was() {
    let mut s = Screen::first(LAPTOP);
    s.act(|s, tx| s.clear(tx));
    let id = s.widget("Focus timer");
    assert_eq!(s.state().camera.zoom.get(), 1.0);
    s.act(|s, tx| s.copy(id, tx));
    s.wait(0.6);
    assert_eq!(s.state().camera.zoom.get(), 1.0);
    // Someone looks at the end of a list far taller than the window, and presses Done.
    s.act(|s, _| { s.board.update(id, None, |i| i.size = [340.0, 2400.0]); });
    s.act(|s, tx| s.write(id, None, tx));
    s.wait(0.6);
    s.act(|s, tx| { s.camera.pan_by(0.0, -1500.0); s.moved(tx); });
    let was = s.state().camera.place();
    s.act(|s, tx| { s.put_down(tx); });
    s.wait(0.6);
    assert_eq!(s.state().camera.place(), was);
}

#[test]
fn an_empty_board_leads_to_the_packs() {
    let mut s = Screen::first(PHONE);
    s.act(|s, tx| s.clear(tx));
    s.click("empty-packs");
    assert_eq!(s.state().here.at, At::Packs);
}

#[test]
fn two_windows_tick_the_same_habit_and_both_days_stay() {
    let mut s = Screen::first(LAPTOP);
    let id = s.widget("Habits");
    s.write("Read");
    s.click("done");
    s.wait(1.0);
    let mut theirs = kept().unwrap();
    let tick = |desk: &mut Desk, d: &str| {
        let item = desk.items.iter_mut().find(|i| i.id == id).unwrap();
        if let What::Habits { habits, .. } = &mut std::rc::Rc::make_mut(item).what {
            habits[0].days.insert(day(d));
        }
    };
    tick(&mut theirs, "2026-12-29");
    storage::set(SHELF, &write(&theirs)).unwrap();
    s.act(|s, tx| { s.board.change(None, |desk, _| tick(desk, "2026-12-30")); s.changed(tx); });
    s.act(|s, tx| s.heard(tx));
    s.wait(1.0);
    let kept = kept().unwrap();
    assert!(matches!(&kept.get(id).unwrap().what, What::Habits { habits, .. } if habits.len() == 1 && habits[0].days.len() == 2));
}

#[test]
fn a_list_that_grows_while_it_is_written_stays_in_view() {
    for make in [Item::list as Make, Item::habits, Item::links] {
        let mut s = Screen::first(LAPTOP);
        s.act(|s, tx| s.add(make, tx));
        if s.focus() == "write-title" {
            s.key(Key::Enter);
        }
        for i in 0..7 {
            s.write(&format!("example.com/{i}"));
            s.key(Key::Enter);
            let [_, y, _, h] = seen(&s, "done");
            assert!(y > 70.0 && y + h < LAPTOP.1 - 70.0, "{i}: Done is at {y}");
        }
    }
}

#[test]
fn what_is_changed_about_a_widget_lies_in_its_frame() {
    let makes: [(Make, usize); 9] = [
        (Item::records, 0), (Item::timer, 0), (Item::countdown, 0), (Item::goal, 0),
        (Item::habits, 0), (Item::habits, 9), (Item::links, 0), (Item::links, 1), (Item::links, 9),
    ];
    let mut wrong = Vec::new();
    for (size, height) in [(LAPTOP, LAPTOP.1), (PHONE, PHONE.1), (PHONE, 400.0)] {
        for (n, (make, lines)) in makes.into_iter().enumerate() {
            let (mut s, _) = with_projects(size);
            s.act(|s, tx| s.add(make, tx));
            let id = s.items().last().unwrap().id;
            if s.state().writing.is_none() {
                s.act(|s, tx| s.write(id, None, tx));
            }
            for i in 0..lines {
                s.write(&format!("example.com/{i}"));
                s.key(Key::Enter);
            }
            s.0.set_viewport((size.0, height), 1.0);
            s.wait(0.8);
            let all = s.0.elements();
            let inside = |a: [f32; 4], b: [f32; 4]| {
                a[0] >= b[0] - 1.0 && a[1] >= b[1] - 1.0 && a[0] + a[2] <= b[0] + b[2] + 1.0 && a[1] + a[3] <= b[1] + b[3] + 1.0
            };
            let frame = seen(&s, &item_key(id));
            // What scrolls is cut off by the frame it scrolls in, so only that frame counts.
            let still: Vec<_> = all.iter().filter(|e| {
                let within = e.path.split_once(&item_key(id)).map_or("", |(_, rest)| rest);
                let scrolls = within.contains("write-parts/") || within.contains("write-tasks/");
                !e.exiting && !scrolls && (e.focusable && !within.is_empty() || within.ends_with("write-parts") || within.ends_with("write-tasks"))
            }).collect();
            assert!(still.len() >= 3, "{n}: {}", still.len());
            for (i, e) in still.iter().enumerate() {
                if !inside(e.rect, frame) {
                    wrong.push(format!("{n} at {}x{height}: {} {:?} is out of {frame:?}", size.0, e.path, e.rect));
                }
                for other in &still[i + 1..] {
                    let ([ax, ay, aw, ah], [bx, by, bw, bh]) = (e.rect, other.rect);
                    if ax + 1.0 < bx + bw && bx + 1.0 < ax + aw && ay + 1.0 < by + bh && by + 1.0 < ay + ah {
                        wrong.push(format!("{n} at {}x{height}: {} {:?} is over {} {:?}", size.0, e.path, e.rect, other.path, other.rect));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn everything_on_a_widget_is_large_enough_to_touch() {
    let mut small = Vec::new();
    let mut look = |s: &Screen, id: Id| {
        let own = item_key(id);
        small.extend(s.0.elements().into_iter()
            // The parts of a date share one field, which is large enough.
            .filter(|e| !e.exiting && e.focusable && !e.path.contains("/segments/") && e.path.contains(&format!("{own}/")) && (e.target[2] < 43.9 || e.target[3] < 43.9))
            .map(|e| format!("{} {:?}", e.path.rsplit_once(&own).unwrap().1, e.target)));
    };
    let makes = [Item::records as Make, Item::timer, Item::countdown, Item::goal, Item::habits, Item::links];
    for make in makes {
        let (mut s, _) = with_projects(PHONE);
        s.act(|s, tx| s.add(make, tx));
        let id = s.items().last().unwrap().id;
        // One that is left alone goes away again.
        if !matches!(s.what(id), What::Records { .. } | What::Timer { .. }) {
            s.write("example.com");
            s.key(Key::Enter);
        }
        if s.state().writing.is_none() {
            s.act(|s, tx| s.write(id, None, tx));
        }
        look(&s, id);
        s.click("done");
        s.act(|s, _| s.camera.set(1.0, [-s.board.get(id).unwrap().at[0] + 10.0, -s.board.get(id).unwrap().at[1] + 100.0]));
        s.wait(0.3);
        look(&s, id);
    }
    assert!(small.is_empty(), "\n{}", small.join("\n"));
}
