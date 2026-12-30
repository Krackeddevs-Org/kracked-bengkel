//! A board as text: what is saved on the device and what a downloaded copy holds.

use std::rc::Rc;

use serde::{Deserialize, Serialize};

use crate::{Desk, Id, Ids, Item, Page, Table, What, merge::all_different};

const FAMILY: &str = "kracked-bengkel.board/";
/// Raise the number when an older app could no longer read what this one writes.
const VERSION: u32 = 5;
/// A board alone, as the first version of the app wrote it and can still read it.
pub const FORMAT: &str = "kracked-bengkel.board/1";
/// With pages or databases, which that one would drop.
const WITH_PAGES: &str = "kracked-bengkel.board/2";
/// With widgets, which the first two can't read.
const WITH_WIDGETS: &str = "kracked-bengkel.board/3";
/// With something drawn or locked, which the first three can't read.
const WITH_DRAWINGS: &str = "kracked-bengkel.board/4";
/// With pictures or files, which the first four can't read.
const WITH_FILES: &str = "kracked-bengkel.board/5";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unreadable {
    /// Something else altogether.
    NotABoard,
    /// Written by a newer version of the app: never write over it.
    Newer,
    Damaged,
}

#[derive(Serialize)]
struct Written<'a> {
    format: &'a str,
    #[serde(skip_serializing_if = "<[Id]>::is_empty")]
    saves: &'a [Id],
    items: &'a [Rc<Item>],
    #[serde(skip_serializing_if = "<[Rc<Page>]>::is_empty")]
    pages: &'a [Rc<Page>],
    #[serde(skip_serializing_if = "<[Rc<Table>]>::is_empty")]
    tables: &'a [Rc<Table>],
}

#[derive(Deserialize)]
struct Head {
    format: String,
}

#[derive(Deserialize)]
struct Content {
    #[serde(default)]
    saves: Vec<Id>,
    items: Vec<Item>,
    #[serde(default)]
    pages: Vec<Page>,
    #[serde(default)]
    tables: Vec<Table>,
}

pub fn write(desk: &Desk) -> String {
    write_save(desk, &[])
}

pub fn read(text: &str) -> Result<Desk, Unreadable> {
    read_save(text).map(|(desk, _)| desk)
}

/// A board together with the names of the saves it grew from, the newest last.
pub(crate) fn write_save(desk: &Desk, saves: &[Id]) -> String {
    let format = if desk.items.iter().any(|i| matches!(i.what, What::File { .. })) {
        WITH_FILES
    } else if desk.items.iter().any(|i| i.locked || i.what.is_drawn()) {
        WITH_DRAWINGS
    } else if desk.items.iter().any(|i| i.what.is_widget()) {
        WITH_WIDGETS
    } else if desk.pages.is_empty() && desk.tables.is_empty() {
        FORMAT
    } else {
        WITH_PAGES
    };
    serde_json::to_string(&Written { format, saves, items: &desk.items, pages: &desk.pages, tables: &desk.tables })
        .expect("a board is made of text and plain numbers")
}

pub(crate) fn read_save(text: &str) -> Result<(Desk, Vec<Id>), Unreadable> {
    let head: Head = serde_json::from_str(text).map_err(|e| {
        // Cut off or scrambled, but it did begin as one of ours.
        if !e.is_data() && text.contains(FAMILY) { Unreadable::Damaged } else { Unreadable::NotABoard }
    })?;
    let version = head.format.strip_prefix(FAMILY).ok_or(Unreadable::NotABoard)?;
    match version.parse::<u32>() {
        Ok(v) if v > VERSION => return Err(Unreadable::Newer),
        Ok(1..=VERSION) => {}
        _ => return Err(Unreadable::Damaged),
    }
    let content: Content = serde_json::from_str(text).map_err(|_| Unreadable::Damaged)?;
    let (mut items, mut pages, mut tables) = (content.items, content.pages, content.tables);
    items.iter_mut().for_each(Item::tidy);
    name_once(items.iter_mut().map(|i| &mut i.id));
    for item in &mut items {
        name_once(item.line_ids().into_iter());
    }
    name_once(pages.iter_mut().map(|p| &mut p.id));
    name_once(tables.iter_mut().map(|t| &mut t.id));
    for table in &mut tables {
        name_once(table.records.iter_mut().map(|r| &mut Rc::make_mut(r).id));
        name_once(table.fields.iter_mut().map(|f| &mut f.id));
        name_once(table.views.iter_mut().map(|v| &mut v.id));
        table.tidy();
    }
    let mut desk = Desk {
        items: items.into_iter().map(Rc::new).collect(),
        pages: pages.into_iter().map(Rc::new).collect(),
        tables: tables.into_iter().map(Rc::new).collect(),
    };
    desk.tidy_pages();
    Ok((desk, content.saves))
}

/// A file edited by hand can hold one thing twice; both get to stay, under their own names.
fn name_once<'a>(ids: impl Iterator<Item = &'a mut Id>) {
    let mut ids: Vec<&mut Id> = ids.collect();
    if all_different(ids.iter().map(|id| **id)) {
        return;
    }
    let mut seen = std::collections::HashSet::new();
    for id in &mut ids {
        let mut more = Ids::new(id.0);
        while !seen.insert(**id) {
            **id = more.next();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Amount, Bend, Big, Day, End, Form, Ink, Run, Task, Tips};

    fn desk() -> Desk {
        let mut ids = Ids::new(5);
        let mut card = Item::card(ids.next(), [-12.0, 40.0]);
        card.set_title("Plan \"it\"\n");
        let mut list = Item::list(ids.next(), [300.0, 0.0]);
        list.tasks_mut().unwrap().push(Task { id: ids.next(), text: "Beli kopi ☕".into(), done: true });
        let mut note = Item::note(ids.next(), [0.0, 0.0]);
        note.set_text("Selamat datang\n\n你好");
        Desk { items: [card, list, note].map(Rc::new).into(), ..Desk::default() }
    }

    /// With pages and a database too.
    fn whole() -> Desk {
        let mut ids = Ids::new(6);
        let mut desk = desk();
        let page = Page { title: "Trip".into(), text: "# Trip\n- [ ] \"bag\"".into(), ..Page::new(ids.next(), None) };
        let inside = Page { title: "Food".into(), ..Page::new(ids.next(), Some(page.id)) };
        let mut table = Table::new(ids.next(), "Work", crate::Preset::Projects, &mut ids);
        let cells = [(crate::NAME, "Hall".to_string()), (table.fields[1].id, "Doing".into())].into();
        table.records.push(Rc::new(crate::Record { id: ids.next(), cells }));
        table.views[0].filters.push(crate::Filter { field: crate::NAME, op: crate::Op::AtMost, value: "x".into() });
        table.views[1].hidden.push(table.fields[2].id);
        table.tidy();
        desk.pages = [page, inside].map(Rc::new).into();
        desk.tables = vec![Rc::new(table)];
        desk
    }

    #[test]
    fn what_is_written_reads_back_the_same() {
        let text = write(&desk());
        assert!(text.starts_with("{\"format\":\"kracked-bengkel.board/1\""));
        assert_eq!(read(&text), Ok(desk()));
        assert_eq!(read(&write(&Desk::default())), Ok(Desk::default()));
        let text = write(&whole());
        assert!(text.starts_with("{\"format\":\"kracked-bengkel.board/2\""));
        assert_eq!(read(&text), Ok(whole()));
    }

    /// One of each widget, with everything it can hold.
    fn widgets() -> Desk {
        let mut ids = Ids::new(7);
        let mut desk = whole();
        let day = Day::read("2026-12-30").unwrap();
        let (table, view) = (desk.tables[0].id, desk.tables[0].views[1].id);
        let mut habits = Item::habits(ids.next(), [0.0, 900.0]);
        habits.add_line(ids.next(), "Read");
        habits.add_line(ids.next(), "Walk");
        if let What::Habits { habits, .. } = &mut habits.what {
            habits[0].days = [day, day.after(-1)].into();
        }
        let mut links = Item::links(ids.next(), [400.0, 900.0]);
        links.add_line(ids.next(), "krackeddevs.com");
        links.add_line(ids.next(), "#page/000000000000000a");
        let mut more = vec![
            Item::widget(ids.next(), [0.0; 2], What::Records { title: "Next".into(), table: Some(table), view: Some(view) }),
            Item::widget(ids.next(), [0.0; 2], What::Timer { title: "Study".into(), minutes: 50, run: Run::Until(1_798_600_000_123) }),
            Item::widget(ids.next(), [0.0; 2], What::Timer { title: String::new(), minutes: 25, run: Run::Left(61_000) }),
            Item::widget(ids.next(), [0.0; 2], What::Countdown { title: "Launch".into(), day: Some(day) }),
            Item::widget(ids.next(), [0.0; 2], What::Goal {
                title: "Income".into(), unit: "RM".into(), step: Amount::whole(100),
                now: Amount::read("1250.50").unwrap(), target: Amount::whole(5000),
            }),
            habits, links,
        ];
        more.extend([Item::records, Item::timer, Item::countdown, Item::goal, Item::habits, Item::links].map(|make| make(ids.next(), [0.0; 2])));
        desk.items.extend(more.into_iter().map(Rc::new));
        desk
    }

    #[test]
    fn a_board_with_widgets_says_so_and_reads_back_the_same() {
        let text = write(&widgets());
        assert!(text.starts_with("{\"format\":\"kracked-bengkel.board/3\""));
        assert_eq!(read(&text), Ok(widgets()));
        // Without its widgets an older app can have it again.
        let mut rest = widgets();
        rest.items.retain(|i| !i.what.is_widget());
        assert_eq!(write(&rest), write(&whole()));
    }

    /// One of everything that can be drawn.
    fn drawings() -> Desk {
        let mut ids = Ids::new(8);
        let mut desk = widgets();
        let mut words = Item::words(ids.next(), [0.0, 1400.0]);
        words.what = What::Words { text: "Plan \"A\"".into(), big: Big::Huge, ink: Ink::Violet };
        let shape = Item::drawn(ids.next(), [400.0, 1400.0], [160.0, 120.0], What::Shape { form: Form::Diamond, text: "Ready?".into(), ink: Ink::Amber });
        let mut arrow = Item::arrow(ids.next(), End::fixed(shape.id, [0.0; 2]), End::loose([900.0, 1300.0]));
        if let What::Arrow { text, bend, tips, .. } = &mut arrow.what {
            (*text, *bend, *tips) = ("yes".into(), Bend::Corner, Tips::Both);
        }
        let mut frame = Item::frame(ids.next(), [-40.0, 1300.0]);
        frame.set_title("First");
        frame.locked = true;
        let pen = Item::stroke(ids.next(), &[[0.0, 0.0], [10.0, 25.5], [30.0, -4.0]], 0.4, 3, false, Ink::Red).unwrap();
        let marker = Item::stroke(ids.next(), &[[5.0, 5.0]], 0.4, 18, true, Ink::Plain).unwrap();
        let mut all = vec![words, shape, arrow, frame, pen, marker];
        all.iter_mut().for_each(Item::tidy);
        desk.items.extend(all.into_iter().map(Rc::new));
        desk
    }

    #[test]
    fn a_board_with_drawings_says_so_and_reads_back_the_same() {
        let text = write(&drawings());
        assert!(text.starts_with("{\"format\":\"kracked-bengkel.board/4\""));
        assert_eq!(read(&text), Ok(drawings()));
        // Without them an older app can have it again.
        let mut rest = drawings();
        rest.items.retain(|i| !i.what.is_drawn());
        assert_eq!(write(&rest), write(&widgets()));
        Rc::make_mut(&mut rest.items[0]).locked = true;
        assert!(write(&rest).starts_with("{\"format\":\"kracked-bengkel.board/4\""));
    }

    /// The same for the first version with drawings: never change this text either.
    #[test]
    fn a_board_from_the_fourth_version_opens() {
        let text = r##"{"format":"kracked-bengkel.board/4","items":[
            {"id":"0000000000000001","at":[0,0],"size":[320,32],"words":{"text":"Plan","big":"large","ink":"blue"}},
            {"id":"0000000000000002","at":[0,100],"size":[160,120],"locked":true,"shape":{"form":"hexagon","text":"Go","ink":"pink"}},
            {"id":"0000000000000003","at":[0,0],"size":[1,1],"arrow":{"from":{"on":"0000000000000002","at":[80,160]},"to":{"at":[400,160]},"bend":"straight","tips":"both"}},
            {"id":"0000000000000004","at":[-40,-40],"size":[880,495],"frame":{"title":"First"}},
            {"id":"0000000000000005","at":[10,20],"size":[20,10],"stroke":{"line":[0,0,100,50,3],"natural":[10,5],"wide":3,"marker":true,"ink":"green"}},
            {"id":"0000000000000006","at":[10,20],"size":[1,1],"stroke":{"line":[],"natural":[0,0],"wide":0}}]}"##;
        let desk = read(text).unwrap();
        let what: Vec<&What> = desk.items.iter().map(|i| &i.what).collect();
        assert!(matches!(what[0], What::Words { big: Big::Large, ink: Ink::Blue, .. }));
        assert!(matches!(what[1], What::Shape { form: Form::Hexagon, ink: Ink::Pink, .. } if desk.items[1].locked && !desk.items[0].locked));
        assert_eq!(desk.arrow(&desk.items[2]).unwrap(), [[166.0, 160.0], [400.0, 160.0]]);
        assert_eq!((desk.items[3].title(), desk.frames().len()), ("First", 1));
        assert_eq!(desk.items[4].drawn_line(), [[10.0, 20.0], [30.0, 30.0]]);
        // Made by hand, and with nothing in it.
        assert!(desk.items[5].drawn_line().is_empty());
        assert!(desk.bounds().unwrap().iter().all(|v| v.is_finite()));
    }

    #[test]
    fn a_board_with_files_says_so_and_reads_back_the_same() {
        let mut desk = drawings();
        let mut ids = Ids::new(77);
        let name = |n: &str| n.repeat(32).parse().unwrap();
        desk.items.push(Rc::new(Item::file(ids.next(), [5.0, 5.0], name("0b"), "Kedai.webp", 412_000, Some([2560, 1440]))));
        desk.items.push(Rc::new(Item::file(ids.next(), [5.0, 500.0], name("c4"), "Budget.xlsx", 88_123, None)));
        let text = write(&desk);
        assert!(text.starts_with("{\"format\":\"kracked-bengkel.board/5\""));
        assert_eq!(read(&text), Ok(desk));
    }

    /// The same for the first version with files: never change this text either.
    #[test]
    fn a_board_from_the_fifth_version_opens() {
        let text = r##"{"format":"kracked-bengkel.board/5","items":[
            {"id":"0000000000000001","at":[0,0],"size":[480,270],"file":{"file":"NAME","name":"Kedai","ending":"webp","bytes":412000,"natural":[2560,1440]}},
            {"id":"0000000000000002","at":[0,300],"size":[280,84],"file":{"file":"NAME","name":"Budget","ending":"xlsx","bytes":88123}}]}"##;
        let text = text.replace("NAME", &"0f".repeat(32));
        let desk = read(&text).unwrap();
        assert!(matches!(&desk.items[0].what, What::File { natural: Some([2560, 1440]), bytes: 412_000, .. }));
        assert_eq!(desk.items[1].file_name().unwrap(), "Budget.xlsx");
        assert_eq!(desk.files().len(), 1);
        // A name that could lead somewhere else is no file's.
        assert_eq!(read(&text.replace(&"0f".repeat(32), "../../other/member")), Err(Unreadable::Damaged));
    }

    /// The same for the first version with widgets: never change this text either.
    #[test]
    fn a_board_from_the_third_version_opens() {
        let text = r##"{"format":"kracked-bengkel.board/3","items":[
            {"id":"0000000000000001","at":[0,0],"size":[340,336],"records":{"title":"Next","table":"000000000000000c","view":"0000000000000030"}},
            {"id":"0000000000000002","at":[0,0],"size":[260,252],"timer":{"title":"Study","minutes":50,"run":{"until":1798600000123}}},
            {"id":"0000000000000003","at":[0,0],"size":[260,252],"timer":{"title":"","minutes":25,"run":{"left":61000}}},
            {"id":"0000000000000004","at":[0,0],"size":[260,252],"timer":{"title":"","minutes":25}},
            {"id":"0000000000000005","at":[0,0],"size":[260,176],"countdown":{"title":"Launch","day":"2027-01-23"}},
            {"id":"0000000000000006","at":[0,0],"size":[260,176],"countdown":{"title":""}},
            {"id":"0000000000000007","at":[0,0],"size":[340,204],"goal":{"title":"Income","now":"1250.5","target":"5000","step":"100","unit":"RM"}},
            {"id":"0000000000000008","at":[0,0],"size":[340,288],"habits":{"title":"Every day","habits":[
                {"id":"0000000000000009","name":"Read","days":["2026-12-29","2026-12-30"]}]}},
            {"id":"000000000000000a","at":[0,0],"size":[340,288],"links":{"title":"Links","links":[
                {"id":"000000000000000b","name":"KD","address":"krackeddevs.com"},{"id":"000000000000000d","name":"","address":"#page/000000000000000e"}]}}],
          "tables":[{"id":"000000000000000c","name":"Work","fields":[{"id":"0000000000000000","name":"Name","kind":"name"}],
            "records":[],"views":[{"id":"0000000000000030","name":"All","layout":"table"}]}]}"##;
        let desk = read(text).unwrap();
        let what: Vec<&What> = desk.items.iter().map(|i| &i.what).collect();
        assert!(matches!(what[0], What::Records { table: Some(t), view: Some(v), .. } if desk.table(*t).unwrap().view(*v).is_some()));
        assert!(matches!(what[1], What::Timer { minutes: 50, run: Run::Until(1_798_600_000_123), .. }));
        assert!(matches!(what[2], What::Timer { run: Run::Left(61_000), .. }));
        assert!(matches!(what[3], What::Timer { run: Run::Still, .. }));
        assert!(matches!(what[4], What::Countdown { day: Some(d), .. } if d.write() == "2027-01-23"));
        assert!(matches!(what[5], What::Countdown { day: None, .. }));
        assert!(matches!(what[6], What::Goal { now, unit, .. } if now.to_string() == "1250.5" && unit == "RM"));
        assert!(matches!(what[7], What::Habits { habits, .. } if habits[0].days.len() == 2));
        assert!(matches!(what[8], What::Links { links, .. } if links[0].shown() == "KD" && links[1].is_own()));
    }

    /// The same for the first version with pages and databases: never change this text either.
    #[test]
    fn a_board_from_the_second_version_opens() {
        let text = r#"{"format":"kracked-bengkel.board/2","items":[],"pages":[
            {"id":"000000000000000a","title":"Trip","text":"See [[Food]]"},
            {"id":"000000000000000b","title":"Food","text":"","within":"000000000000000a"}],
          "tables":[{"id":"000000000000000c","name":"Work","fields":[
            {"id":"0000000000000000","name":"Name","kind":"name"},
            {"id":"000000000000000d","name":"Status","kind":"choice","options":["To do","Done"]},
            {"id":"000000000000000e","name":"Due","kind":"date"},{"id":"000000000000000f","name":"Cost","kind":"number"},
            {"id":"0000000000000010","name":"Paid","kind":"tick"},{"id":"0000000000000011","name":"Site","kind":"link"},
            {"id":"0000000000000012","name":"More","kind":"text"}],
          "records":[{"id":"0000000000000020","cells":{"0000000000000000":"Hall","000000000000000d":"Done","0000000000000010":"true"}}],
          "views":[{"id":"0000000000000030","name":"All","layout":"table"},
            {"id":"0000000000000031","name":"Open","layout":"board","any":true,"by":"000000000000000d","hidden":["000000000000000f"],
             "filters":[{"field":"000000000000000d","op":"isnot","value":"Done"},{"field":"000000000000000e","op":"atmost","value":"2026-12-30"}],
             "sort":[{"field":"000000000000000e","down":true},{"field":"0000000000000000"}]}]}]}"#;
        let desk = read(text).unwrap();
        assert_eq!(desk.tree()[1].0, 1);
        let (table, open) = (&desk.tables[0], &desk.tables[0].views[1]);
        assert_eq!((table.fields.len(), table.records[0].name(), open.layout), (7, "Hall", crate::Layout::Board));
        assert_eq!((open.filters.len(), open.sort.len(), open.hidden.len(), open.any), (2, 2, 1, true));
        assert_eq!((open.by, table.show(open, "").len()), (Some(table.fields[1].id), 0));
    }

    /// Boards people saved with the first version have to open for good: never change this text.
    #[test]
    fn a_board_from_the_first_version_opens() {
        let text = r#"{"format":"kracked-bengkel.board/1","items":[
            {"id":"000000000000000a","at":[10.0,-20.0],"size":[240.0,136.0],"card":{"title":"Plan","text":"Soon","label":"Idea"}},
            {"id":"000000000000000b","at":[300,0],"size":[340,336],"note":{"title":"","text":"Hello"}},
            {"id":"000000000000000c","at":[700,0],"size":[340,336],"list":{"title":"This week","tasks":[
                {"id":"000000000000000d","text":"Book the hall","done":true},{"id":"000000000000000e","text":"Food"}]}}]}"#;
        let desk = read(text).unwrap();
        assert_eq!(desk.items.len(), 3);
        assert_eq!(desk.items[0].title(), "Plan");
        assert_eq!(desk.items[1].text(), Some("Hello"));
        let tasks = desk.items[2].tasks();
        assert_eq!((tasks[0].done, tasks[1].done), (true, false));
    }

    #[test]
    fn anything_else_is_told_apart() {
        let text = write(&desk());
        assert_eq!(read(""), Err(Unreadable::NotABoard));
        assert_eq!(read("hello"), Err(Unreadable::NotABoard));
        assert_eq!(read(r#"{"format":"bengkel.workspace/4","pages":{}}"#), Err(Unreadable::NotABoard));
        assert_eq!(read(&text.replace("board/1", "board/6")), Err(Unreadable::Newer));
        assert_eq!(read(&text.replace("board/1", "board/x")), Err(Unreadable::Damaged));
        assert_eq!(read(&text.replace("\"items\"", "\"itemz\"")), Err(Unreadable::Damaged));
        for cut in (1..text.len()).filter(|i| text.is_char_boundary(*i)) {
            assert!(read(&text[..cut]).is_err(), "{cut}");
        }
        assert_eq!(read(&text[..text.len() / 2]), Err(Unreadable::Damaged));
    }

    #[test]
    fn the_same_name_twice_becomes_two_names() {
        let mut twice = desk();
        twice.items.push(twice.items[0].clone());
        let back = read(&write(&twice)).unwrap();
        assert_eq!(back.items.len(), 4);
        assert!(all_different(back.items.iter().map(|i| i.id)));
    }
}
