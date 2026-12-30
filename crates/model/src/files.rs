//! Pictures and files. A board only names them: what is in them lies beside it, under a name made of the content itself. So the same picture twice is kept once, and nobody can be given
//! something else than what they put there.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::{Desk, Id, Item, What};

/// What one person can keep, in bytes: 250 MB.
pub const ROOM: u64 = 250_000_000;
/// The largest single file: 10 MB. Pictures are made smaller first.
pub const LARGEST: u32 = 10_000_000;

/// The SHA-256 of what is in a file.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FileId([u8; 32]);

impl FromStr for FileId {
    type Err = &'static str;

    fn from_str(text: &str) -> Result<FileId, Self::Err> {
        const WRONG: &str = "not the name of a file";
        if text.len() != 64 || !text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(WRONG);
        }
        let mut id = [0; 32];
        for (i, byte) in id.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).map_err(|_| WRONG)?;
        }
        Ok(FileId(id))
    }
}

impl fmt::Display for FileId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

impl fmt::Debug for FileId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FileId({self})")
    }
}

impl Serialize for FileId {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for FileId {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?.parse().map_err(serde::de::Error::custom)
    }
}

/// What someone brought, as `app/web/files.js` tells it once all of it is kept on the device.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Brought {
    pub well: Vec<New>,
    pub not: Vec<LeftOut>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct New {
    pub file: FileId,
    /// With its ending.
    pub name: String,
    pub bytes: u32,
    w: i32,
    h: i32,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct LeftOut {
    pub name: String,
    pub why: Why,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Why {
    Empty,
    /// More than [`LARGEST`], also after it was made smaller.
    Large,
    Broken,
    /// The browser keeps nothing more.
    Device,
    /// More at once than can be taken in.
    Many,
    /// More than [`ROOM`] with the others.
    Full,
}

impl Brought {
    pub fn read(text: &str) -> Option<Brought> {
        serde_json::from_str(text).ok()
    }
}

impl New {
    /// How many pixels it has, if it is a picture.
    pub fn natural(&self) -> Option<[i32; 2]> {
        (self.w > 0 && self.h > 0).then_some([self.w, self.h])
    }
}

/// How large a picture lies on the board at first.
const FIRST: [f32; 2] = [480.0, 400.0];

impl Item {
    /// A picture, when it has a `natural` size in pixels, or any other file.
    pub fn file(id: Id, at: [f32; 2], file: FileId, whole_name: &str, bytes: u32, natural: Option<[i32; 2]>) -> Item {
        let (name, ending) = match whole_name.trim().rsplit_once('.') {
            Some((name, ending)) if !name.is_empty() && (1..=8).contains(&ending.len()) && ending.bytes().all(|b| b.is_ascii_alphanumeric()) => (name, ending.to_lowercase()),
            _ => (whole_name.trim(), String::new()),
        };
        let size = natural.map_or([280.0, 84.0], |[w, h]| {
            let (w, h) = (w.max(1) as f32, h.max(1) as f32);
            let part = (FIRST[0] / w).min(FIRST[1] / h).min(1.0);
            [w * part, h * part]
        });
        let what = What::File { file, name: name.chars().take(200).collect(), ending, bytes, natural };
        let mut item = Item { id, at, size, locked: false, what };
        item.tidy();
        item
    }

    /// The name it is downloaded under.
    pub fn file_name(&self) -> Option<String> {
        let What::File { name, ending, natural, .. } = &self.what else { return None };
        // A name can hold what no system takes in the name of a file.
        let plain: String = name.chars().map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { ' ' } else { c }).collect();
        let plain = plain.split_whitespace().collect::<Vec<_>>().join(" ");
        let plain = plain.trim_matches('.');
        let plain = if plain.is_empty() { if natural.is_some() { "Picture" } else { "File" } } else { plain };
        Some(if ending.is_empty() { plain.into() } else { format!("{plain}.{ending}") })
    }
}

impl Desk {
    /// Every file the board shows, each once, and how large it is.
    pub fn files(&self) -> Vec<(FileId, u32)> {
        let mut all: Vec<(FileId, u32)> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for item in &self.items {
            if let What::File { file, bytes, .. } = item.what && seen.insert(file) {
                all.push((file, bytes));
            }
        }
        all
    }

    /// How much of [`ROOM`] they take, in bytes.
    pub fn weighs(&self) -> u64 {
        self.files().iter().map(|(_, bytes)| u64::from(*bytes)).sum()
    }
}

/// `1.2 MB`, `340 KB`.
pub fn spoken_size(bytes: u64) -> String {
    match bytes {
        0..1_000 => format!("{bytes} bytes"),
        1_000..999_500 => format!("{} KB", (bytes + 500) / 1_000),
        999_500..9_950_000 => {
            let tenths = (bytes + 50_000) / 100_000;
            if tenths % 10 == 0 { format!("{} MB", tenths / 10) } else { format!("{}.{} MB", tenths / 10, tenths % 10) }
        }
        _ => format!("{} MB", (bytes + 500_000) / 1_000_000),
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::*;
    use crate::Ids;

    fn id(n: u8) -> FileId {
        format!("{n:02x}").repeat(32).parse().unwrap()
    }

    #[test]
    fn a_name_is_64_small_hex_digits() {
        assert_eq!(id(0xa7).to_string(), "a7".repeat(32));
        for wrong in ["", "a7", &"A7".repeat(32), &"g0".repeat(32), &"é".repeat(32), &"a7".repeat(33), "../../x"] {
            assert!(wrong.parse::<FileId>().is_err(), "{wrong}");
        }
    }

    #[test]
    fn a_picture_keeps_its_form_and_every_file_its_ending() {
        let mut ids = Ids::new(1);
        let mut new = |name: &str, natural| Item::file(ids.next(), [10.4, 20.0], id(1), name, 5, natural);
        let wide = new("Kedai kopi.JPG", Some([4000, 1000]));
        assert_eq!((wide.size, wide.title(), wide.file_name().unwrap().as_str()), ([480.0, 120.0], "Kedai kopi", "Kedai kopi.jpg"));
        assert_eq!(new("tall.png", Some([1000, 4000])).size, [100.0, 400.0]);
        // Small ones aren't blown up, and a dot in a name isn't always an ending.
        assert_eq!(new("small.png", Some([64, 48])).size, [64.0, 48.0]);
        assert_eq!(new("Plan v1.2 (final)", None).file_name().unwrap(), "Plan v1.2 (final)");
        assert_eq!(new(".env", None).file_name().unwrap(), "env");
        assert_eq!(new("a/b\\..:c?.pdf", None).file_name().unwrap(), "a b .. c.pdf");
        assert_eq!(new("  ", Some([1, 1])).file_name().unwrap(), "Picture");
    }

    #[test]
    fn what_the_browser_says_is_read() {
        let text = format!(r#"{{"well":[{{"file":"{0}","name":"a.webp","bytes":5,"w":4,"h":3}},{{"file":"{0}","name":"b.pdf","bytes":6,"w":0,"h":0}}],"not":[{{"name":"c","why":"large"}}]}}"#, id(7));
        let got = Brought::read(&text).unwrap();
        assert_eq!((got.well[0].natural(), got.well[1].natural(), got.not[0].why), (Some([4, 3]), None, Why::Large));
        assert_eq!(Brought::read("{}"), None);
    }

    #[test]
    fn the_same_file_twice_counts_once() {
        let mut ids = Ids::new(1);
        let mut desk = Desk::default();
        for (n, bytes) in [(1, 300), (2, 50), (1, 300)] {
            desk.items.push(Rc::new(Item::file(ids.next(), [0.0; 2], id(n), "x.png", bytes, Some([10, 10]))));
        }
        desk.items.push(Rc::new(Item::card(ids.next(), [0.0; 2])));
        assert_eq!((desk.files(), desk.weighs()), (vec![(id(1), 300), (id(2), 50)], 350));
    }

    #[test]
    fn sizes_are_said_in_few_letters() {
        for (bytes, said) in [(12, "12 bytes"), (1_499, "1 KB"), (340_000, "340 KB"), (999_600, "1 MB"), (1_249_999, "1.2 MB"), (9_949_999, "9.9 MB"), (9_960_000, "10 MB"), (ROOM, "250 MB")] {
            assert_eq!(spoken_size(bytes), said);
        }
    }
}
