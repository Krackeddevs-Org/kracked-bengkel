//! Starter packs: a few widgets, a database or two and some pages for one kind of work. A pack is added
//! to what someone has and never replaces any of it.
//!
//! Nothing in a pack is made up: its databases are empty and its pages have questions, not answers, so
//! nobody has to clear out examples first. The pages' wording comes from today's packs, by Danial Alias.

use std::rc::Rc;

use crate::{
    Amount, Board, Desk, Field, Filter, Id, Ids, Item, Kind, Layout, NAME, Op, Page, Sort, Table, Task, View, What, plain,
};

pub struct Pack {
    /// Its name in an address.
    pub key: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    make: fn(&mut Maker),
}

pub const PACKS: [Pack; 4] = [
    Pack { key: "study", name: "Study Hub", about: "Keep track of what is due, what to read and what to practise.", make: study },
    Pack { key: "dev", name: "Dev Workspace", about: "Plan features and bugs, and check before each release.", make: dev },
    Pack { key: "client", name: "Client Studio", about: "Follow jobs from the quote to the paid invoice.", make: client },
    Pack { key: "founder", name: "Founder HQ", about: "Follow up with leads, plan posts and test one offer at a time.", make: founder },
];

impl Pack {
    /// Everything in it, on a board of its own.
    pub fn make(&self, ids: &mut Ids) -> Desk {
        let mut maker = Maker { ids, desk: Desk::default(), next: [0.0; 3] };
        (self.make)(&mut maker);
        maker.desk
    }
}

impl Board {
    /// Adds a pack in one step, beside what is there. Gives the part of the board it lies on.
    pub fn add_pack(&mut self, pack: &Pack, near: [f32; 2]) -> [f32; 4] {
        let mut new = pack.make(&mut self.ids);
        let [x, y, w, h] = new.bounds().unwrap_or_default();
        let [to_x, to_y] = self.desk().free_place([w, h], near);
        for item in &mut new.items {
            let item = Rc::make_mut(item);
            item.at = [item.at[0] - x + to_x, item.at[1] - y + to_y];
            item.tidy();
        }
        self.change(None, |desk, _| {
            // A link goes by a page's title, so no two may have the same.
            for i in 0..new.pages.len() {
                let old = new.pages[i].title.clone();
                let title = free_name(&old, |t| desk.pages.iter().any(|p| plain(&p.title) == plain(t)));
                if title != old {
                    Rc::make_mut(&mut new.pages[i]).title = title.clone();
                    new.rename_links(&old, &title);
                }
            }
            for table in &mut new.tables {
                let name = free_name(&table.name, |n| desk.tables.iter().any(|t| plain(&t.name) == plain(n)));
                Rc::make_mut(table).name = name;
            }
            desk.items.append(&mut new.items);
            desk.pages.append(&mut new.pages);
            desk.tables.append(&mut new.tables);
        });
        [to_x.round(), to_y.round(), w, h]
    }
}

fn free_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    std::iter::once(name.to_string()).chain((2..).map(|n| format!("{name} {n}"))).find(|n| !taken(n)).unwrap_or_default()
}

const GAP: f32 = 28.0;
/// The widths of the three columns a pack's things lie in.
const COLUMNS: [f32; 3] = [340.0, 340.0, 260.0];

struct Maker<'a> {
    ids: &'a mut Ids,
    desk: Desk,
    /// Where the next thing in each column begins.
    next: [f32; 3],
}

/// A database in the making. Its fields go by name here.
struct Plan {
    table: Table,
}

impl Plan {
    fn field(&self, name: &str) -> Id {
        self.table.fields.iter().find(|f| f.name == name).map_or(NAME, |f| f.id)
    }

    /// Adds a view with one condition at most, in order of one field at most.
    fn view(&mut self, ids: &mut Ids, name: &str, layout: Layout, only: Option<(&str, Op, &str)>, order: &str) -> Id {
        let mut view = View::new(ids.next(), name, layout);
        view.filters = only.map(|(field, op, value)| Filter { field: self.field(field), op, value: value.into() }).into_iter().collect();
        // What nobody has said anything about yet isn't done either.
        if let Some((field, Op::IsNot, _)) = only {
            view.filters.push(Filter { field: self.field(field), op: Op::Empty, value: String::new() });
            view.any = true;
        }
        view.sort = (!order.is_empty()).then(|| Sort { field: self.field(order), down: false }).into_iter().collect();
        let id = view.id;
        self.table.views.push(view);
        id
    }
}

impl Maker<'_> {
    fn plan(&mut self, name: &str, fields: &[(&str, Kind, &[&str])]) -> Plan {
        let mut all = vec![Field::new(NAME, "Name", Kind::Name, &[])];
        all.extend(fields.iter().map(|(name, kind, options)| Field::new(self.ids.next(), name, *kind, options)));
        Plan { table: Table { id: self.ids.next(), name: name.into(), fields: all, records: Vec::new(), views: Vec::new() } }
    }

    fn keep(&mut self, mut plan: Plan) -> Id {
        plan.table.tidy();
        let id = plan.table.id;
        self.desk.tables.push(Rc::new(plan.table));
        id
    }

    /// A page of questions to answer and steps to take.
    fn page(&mut self, within: Option<Id>, title: &str, about: &str, questions: &[&str], steps: &[&str]) -> Id {
        let mut text = format!("{about}\n");
        questions.iter().for_each(|q| text.push_str(&format!("\n- **{q}:** ")));
        if !steps.is_empty() {
            text.push_str("\n\n## Steps\n");
            steps.iter().for_each(|s| text.push_str(&format!("\n- [ ] {s}")));
        }
        let page = Page { title: title.into(), text, ..Page::new(self.ids.next(), within) };
        let id = page.id;
        self.desk.pages.push(Rc::new(page));
        id
    }

    /// The page the others lie in, with a link to each. It is written last, and comes first.
    fn cover(&mut self, title: &str, about: &str, pages: &[(&str, &str, &[&str], &[&str])]) -> Vec<Id> {
        let links: String = pages.iter().map(|(title, about, ..)| format!("\n- [[{title}]]: {about}")).collect();
        let cover = Page { title: title.into(), text: format!("{about}\n{links}"), ..Page::new(self.ids.next(), None) };
        let id = cover.id;
        self.desk.pages.push(Rc::new(cover));
        pages.iter().map(|(title, about, questions, steps)| self.page(Some(id), title, about, questions, steps)).collect()
    }

    /// Puts a thing at the end of a column.
    fn put(&mut self, column: usize, height: Option<f32>, make: fn(Id, [f32; 2]) -> Item, fill: impl FnOnce(&mut Item, &mut Ids)) {
        let x = COLUMNS[..column].iter().map(|w| w + GAP).sum();
        let mut item = make(self.ids.next(), [x, self.next[column]]);
        fill(&mut item, self.ids);
        item.size = [COLUMNS[column], height.unwrap_or(item.size[1])];
        item.tidy();
        self.next[column] += item.size[1] + GAP;
        self.desk.items.push(Rc::new(item));
    }

    fn records(&mut self, column: usize, height: f32, title: &str, table: Id, view: Id) {
        self.put(column, Some(height), Item::records, |item, _| {
            item.what = What::Records { title: title.into(), table: Some(table), view: Some(view) };
        });
    }

    fn timer(&mut self, column: usize, title: &str, minutes: u32) {
        self.put(column, None, Item::timer, |item, _| {
            item.what = What::Timer { title: title.into(), minutes, run: Default::default() };
        });
    }

    fn countdown(&mut self, column: usize, title: &str) {
        self.put(column, None, Item::countdown, |item, _| item.set_title(title));
    }

    fn goal(&mut self, column: usize, title: &str, target: u32, step: u32, unit: &str) {
        self.put(column, None, Item::goal, |item, _| {
            item.what = What::Goal {
                title: title.into(), now: Amount::ZERO, target: Amount::whole(target), step: Amount::whole(step), unit: unit.into(),
            };
        });
    }

    fn habits(&mut self, column: usize, height: f32, title: &str, names: &[&str]) {
        self.put(column, Some(height), Item::habits, |item, ids| {
            item.set_title(title);
            names.iter().for_each(|name| item.add_line(ids.next(), name));
        });
    }

    /// Links to pages of the pack. Without a name of their own they show the page's title.
    fn links(&mut self, column: usize, height: f32, title: &str, pages: &[Id]) {
        self.put(column, Some(height), Item::links, |item, ids| {
            item.set_title(title);
            pages.iter().for_each(|page| item.add_line(ids.next(), &format!("#page/{page}")));
        });
    }

    fn tasks(&mut self, column: usize, height: f32, title: &str, tasks: &[&str]) {
        self.put(column, Some(height), Item::list, |item, ids| {
            let tasks = tasks.iter().map(|t| Task { id: ids.next(), text: (*t).into(), done: false }).collect();
            item.what = What::List { title: title.into(), tasks };
        });
    }
}

fn study(m: &mut Maker) {
    let mut work = m.plan("Assignments", &[
        ("Subject", Kind::Text, &[]),
        ("Due", Kind::Date, &[]),
        ("Status", Kind::Choice, &["To do", "Doing", "Done"]),
        ("Still missing", Kind::Text, &[]),
    ]);
    let due = work.view(m.ids, "What’s due", Layout::List, Some(("Status", Op::IsNot, "Done")), "Due");
    work.view(m.ids, "Calendar", Layout::Calendar, None, "");
    work.view(m.ids, "Everything", Layout::Table, None, "Due");
    let work = m.keep(work);
    let mut sources = m.plan("Sources", &[
        ("Subject", Kind::Text, &[]),
        ("Address", Kind::Link, &[]),
        ("In my own words", Kind::Text, &[]),
        ("Read", Kind::Tick, &[]),
    ]);
    let to_read = sources.view(m.ids, "To read", Layout::List, Some(("Read", Op::Unticked, "")), "");
    sources.view(m.ids, "Everything", Layout::Table, None, "");
    let sources = m.keep(sources);
    let pages = m.cover("Study Hub", "Pages to fill in. Copy one for each assignment, lecture or exam.", &[
        ("Assignment checklist", "Match each requirement in the brief with where your work meets it.",
            &["Assignment", "Requirement", "What shows it", "Where to check", "Still missing", "How to hand it in"],
            &["Copy one requirement from the brief.", "Point to the page or figure that meets it.", "Open the final file and check each one against the brief."]),
        ("Lecture notes", "Turn an example from class into a question you can answer without your notes.",
            &["Topic", "Example from class", "Method", "Question to try later", "Answer", "To ask in class"],
            &["Choose one example from the lecture.", "Change one number and write a question about it.", "Solve it without help and keep the answer apart."]),
        ("Practice and retry", "Answer from memory, then plan a second try for the step you missed.",
            &["Question", "My answer", "Right answer", "What to practise", "Next try"],
            &["Cover the answer and solve it.", "Compare line by line and mark the first gap.", "Plan another try without the hint."]),
        ("Exam study plan", "Make time for a hard topic, and end with a timed check.",
            &["Paper", "Topic to go over", "When the exam is", "When I study", "I’m ready when"],
            &["Check the date in the exam timetable.", "Choose a free hour and split it between practice and review.", "Try a new question, and plan another hour for any gaps."]),
    ]);
    m.records(0, 336.0, "What’s due", work, due);
    m.records(0, 252.0, "To read", sources, to_read);
    m.links(1, 296.0, "Pages to fill in", &pages);
    m.habits(1, 288.0, "Every day", &["Practise from memory", "Read for 20 minutes"]);
    m.timer(2, "Study", 25);
    m.countdown(2, "Next exam");
}

fn dev(m: &mut Maker) {
    let mut work = m.plan("Features and bugs", &[
        ("Type", Kind::Choice, &["Feature", "Bug"]),
        ("Status", Kind::Choice, &["To do", "Doing", "Done"]),
        ("What should happen", Kind::Text, &[]),
        ("What happens now", Kind::Text, &[]),
        ("Link", Kind::Link, &[]),
    ]);
    let next = work.view(m.ids, "Next up", Layout::List, Some(("Status", Op::IsNot, "Done")), "Status");
    let board = work.view(m.ids, "Board", Layout::Board, None, "");
    let status = work.field("Status");
    work.table.views.iter_mut().filter(|v| v.id == board).for_each(|v| v.by = Some(status));
    work.view(m.ids, "Everything", Layout::Table, None, "");
    let work = m.keep(work);
    let mut decisions = m.plan("Decisions", &[
        ("Decided on", Kind::Date, &[]),
        ("Why", Kind::Text, &[]),
        ("Look at it again when", Kind::Text, &[]),
    ]);
    let latest = decisions.view(m.ids, "Latest", Layout::List, None, "Decided on");
    decisions.table.views.iter_mut().flat_map(|v| &mut v.sort).for_each(|s| s.down = true);
    decisions.view(m.ids, "Everything", Layout::Table, None, "");
    let decisions = m.keep(decisions);
    let pages = m.cover("Dev Workspace", "Pages to fill in. Copy one for each feature, bug or change.", &[
        ("Feature brief", "Describe one change people will see, with an example that shows it works.",
            &["Who it is for", "What they want to do", "Example to try", "What should happen", "What should be refused", "Not part of this"],
            &["Describe what someone does and what they should see.", "Work out one right result by hand.", "Write down one wrong input, and what should stay as it was."]),
        ("Bug report", "Bring a report down to an example anyone can repeat.",
            &["What goes wrong", "Where to start", "Steps to repeat it", "What should happen", "What happens instead"],
            &["Leave out names and keep the smallest example.", "Repeat the steps and write down exactly what happens.", "Add a test, so that it doesn’t come back."]),
        ("Change review", "Check a change against what was asked, whoever or whatever wrote it.",
            &["What was asked", "Files it may touch", "What it changed", "How it was tested"],
            &["Compare the change with what was asked.", "Look for files that had no reason to change.", "Run it yourself before you accept it."]),
    ]);
    m.records(0, 336.0, "Next up", work, next);
    m.records(0, 252.0, "Decisions", decisions, latest);
    m.tasks(1, 356.0, "Before a release", &[
        "Write down what should work", "Run the tests", "Try it on a phone", "Try a wrong input", "Know how to go back",
    ]);
    m.links(1, 252.0, "Pages to fill in", &pages);
    m.timer(2, "Build", 50);
    m.countdown(2, "Release day");
}

fn client(m: &mut Maker) {
    let mut jobs = m.plan("Jobs", &[
        ("Client", Kind::Text, &[]),
        ("Status", Kind::Choice, &["Quote", "Working", "With the client", "Done"]),
        ("Due", Kind::Date, &[]),
        ("Price", Kind::Number, &[]),
    ]);
    let open = jobs.view(m.ids, "Open jobs", Layout::List, Some(("Status", Op::IsNot, "Done")), "Due");
    let waiting = jobs.view(m.ids, "With the client", Layout::List, Some(("Status", Op::Is, "With the client")), "Due");
    jobs.view(m.ids, "Board", Layout::Board, None, "Due");
    jobs.view(m.ids, "Everything", Layout::Table, None, "Due");
    let jobs = m.keep(jobs);
    let mut invoices = m.plan("Invoices", &[
        ("Client", Kind::Text, &[]),
        ("Amount", Kind::Number, &[]),
        ("Due", Kind::Date, &[]),
        ("Paid", Kind::Tick, &[]),
    ]);
    let unpaid = invoices.view(m.ids, "Not paid yet", Layout::List, Some(("Paid", Op::Unticked, "")), "Due");
    invoices.view(m.ids, "Everything", Layout::Table, None, "Due");
    let invoices = m.keep(invoices);
    let pages = m.cover("Client Studio", "Pages to fill in. Copy one for each job.", &[
        ("Project quote", "Turn a brief into a price, with clear limits on changes.",
            &["Client", "What they get", "Price", "Rounds of changes", "Not included", "Terms"],
            &["Check what they get, and by when, against the brief.", "Agree on the price and on how many changes are included.", "Keep the version you sent, and note when it was accepted."]),
        ("Approval log", "Note which version the client approved, and what still needs an answer.",
            &["Job", "Approved versions", "Waiting for an answer", "Change asked for"],
            &["List each version with its number.", "Note the answer beside the exact version it is about.", "Settle open changes before you make the final files."]),
        ("Extra work", "Price a new request apart from the job, before you start on it.",
            &["What was agreed", "What is asked now", "Extra time", "Extra price", "New date", "Client’s answer"],
            &["Compare the request with what was agreed.", "Work out the extra time, price and date.", "Wait for the client’s answer before you start."]),
    ]);
    m.records(0, 336.0, "Open jobs", jobs, open);
    m.records(0, 252.0, "With the client", jobs, waiting);
    m.records(1, 288.0, "Not paid yet", invoices, unpaid);
    m.goal(1, "Income this month", 5000, 100, "RM");
    m.timer(2, "Work", 50);
    m.links(2, 252.0, "Pages to fill in", &pages);
}

fn founder(m: &mut Maker) {
    let mut leads = m.plan("Leads", &[
        ("Company", Kind::Text, &[]),
        ("Stage", Kind::Choice, &["New", "Talking", "Trying it", "Closed"]),
        ("Follow up on", Kind::Date, &[]),
        ("What they asked for", Kind::Text, &[]),
        ("How it ended", Kind::Text, &[]),
    ]);
    let follow = leads.view(m.ids, "Follow up", Layout::List, Some(("Stage", Op::IsNot, "Closed")), "Follow up on");
    leads.view(m.ids, "Board", Layout::Board, None, "Follow up on");
    leads.view(m.ids, "Everything", Layout::Table, None, "");
    let leads = m.keep(leads);
    let mut posts = m.plan("Posts", &[
        ("Where", Kind::Choice, &["Instagram", "LinkedIn", "TikTok", "X", "Threads"]),
        ("Status", Kind::Choice, &["Idea", "Draft", "Ready", "Posted"]),
        ("Day", Kind::Date, &[]),
        ("Words", Kind::Text, &[]),
    ]);
    let coming = posts.view(m.ids, "Coming up", Layout::List, Some(("Status", Op::IsNot, "Posted")), "Day");
    posts.view(m.ids, "Calendar", Layout::Calendar, None, "");
    posts.view(m.ids, "Everything", Layout::Table, None, "Day");
    let posts = m.keep(posts);
    let pages = m.cover("Founder HQ", "Pages to fill in. Copy one for each campaign or conversation.", &[
        ("Campaign brief", "Choose one offer to test, and what would make it worth doing again.",
            &["Campaign", "Who it is for", "What they need", "Offer", "From and until", "Worth it if"],
            &["Start from what customers told you.", "Change one part of the offer at a time.", "Choose a day to look back."]),
        ("Customer conversation", "Keep what a customer said apart from what you think it means.",
            &["What I wanted to know", "What they said", "What I think it means", "What to test next"],
            &["Write down their own words.", "Count how often you hear the same thing.", "Choose one thing to test."]),
        ("Campaign costs", "Work out what each reply cost, then decide whether to go on.",
            &["Campaign", "What it cost", "How many replied", "Cost of each reply", "Decision"],
            &["Add up everything it cost.", "Count each person once.", "Divide, and decide."]),
    ]);
    m.records(0, 336.0, "Follow up", leads, follow);
    m.records(0, 252.0, "Coming up", posts, coming);
    m.goal(1, "First customers", 10, 1, "customers");
    m.habits(1, 288.0, "Every day", &["Talk to a customer", "Share what I’m building"]);
    m.countdown(2, "Launch day");
    m.links(2, 252.0, "Pages to fill in", &pages);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Record, read, words, write};

    fn board() -> Board {
        Board::new(Desk::default(), Ids::new(21))
    }

    #[test]
    fn every_pack_is_whole() {
        for pack in &PACKS {
            let desk = pack.make(&mut Ids::new(8));
            assert_eq!(read(&write(&desk)), Ok(desk.clone()), "{}: it comes back as it was saved", pack.name);
            assert!(desk.tables.iter().all(|t| t.records.is_empty()), "nothing is made up");
            let has_page = |address: &str| address.strip_prefix("#page/").and_then(Id::read).is_some_and(|id| desk.page(id).is_some());
            for item in &desk.items {
                assert!(!item.title().is_empty());
                match &item.what {
                    What::Records { table, view, .. } => {
                        let table = table.and_then(|t| desk.table(t)).expect("its database is in the pack");
                        let view = view.and_then(|v| table.view(v)).expect("and so is the view");
                        assert!(!view.name.is_empty() && view.filters.iter().all(|f| f.field != NAME), "{}", view.name);
                        // One that was just added, with no more than a name, is in the list it was added to.
                        let mut table = Table::clone(table);
                        let mut cells = table.fitting(view);
                        cells.insert(NAME, "New".into());
                        table.records.push(Rc::new(Record { id: Id(1), cells }));
                        assert_eq!(table.show(view, "").len(), 1, "{}: {}", pack.name, view.name);
                    }
                    What::Links { links, .. } => assert!(links.len() >= 3 && links.iter().all(|l| has_page(&l.address))),
                    _ => {}
                }
            }
            for table in &desk.tables {
                let mut same = Table::clone(table);
                same.tidy();
                assert_eq!(same, **table, "{}: nothing in it had to be mended", table.name);
                assert!(table.views.iter().all(|v| v.sort.iter().all(|s| s.field != NAME)), "{}: a field was misspelt", table.name);
            }
            for page in &desk.pages {
                assert!(words::links(&page.text).iter().all(|l| desk.page_called(l).is_some()), "{}", page.title);
            }
            // Nothing lies on anything else.
            for (n, a) in desk.items.iter().enumerate() {
                for b in &desk.items[n + 1..] {
                    let ([ax, ay, aw, ah], [bx, by, bw, bh]) = (a.rect(), b.rect());
                    assert!(ax + aw < bx || bx + bw < ax || ay + ah < by || by + bh < ay, "{}: {} and {}", pack.name, a.title(), b.title());
                }
            }
        }
    }

    #[test]
    fn a_pack_lands_beside_what_is_there_and_one_undo_takes_all_of_it_back() {
        let mut b = board();
        b.add(|id| Item::card(id, [0.0; 2]));
        b.update(b.desk().items[0].id, None, |i| i.set_title("Mine"));
        b.change(None, |desk, ids| {
            desk.pages.push(Rc::new(Page { title: "lecture notes".into(), text: "Mine too".into(), ..Page::new(ids.next(), None) }));
        });
        let before = b.desk().clone();
        let [x, y, w, h] = b.add_pack(&PACKS[0], [100.0, 60.0]);
        assert_eq!(b.desk().items[0], before.items[0]);
        assert_eq!(b.desk().pages[0], before.pages[0]);
        for item in &b.desk().items[1..] {
            let [ix, iy, iw, ih] = item.rect();
            assert!(ix >= x && iy >= y && ix + iw <= x + w + 1.0 && iy + ih <= y + h + 1.0);
            assert!(ix >= 240.0 || ix + iw <= 0.0 || iy >= 136.0 || iy + ih <= 0.0, "it covers the card");
        }
        // The page someone already has keeps its title, and the pack's own is still linked to.
        assert!(b.desk().page_called("Lecture notes").is_some_and(|p| p.text == "Mine too"));
        let cover = b.desk().page_called("Study Hub").unwrap();
        assert!(words::links(&cover.text).iter().any(|l| l == "Lecture notes 2"));
        b.undo();
        assert_eq!(b.desk(), &before);
        b.redo();
        b.add_pack(&PACKS[0], [100.0, 60.0]);
        let names: Vec<_> = b.desk().tables.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["Assignments", "Sources", "Assignments 2", "Sources 2"]);
        assert!(crate::merge::all_different(b.desk().pages.iter().map(|p| plain(&p.title))));
        assert!(crate::merge::all_different(b.desk().items.iter().map(|i| i.id)));
    }
}
