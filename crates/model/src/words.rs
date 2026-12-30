//! The Markdown that pages are written in: headings, lists, tasks, quotes, code, **bold**, *italic*,
//! ~~struck~~, `code`, links to the web and [[links to pages]]. One reading of the text gives what a
//! page shows, the links between pages and the lines of the graph, so these can't disagree.

use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Text,
    /// 1 is the largest.
    Heading(u8),
    Bullet,
    Number(u32),
    Task(bool),
    Quote,
    Code,
    Rule,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Look {
    Bold,
    Italic,
    Struck,
    Code,
    /// The title of a page.
    Page(String),
    /// A safe address: see [`web`].
    Web(String),
}

/// Bytes `from..to` of a block's text look different.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Mark {
    pub from: usize,
    pub to: usize,
    pub look: Look,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Block {
    pub kind: Kind,
    /// The first line of the text it comes from, counted from 0.
    pub line: usize,
    /// How far a list item is moved in.
    pub depth: u8,
    pub text: String,
    pub marks: Vec<Mark>,
}

/// A link to a page: where its title stands in the text.
struct Named {
    title: Range<usize>,
}

/// What a page shows, from top to bottom.
pub fn blocks(source: &str) -> Vec<Block> {
    read(source).0
}

/// The titles of the pages it links to.
pub fn links(source: &str) -> Vec<String> {
    if !source.contains("[[") {
        return Vec::new();
    }
    read(source).1.into_iter().map(|n| source[n.title].trim().to_string()).collect()
}

/// The same text with links to `old` (compared as [`crate::page::plain`] does) leading to `new`.
pub(crate) fn rename(source: &str, old: &str, new: &str) -> Option<String> {
    if !source.contains("[[") {
        return None;
    }
    let (mut out, mut at) = (String::new(), 0);
    for link in read(source).1 {
        if crate::page::plain(&source[link.title.clone()]) == old {
            out.push_str(&source[at..link.title.start]);
            out.push_str(new);
            at = link.title.end;
        }
    }
    (at > 0).then(|| out + &source[at..])
}

/// The same text with the task on this line ticked, or no longer.
pub fn tick(source: &str, line: usize) -> Option<String> {
    let start: usize = source.split_inclusive('\n').take(line).map(str::len).sum();
    let words = source.get(start..)?.lines().next()?;
    let (_, rest) = item(words)?;
    let done = task(rest)?.0;
    let mark = start + words.len() - rest.len() + 1;
    Some(format!("{}{}{}", &source[..mark], if done { " " } else { "x" }, &source[mark + 1..]))
}

/// An address that is safe to open: a page of the web, and nothing that runs in ours.
pub fn web(address: &str) -> Option<String> {
    let address = address.trim();
    if address.is_empty() || address.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let lower = address.to_ascii_lowercase();
    let (whole, host) = match lower.split_once("://") {
        Some(("http" | "https", host)) => (address.to_string(), host.to_string()),
        Some(_) => return None,
        None => (format!("https://{address}"), lower),
    };
    let host = host.split(['/', '?', '#']).next()?;
    let named = host.contains('.') || host.starts_with("localhost");
    // `mailto:`, `javascript:` and the like have a colon, but no port after it.
    let port = host.rsplit_once(':').is_none_or(|(_, port)| !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()));
    (named && port && !host.starts_with('.') && !host.contains('@')).then_some(whole)
}

fn indent(line: &str) -> usize {
    line.chars().take_while(|c| c.is_whitespace()).map(|c| if c == '\t' { 4 } else { 1 }).sum()
}

/// A list item: its number, if it has one, and the rest of the line.
fn item(line: &str) -> Option<(Option<u32>, &str)> {
    let line = line.trim_start();
    if let Some(rest) = line.strip_prefix(['-', '+', '*']) {
        return rest.starts_with([' ', '\t']).then(|| (None, rest.trim_start()));
    }
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    let rest = line[digits..].strip_prefix(['.', ')'])?;
    if !(1..=9).contains(&digits) || !rest.starts_with([' ', '\t']) {
        return None;
    }
    Some((line[..digits].parse().ok(), rest.trim_start()))
}

/// `[ ] ` or `[x] `, and the rest.
fn task(rest: &str) -> Option<(bool, &str)> {
    let done = match rest.as_bytes() {
        [b'[', b' ', b']', ..] => false,
        [b'[', b'x' | b'X', b']', ..] => true,
        _ => return None,
    };
    let after = &rest[3..];
    (after.is_empty() || after.starts_with([' ', '\t'])).then(|| (done, after.trim_start()))
}

fn heading(line: &str) -> Option<(u8, &str)> {
    let level = line.bytes().take_while(|b| *b == b'#').count();
    let rest = &line[level..];
    ((1..=6).contains(&level) && rest.starts_with([' ', '\t'])).then(|| (level as u8, rest.trim()))
}

fn is_rule(line: &str) -> bool {
    let line = line.trim();
    line.len() >= 3 && ['-', '_', '*'].iter().any(|c| line.chars().all(|l| l == *c))
}

/// The marks around code, and what kind it is.
fn fence(line: &str) -> Option<(&str, &str)> {
    let line = line.trim();
    let first = line.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let long = line.chars().take_while(|c| *c == first).count();
    // Three marks can also stand around code within one line.
    (long >= 3 && !(first == '`' && line[long..].contains('`'))).then(|| line.split_at(long))
}

fn read(source: &str) -> (Vec<Block>, Vec<Named>) {
    let mut all: Vec<Block> = Vec::new();
    let mut named = Vec::new();
    let mut code: Option<&str> = None;
    // Whether the last block goes on with the next line.
    let mut open = false;
    let mut start = 0;
    for (n, whole) in source.split_inclusive('\n').enumerate() {
        let line = whole.trim_end_matches(['\n', '\r']);
        let at = start;
        start += whole.len();
        let block = |kind, depth, text: String, marks| Block { kind, line: n, depth, text, marks };
        if let Some(marks) = code {
            if fence(line).is_some_and(|(m, rest)| m.starts_with(marks) && rest.trim().is_empty()) {
                code = None;
            } else if let Some(last) = all.last_mut() {
                if last.line + 1 < n {
                    last.text.push('\n');
                }
                last.text.push_str(line);
            }
            continue;
        }
        let words = line.trim_start();
        let shallow = indent(line) < 4;
        let mut inline = |rest: &str| inline(rest, at + line.len() - rest.len(), &mut named);
        let was_open = std::mem::take(&mut open);
        if words.is_empty() {
        } else if let Some((marks, _)) = fence(line).filter(|_| shallow) {
            code = Some(marks);
            all.push(block(Kind::Code, 0, String::new(), Vec::new()));
        } else if let Some((level, rest)) = heading(words).filter(|_| shallow) {
            let (text, marks) = inline(rest);
            all.push(block(Kind::Heading(level), 0, text, marks));
        } else if is_rule(line) {
            all.push(block(Kind::Rule, 0, String::new(), Vec::new()));
        } else if let Some((number, rest)) = item(line) {
            let depth = (indent(line) / 2).min(6) as u8;
            let (kind, rest) = match (task(rest), number) {
                (Some((done, rest)), _) => (Kind::Task(done), rest),
                (None, Some(number)) => (Kind::Number(number), rest),
                (None, None) => (Kind::Bullet, rest),
            };
            let (text, marks) = inline(rest);
            all.push(block(kind, depth, text, marks));
        } else {
            let (kind, rest) = match words.strip_prefix('>').filter(|_| shallow) {
                Some(rest) => (Kind::Quote, rest.strip_prefix(' ').unwrap_or(rest)),
                None => (Kind::Text, words),
            };
            let (text, marks) = inline(rest);
            open = true;
            match all.last_mut().filter(|last| was_open && last.kind == kind) {
                Some(last) => {
                    last.text.push('\n');
                    let by = last.text.len();
                    last.text.push_str(&text);
                    last.marks.extend(marks.into_iter().map(|m| Mark { from: m.from + by, to: m.to + by, look: m.look }));
                }
                None => all.push(block(kind, 0, text, marks)),
            }
        }
    }
    (all, named)
}

/// One line without its marks, and what they mean. `at` is where the line stands in the whole text.
fn inline(line: &str, at: usize, named: &mut Vec<Named>) -> (String, Vec<Mark>) {
    const PAIRS: [(&str, Look); 5] = [
        ("**", Look::Bold), ("__", Look::Bold), ("~~", Look::Struck), ("*", Look::Italic), ("_", Look::Italic),
    ];
    let mut out = String::with_capacity(line.len());
    let mut marks: Vec<Mark> = Vec::new();
    // Marks that opened: which kind, and where in `out` it stands, for as long as it has no other half.
    let mut waiting: Vec<(&str, usize)> = Vec::new();
    let space = |c: Option<char>| c.is_none_or(char::is_whitespace);
    let mut i = 0;
    while let Some(c) = line[i..].chars().next() {
        let rest = &line[i..];
        let before = line[..i].chars().next_back();
        if c == '\\' && rest[1..].starts_with(|c: char| c.is_ascii_punctuation()) {
            out.push_str(&rest[1..2]);
            i += 2;
        } else if c == '`' {
            let long = rest.bytes().take_while(|b| *b == b'`').count();
            let (ticks, after) = rest.split_at(long);
            if let Some(end) = after.find(ticks) {
                let from = out.len();
                out.push_str(&after[..end]);
                marks.push(Mark { from, to: out.len(), look: Look::Code });
                i += 2 * long + end;
            } else {
                out.push_str(ticks);
                i += long;
            }
        } else if let Some((inner, long)) = rest.strip_prefix("[[").and_then(|r| {
            let end = r.find("]]")?;
            (!r[..end].contains('[')).then(|| (&r[..end], end + 4))
        }) {
            // Pictures and other pages shown inside this one stay as they are written.
            let whole = before == Some('!');
            let (path, label) = inner.split_once('|').unwrap_or((inner, ""));
            let title = path.split('#').next().unwrap_or_default();
            if whole || title.trim().is_empty() {
                out.push_str(&rest[..long]);
            } else {
                let from = out.len();
                out.push_str(Some(label.trim()).filter(|l| !l.is_empty()).unwrap_or(path.trim()));
                marks.push(Mark { from, to: out.len(), look: Look::Page(title.trim().into()) });
                named.push(Named { title: at + i + 2..at + i + 2 + title.len() });
            }
            i += long;
        } else if let Some((label, address, long)) = rest.strip_prefix('[').and_then(|r| {
            let (label, after) = r.split_once(']')?;
            let (address, _) = after.strip_prefix('(')?.split_once(')')?;
            Some((label, address, label.len() + address.len() + 4))
        }) {
            let picture = before == Some('!');
            match web(address).filter(|_| !picture && !label.is_empty() && address.contains("://")) {
                Some(address) => {
                    let from = out.len();
                    out.push_str(label);
                    marks.push(Mark { from, to: out.len(), look: Look::Web(address) });
                }
                None => out.push_str(&rest[..long]),
            }
            i += long;
        } else if let Some(long) = bare_address(line, i) {
            let from = out.len();
            out.push_str(&rest[..long]);
            if let Some(address) = web(&rest[..long]) {
                marks.push(Mark { from, to: out.len(), look: Look::Web(address) });
            }
            i += long;
        } else if let Some((pair, look)) = PAIRS.iter()
            // Of `***` the last one that opened closes first.
            .find(|(p, _)| rest.starts_with(p) && !space(before) && waiting.last().is_some_and(|(last, _)| last == p))
            .or_else(|| PAIRS.iter().find(|(p, _)| rest.starts_with(p)))
        {
            let letter = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
            let after = rest[pair.len()..].chars().next();
            let inside_word = pair.starts_with('_') && letter(before) && letter(after);
            let open = waiting.iter().rposition(|(p, _)| p == pair);
            if let Some(k) = open.filter(|&k| !inside_word && !space(before) && waiting[k].1 < out.len()) {
                // Whatever opened in between never found its other half: its marks are just letters.
                let (_, from) = waiting[k];
                waiting.truncate(k);
                out.replace_range(from..from + pair.len(), "");
                for m in marks.iter_mut().filter(|m| m.from > from) {
                    m.from -= pair.len();
                    m.to -= pair.len();
                }
                marks.push(Mark { from, to: out.len(), look: look.clone() });
            } else {
                if !inside_word && !space(after) {
                    waiting.push((pair, out.len()));
                }
                out.push_str(pair);
            }
            i += pair.len();
        } else {
            out.push(c);
            i += c.len_utf8();
        }
    }
    marks.retain(|m| m.from < m.to);
    marks.sort_by_key(|m| (m.from, m.to));
    (out, marks)
}

/// An address written out in the text, without the full stop or bracket after it.
fn bare_address(line: &str, i: usize) -> Option<usize> {
    let rest = &line[i..];
    let begins = rest.starts_with("https://") || rest.starts_with("http://");
    if !begins || line[..i].ends_with(char::is_alphanumeric) {
        return None;
    }
    let long = rest.find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"')).unwrap_or(rest.len());
    let mut address = &rest[..long];
    while let Some(c) = address.chars().next_back() {
        let extra = matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | '\'' | '*' | '_' | ']')
            || c == ')' && address.matches('(').count() < address.matches(')').count();
        if !extra {
            break;
        }
        address = &address[..address.len() - c.len_utf8()];
    }
    Some(address.len())
}

// ---- While it is being written ----------------------------------------------------------------

/// What stands out in the text itself while someone writes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dress {
    Heading,
    /// The signs in front of a heading or a list item.
    Sign,
    /// The title in a link to a page.
    Link,
}

pub fn dress(source: &str) -> Vec<(Range<usize>, Dress)> {
    let (blocks, links) = read(source);
    let mut at = 0;
    let lines: Vec<(usize, &str)> = source.split_inclusive('\n')
        .map(|line| {
            at += line.len();
            (at - line.len(), line.trim_end_matches(['\n', '\r']))
        })
        .collect();
    let mut all: Vec<(Range<usize>, Dress)> = links.into_iter().map(|l| (l.title, Dress::Link)).collect();
    for block in &blocks {
        let Some((start, line)) = lines.get(block.line) else { continue };
        let end = start + line.len();
        let rest = match block.kind {
            Kind::Heading(_) => heading(line.trim_start()).map(|(_, rest)| rest.len()),
            Kind::Bullet | Kind::Number(_) => item(line).map(|(_, rest)| rest.len()),
            Kind::Task(_) => item(line).and_then(|(_, rest)| task(rest)).map(|(_, rest)| rest.len()),
            _ => None,
        };
        let Some(rest) = rest else { continue };
        all.push((*start..line.trim_end().len() + start - rest.min(line.trim_end().len()), Dress::Sign));
        if matches!(block.kind, Kind::Heading(_)) {
            all.push((*start..end, Dress::Heading));
        }
    }
    all.retain(|(r, _)| r.start < r.end);
    all.sort_by_key(|(r, _)| (r.start, r.end));
    all
}

/// The buttons under the text, for those who don't know the signs by heart, or have to look for them
/// on a phone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Put {
    Heading,
    Bold,
    Italic,
    Bullet,
    Task,
    Link,
}

/// The text after a button was pressed with `from..to` selected, and what is selected then. Pressed
/// again it takes back what it did.
pub fn put(what: Put, source: &str, from: usize, to: usize) -> (String, usize, usize) {
    match what {
        Put::Bold => around(source, from, to, "**", "**"),
        Put::Italic => around(source, from, to, "*", "*"),
        Put::Link => around(source, from, to, "[[", "]]"),
        Put::Heading | Put::Bullet | Put::Task => {
            let start = source[..from].rfind('\n').map_or(0, |i| i + 1);
            // A selection that ends right behind a line doesn't mean the next one too.
            let last = if to > from && source[..to].ends_with('\n') { to - 1 } else { to };
            let end = source[last..].find('\n').map_or(source.len(), |i| last + i);
            let lines: Vec<&str> = source[start..end].split('\n').collect();
            let is = |line: &str| match what {
                Put::Heading => heading(line.trim_start()).is_some(),
                Put::Task => item(line).is_some_and(|(_, rest)| task(rest).is_some()),
                _ => item(line).is_some_and(|(number, rest)| number.is_none() && task(rest).is_none()),
            };
            let several = lines.len() > 1;
            let all = lines.iter().all(|l| is(l) || several && l.trim().is_empty());
            let sign = match what {
                Put::Heading => "# ",
                Put::Task => "- [ ] ",
                _ => "- ",
            };
            let changed: Vec<String> = lines.iter()
                .map(|line| {
                    if several && line.trim().is_empty() {
                        return line.to_string();
                    }
                    let (space, words) = line.split_at(line.len() - line.trim_start().len());
                    let bare = match (heading(words), item(words)) {
                        (Some((_, rest)), _) => rest,
                        (None, Some((_, rest))) => task(rest).map_or(rest, |(_, rest)| rest),
                        _ if words.bytes().all(|b| b == b'#') => "",
                        _ => words,
                    };
                    format!("{space}{}{bare}", if all { "" } else { sign })
                })
                .collect();
            let words = changed.join("\n");
            let out = format!("{}{words}{}", &source[..start], &source[end..]);
            if several {
                return (out, start, start + words.len());
            }
            // The caret stays in front of the same letter.
            let behind = (end - from.min(end)).min(words.len() - (words.len() - words.trim_start().len()));
            let caret = start + words.len() - behind;
            (out, caret, caret)
        }
    }
}

fn around(source: &str, from: usize, to: usize, open: &str, close: &str) -> (String, usize, usize) {
    let words = &source[from..to];
    let (before, after) = (&source[..from], &source[to..]);
    let one = open.len() == 1;
    // `*` is not one half of `**`.
    let there = |text: &str, sign: &str, end: bool| {
        let long = if end {
            text.len() - text.trim_end_matches(&sign[..1]).len()
        } else {
            text.len() - text.trim_start_matches(&sign[..1]).len()
        };
        if one { long % 2 == 1 } else { long >= 2 }
    };
    if there(before, open, true) && there(after, close, false) {
        let out = format!("{}{words}{}", &before[..before.len() - open.len()], &after[close.len()..]);
        return (out, from - open.len(), to - open.len());
    }
    // Signs around spaces mean nothing, so those stay outside.
    let inner = words.trim();
    let start = from + words.len() - words.trim_start().len();
    let start = if inner.is_empty() { from } else { start };
    let inner = if inner.is_empty() { words } else { inner };
    let end = start + inner.len();
    let out = format!("{}{open}{inner}{close}{}", &source[..start], &source[end..]);
    (out, start + open.len(), end + open.len())
}

/// Enter was just pressed, and `caret` stands behind the new line. What to put in the place of a part of
/// the text: a list goes on by itself, and ends with an empty item.
pub fn after_enter(source: &str, caret: usize) -> Option<(Range<usize>, String)> {
    let before = source.get(..caret)?.strip_suffix('\n')?;
    let start = before.rfind('\n').map_or(0, |i| i + 1);
    let line = &before[start..];
    let (number, rest) = item(line)?;
    let (is_task, rest) = task(rest).map_or((false, rest), |(_, rest)| (true, rest));
    if rest.trim().is_empty() {
        return Some((start..caret, String::new()));
    }
    let words = line.trim_start();
    let space = &line[..line.len() - words.len()];
    let sign = match number {
        Some(n) => {
            let digits = words.bytes().take_while(u8::is_ascii_digit).count();
            format!("{}{}", n + 1, &words[digits..=digits])
        }
        None => words[..1].to_string(),
    };
    Some((caret..caret, format!("{space}{sign} {}", if is_task { "[ ] " } else { "" })))
}

/// The start of a page's title being typed in front of the caret, as in `see [[Mee`.
pub fn link_at(source: &str, caret: usize) -> Option<Range<usize>> {
    let before = source.get(..caret)?;
    let line = before.rfind('\n').map_or(0, |i| i + 1);
    let from = line + before[line..].rfind("[[")? + 2;
    (!before[from..].contains(['[', ']', '|', '#'])).then_some(from..caret)
}

/// Puts a whole title where [`link_at`] found the start of one. Also where the caret goes: behind it.
pub fn complete(source: &str, typed: Range<usize>, title: &str) -> (String, usize) {
    let rest = &source[typed.end..];
    let rest = rest.strip_prefix("]]").unwrap_or(rest);
    let head = format!("{}{title}]]", &source[..typed.start]);
    let caret = head.len();
    (head + rest, caret)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `**bold**` as `bold:bold`, so a whole line can be compared at once.
    fn line(source: &str) -> (String, Vec<String>) {
        let mut all = blocks(source);
        assert_eq!(all.len(), 1, "{all:?}");
        let b = all.remove(0);
        let marks = b.marks.iter().map(|m| {
            let look = match &m.look {
                Look::Page(p) => format!("page {p}"),
                Look::Web(a) => format!("web {a}"),
                other => format!("{other:?}").to_lowercase(),
            };
            format!("{}: {look}", &b.text[m.from..m.to])
        });
        (b.text.clone(), marks.collect())
    }

    #[test]
    fn a_page_is_read_block_by_block() {
        let page = "# Plan\r\n\r\nFirst line\nsecond line\n\n- one\n  - two\n3. three\n- [ ] open\n* [x] done\n> said\n> twice\n---\n```rust\nlet a = 1;\n\n# not a heading\n```\nafter";
        let all: Vec<_> = blocks(page).into_iter().map(|b| (b.kind, b.line, b.depth, b.text)).collect();
        let t = |k, line, depth, words: &str| (k, line, depth, words.to_string());
        assert_eq!(all, [
            t(Kind::Heading(1), 0, 0, "Plan"),
            t(Kind::Text, 2, 0, "First line\nsecond line"),
            t(Kind::Bullet, 5, 0, "one"),
            t(Kind::Bullet, 6, 1, "two"),
            t(Kind::Number(3), 7, 0, "three"),
            t(Kind::Task(false), 8, 0, "open"),
            t(Kind::Task(true), 9, 0, "done"),
            t(Kind::Quote, 10, 0, "said\ntwice"),
            t(Kind::Rule, 12, 0, ""),
            t(Kind::Code, 13, 0, "let a = 1;\n\n# not a heading"),
            t(Kind::Text, 18, 0, "after"),
        ]);
    }

    #[test]
    fn words_get_their_look() {
        let s = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(line("a **b** and *c* and ~~d~~"), ("a b and c and d".into(), s(&["b: bold", "c: italic", "d: struck"])));
        assert_eq!(line("**one *two* three**"), ("one two three".into(), s(&["one two three: bold", "two: italic"])));
        assert_eq!(line("`a **b**` c"), ("a **b** c".into(), s(&["a **b**: code"])));
        assert_eq!(line("snake_case_name and 2 * 3 * 4"), ("snake_case_name and 2 * 3 * 4".into(), s(&[])));
        assert_eq!(line("lonely ** and \\*kept\\*"), ("lonely ** and *kept*".into(), s(&[])));
        assert_eq!(line("*a **b*"), ("a **b".into(), s(&["a **b: italic"])));
        assert_eq!(line("***both***"), ("both".into(), s(&["both: italic", "both: bold"])));
        assert_eq!(line("Beli **kopi ☕** 你好"), ("Beli kopi ☕ 你好".into(), s(&["kopi ☕: bold"])));
    }

    #[test]
    fn links_are_told_apart() {
        let s = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(line("see [[Plan]]"), ("see Plan".into(), s(&["Plan: page Plan"])));
        assert_eq!(line("[[Plan#Food|the food]]"), ("the food".into(), s(&["the food: page Plan"])));
        assert_eq!(line("[KD](https://krackeddevs.com)"), ("KD".into(), s(&["KD: web https://krackeddevs.com"])));
        assert_eq!(line("go to https://a.my/x_(y)."), ("go to https://a.my/x_(y).".into(), s(&["https://a.my/x_(y): web https://a.my/x_(y)"])));
        // What isn't safe or isn't a link stays as it is written.
        for same in ["[x](javascript:alert(1))", "![[Plan]]", "![p](https://a.my/b.png)", "[[ ]]", "[[a", "[a] (b)"] {
            assert_eq!(line(same), (same.to_string(), s(&[])));
        }
        assert_eq!(links("[[A]] `[[B]]` \\[[C]]\n```\n[[D]]\n```\n- [ ] [[E|e]]"), ["A", "E"]);
    }

    #[test]
    fn only_addresses_of_the_web_can_be_opened() {
        let ok = |a: &str, to: &str| assert_eq!(web(a).as_deref(), Some(to), "{a}");
        ok("https://krackeddevs.com/a?b#c", "https://krackeddevs.com/a?b#c");
        ok(" krackeddevs.com ", "https://krackeddevs.com");
        ok("HTTP://a.my", "HTTP://a.my");
        ok("a.my:8080/x", "https://a.my:8080/x");
        ok("localhost:3000", "https://localhost:3000");
        for bad in ["", "javascript:alert(1)", "data:text/html,x", "file:///c:/a.b", "mailto:a@b.my", "a b.my",
            "hello", "https://", "https://x@evil.my", "javascript://a.my/%0aalert(1)", "java\nscript:a.b"] {
            assert_eq!(web(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_task_is_ticked_in_its_own_line() {
        let page = "- [ ] a\r\n\n  1. [x] b ☕\ntext";
        assert_eq!(tick(page, 0).unwrap(), "- [x] a\r\n\n  1. [x] b ☕\ntext");
        assert_eq!(tick(page, 2).unwrap(), "- [ ] a\r\n\n  1. [ ] b ☕\ntext");
        assert_eq!((tick(page, 1), tick(page, 3), tick(page, 9)), (None, None, None));
    }

    /// Whatever someone types, reading it neither fails nor loses their letters.
    #[test]
    fn any_text_can_be_read() {
        let bits = ["*", "**", "_", "__", "~~", "`", "```", "[[", "]]", "[", "](", ")", "|", "#", " ", "\n", "- ", "[ ] ",
            "> ", "\\", "!", "a", "é", "☕", "1. ", "https://a.my", "\r\n", "\t"];
        let mut n: u64 = 7;
        for _ in 0..20_000 {
            let mut text = String::new();
            for _ in 0..12 {
                n = n.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                text.push_str(bits[(n >> 33) as usize % bits.len()]);
            }
            let all = blocks(&text);
            for b in &all {
                for m in &b.marks {
                    assert!(b.text.get(m.from..m.to).is_some_and(|s| !s.is_empty()), "{text:?} {b:?}");
                }
                assert!(b.line < text.split_inclusive('\n').count());
            }
            let letters = |s: &str| s.chars().filter(|c| "aé☕".contains(*c)).count();
            let hidden = text.contains("](") || text.contains('|') || text.contains("```") || text.contains("~~~") || text.contains('#');
            assert!(hidden || all.iter().map(|b| letters(&b.text)).sum::<usize>() == letters(&text), "{text:?} {all:?}");
        }
    }

    #[test]
    fn buttons_put_signs_and_take_them_away() {
        let at = |what, text: &str| {
            let from = text.find('|').unwrap();
            let rest = text.replacen('|', "", 1);
            let to = rest.find('|').unwrap_or(from);
            let (mut out, a, b) = put(what, &rest.replace('|', ""), from, to);
            out.insert(b, '|');
            if a != b {
                out.insert(a, '|');
            }
            out
        };
        assert_eq!(at(Put::Bold, "a |big| idea"), "a **|big|** idea");
        assert_eq!(at(Put::Bold, "a **|big|** idea"), "a |big| idea");
        assert_eq!(at(Put::Bold, "a| big |idea"), "a **|big|** idea");
        assert_eq!(at(Put::Italic, "a **|big|** idea"), "a ***|big|*** idea");
        assert_eq!(at(Put::Italic, "a ***|big|*** idea"), "a **|big|** idea");
        assert_eq!(at(Put::Italic, "so |"), "so *|*");
        assert_eq!(at(Put::Italic, "so *|*"), "so |");
        assert_eq!(at(Put::Link, "see |"), "see [[|]]");
        assert_eq!(at(Put::Heading, "one\ntw|o\nthree"), "one\n# tw|o\nthree");
        assert_eq!(at(Put::Heading, "# tw|o"), "tw|o");
        assert_eq!(at(Put::Heading, "|"), "# |");
        assert_eq!(at(Put::Heading, "# |"), "|");
        assert_eq!(at(Put::Task, "- mil|k"), "- [ ] mil|k");
        assert_eq!(at(Put::Task, "  - [x] mil|k"), "  mil|k");
        assert_eq!(at(Put::Bullet, "|milk\n\neggs|\nend"), "|- milk\n\n- eggs|\nend");
        assert_eq!(at(Put::Bullet, "|- milk\n- eggs\n|end"), "|milk\neggs|\nend");
        assert_eq!(at(Put::Bullet, "über |ünter"), "- über |ünter");
    }

    #[test]
    fn a_list_goes_on_by_itself() {
        let enter = |line: &str| {
            let text = format!("first\n{line}\n");
            let (range, words) = after_enter(&text, text.len())?;
            Some(format!("{}{words}{}", &text[..range.start], &text[range.end..]))
        };
        assert_eq!(enter("- milk").as_deref(), Some("first\n- milk\n- "));
        assert_eq!(enter("  * [x] milk").as_deref(), Some("first\n  * [x] milk\n  * [ ] "));
        assert_eq!(enter("9) milk").as_deref(), Some("first\n9) milk\n10) "));
        assert_eq!(enter("- ").as_deref(), Some("first\n"));
        assert_eq!(enter("- [ ] ").as_deref(), Some("first\n"));
        assert_eq!(enter("milk"), None);
        assert_eq!(after_enter("", 0), None);
    }

    #[test]
    fn a_title_is_completed() {
        let text = "see [[Mee]] and [[Bud";
        assert_eq!(link_at(text, 9), Some(6..9));
        assert_eq!(link_at(text, 12), None);
        assert_eq!(link_at(text, text.len()), Some(18..21));
        assert_eq!(complete(text, 6..9, "Meetup"), ("see [[Meetup]] and [[Bud".into(), 14));
        assert_eq!(complete(text, 18..21, "Budget"), ("see [[Mee]] and [[Budget]]".into(), 26));
        assert_eq!(link_at("[[a\nb", 5), None);
    }

    #[test]
    fn signs_and_links_stand_out_while_writing() {
        let text = "# Plan\nsee [[Budget|money]]\n  - [ ] milk\n```\n# no\n```\n12. x";
        let all: Vec<(&str, Dress)> = dress(text).into_iter().map(|(r, d)| (&text[r], d)).collect();
        assert_eq!(all, [
            ("# ", Dress::Sign), ("# Plan", Dress::Heading), ("Budget", Dress::Link), ("  - [ ] ", Dress::Sign), ("12. ", Dress::Sign),
        ]);
    }
}
