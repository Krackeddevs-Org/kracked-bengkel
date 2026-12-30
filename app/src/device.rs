//! The browser's side of things: storage, files, and the other windows of this app.

use bengkel_model::{Day, FileId, Shelf, Trouble};
use rune::web::{WebStorageError, storage};

/// The browser's `localStorage`. It answers at once, so a last change is safe even while the
/// page is closing. It can be in parts, so that people who share a computer don't get each other's
/// boards.
#[derive(Clone)]
pub struct Device {
    part: String,
}

impl Device {
    /// The part with this name, or the one without a name for "".
    pub fn of(part: &str) -> Device {
        Device { part: part.into() }
    }

    pub fn name(&self, name: &str) -> String {
        if self.part.is_empty() { name.into() } else { format!("{name}@{}", self.part) }
    }
}

impl Shelf for Device {
    fn get(&self, name: &str) -> Result<Option<String>, Trouble> {
        storage::get(&self.name(name)).map_err(trouble)
    }

    fn set(&mut self, name: &str, text: &str) -> Result<(), Trouble> {
        storage::set(&self.name(name), text).map_err(trouble)
    }

    fn remove(&mut self, name: &str) {
        let _ = storage::remove(&self.name(name));
    }
}

fn trouble(e: WebStorageError) -> Trouble {
    match e {
        WebStorageError::QuotaExceeded(_) => Trouble::Full,
        _ => Trouble::Blocked,
    }
}

#[cfg(target_arch = "wasm32")]
mod page {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen(inline_js = r#"
export const random = () => crypto.getRandomValues(new Uint32Array(1))[0];
export const calm = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
export const today = () => new Date().toLocaleDateString('sv');
export const now = () => Date.now();
export const reload = () => location.reload();
export const sharpness = () => devicePixelRatio;
export const frameDrawn = ms => { window.__boardFrames?.push(ms); };

export function download(name, text) {
  const link = document.createElement('a');
  // A spreadsheet needs the mark at the front to read other letters than English ones.
  const kinds = { json: 'application/json', md: 'text/markdown', csv: 'text/csv' };
  const kind = kinds[name.split('.').pop()];
  link.href = URL.createObjectURL(new Blob([kind === kinds.csv ? '\ufeff' : '', text], { type: kind }));
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 60000);
}

export function onOther(name, then) {
  addEventListener('storage', event => {
    if (event.storageArea === localStorage && (event.key === name || event.key === null)) then();
  });
}
"#)]
    extern "C" {
        pub fn random() -> u32;
        pub fn calm() -> bool;
        pub fn today() -> String;
        pub fn now() -> f64;
        pub fn reload();
        pub fn sharpness() -> f32;
        #[wasm_bindgen(js_name = frameDrawn)]
        pub fn frame_drawn(ms: f64);
        pub fn download(name: &str, text: &str);
        #[wasm_bindgen(js_name = onOther)]
        pub fn on_other(name: &str, then: JsValue);
    }

    // web/index.html, for what lies around the app: the browser's own bar on a phone.
    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_name = bengkelLook)]
        pub fn around(look: &str);
    }

    // app/web/files.js, which the page loads before the app.
    #[wasm_bindgen(js_namespace = bengkelFiles)]
    extern "C" {
        #[wasm_bindgen(js_name = begin)]
        pub fn begin_files(then: JsValue, seen: JsValue);
        pub fn choose();
        pub fn pixels(file: &str, side: u32);
        pub fn save(file: &str, name: &str);
        pub fn tidy(files: &str);
        pub fn copy(name: &str, text: &str, files: &str);
        pub fn open(then: JsValue);
    }
}

/// Tells the page around the app which look it wears.
pub fn around(look: &str) {
    #[cfg(target_arch = "wasm32")]
    page::around(look);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = look;
}

/// What the board wants of its pictures and files. The answers come to whoever listens with [`on_files`].
#[derive(Clone, Debug, PartialEq)]
pub enum Files {
    /// Lets someone choose some.
    Choose,
    /// The pixels of a picture, with a longer side of no more than this.
    Pixels(FileId, u32),
    /// Downloads one, under this name.
    Save(FileId, String),
    /// The board shows these: what it hasn't shown for long can leave the device.
    Tidy(Vec<FileId>),
    /// Downloads the board in this text together with its files.
    Copy(String, Vec<(FileId, String)>),
}

pub fn files(ask: Files) {
    #[cfg(target_arch = "wasm32")]
    {
        let all = |files: &[FileId]| files.iter().map(FileId::to_string).collect::<Vec<_>>().join(",");
        match ask {
            Files::Choose => page::choose(),
            Files::Pixels(file, side) => page::pixels(&file.to_string(), side),
            Files::Save(file, name) => page::save(&file.to_string(), &name),
            Files::Tidy(files) => page::tidy(&all(&files)),
            // One file a line, its name after a space.
            Files::Copy(text, files) => {
                let files: Vec<String> = files.iter().map(|(file, name)| format!("{file} {name}")).collect();
                page::copy(&format!("kracked-bengkel-{}.zip", page::today()), &text, &files.join("\n"));
            }
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pretend::WANTED.with_borrow_mut(|wanted| wanted.push(ask));
}

/// Calls back with what happens to files (what, words, and two numbers), and with the pixels of pictures.
#[cfg(target_arch = "wasm32")]
pub fn on_files(then: impl FnMut(String, String, f64, f64) + 'static, seen: impl FnMut(String, u32, u32, Vec<u8>) + 'static) {
    use wasm_bindgen::closure::Closure;
    let then = Closure::<dyn FnMut(String, String, f64, f64)>::new(then);
    let seen = Closure::<dyn FnMut(String, u32, u32, Vec<u8>)>::new(seen);
    page::begin_files(then.into_js_value(), seen.into_js_value());
}

/// Dots of the screen for each point, on a side.
pub fn sharpness() -> f32 {
    #[cfg(target_arch = "wasm32")]
    return page::sharpness().clamp(1.0, 4.0);
    #[cfg(not(target_arch = "wasm32"))]
    1.0
}

/// What a browser would know, for tests without one.
#[cfg(not(target_arch = "wasm32"))]
pub mod pretend {
    use std::cell::{Cell, RefCell};

    use bengkel_model::Day;

    thread_local! {
        pub static WANTED: RefCell<Vec<super::Files>> = const { RefCell::new(Vec::new()) };
        /// Milliseconds since 1970, in the morning of the day below. Tests let them pass.
        pub static NOW: Cell<f64> = const { Cell::new(1_798_592_400_000.0) };
        pub static TODAY: Cell<Day> = const { Cell::new(Day { year: 2026, month: 12, day: 30 }) };
        pub static ADDRESS: RefCell<String> = const { RefCell::new(String::new()) };
        /// What was downloaded: names and what was in them.
        pub static FILES: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
    }
}

/// A number no other device will come up with, to begin naming things from.
pub fn seed() -> u64 {
    #[cfg(target_arch = "wasm32")]
    return u64::from(page::random()) << 32 | u64::from(page::random());
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::sync::atomic::{AtomicU64, Ordering};
        static OPENED: AtomicU64 = AtomicU64::new(1);
        OPENED.fetch_add(1, Ordering::Relaxed)
    }
}

/// The device asks for less motion.
pub fn calm() -> bool {
    #[cfg(target_arch = "wasm32")]
    return page::calm();
    #[cfg(not(target_arch = "wasm32"))]
    false
}

pub fn reload() {
    #[cfg(target_arch = "wasm32")]
    page::reload();
}

pub fn today() -> Day {
    #[cfg(target_arch = "wasm32")]
    let today = Day::read(&page::today());
    #[cfg(not(target_arch = "wasm32"))]
    let today = Some(pretend::TODAY.get());
    today.unwrap_or(Day { year: 2026, month: 1, day: 1 })
}

/// Milliseconds since 1970.
pub fn now() -> u64 {
    #[cfg(target_arch = "wasm32")]
    return page::now() as u64;
    #[cfg(not(target_arch = "wasm32"))]
    return pretend::NOW.get() as u64;
}

/// The address the app was opened with.
pub fn address() -> String {
    #[cfg(target_arch = "wasm32")]
    return rune::web::current_url().unwrap_or_default();
    #[cfg(not(target_arch = "wasm32"))]
    pretend::ADDRESS.with_borrow(String::clone)
}

/// Downloads `text` as a file named after today.
pub fn download(name: &str, ending: &str, text: &str) {
    #[cfg(target_arch = "wasm32")]
    page::download(&format!("{name}-{}.{ending}", page::today()), text);
    #[cfg(not(target_arch = "wasm32"))]
    pretend::FILES.with_borrow_mut(|files| files.push((format!("{name}.{ending}"), text.into())));
}

/// A title as the name of a file.
pub fn file_name(title: &str, other: &str) -> String {
    let plain: String = title.chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    let name = plain.split_whitespace().collect::<Vec<_>>().join("-").to_lowercase();
    let name: String = name.chars().take(60).collect();
    if name.is_empty() { other.into() } else { name }
}

/// Lets someone choose a copy of a board, and hands over its text. The files in it are on this device by then.
#[cfg_attr(not(target_arch = "wasm32"), expect(unused_variables))]
pub fn pick(then: impl FnMut(String) + 'static) {
    #[cfg(target_arch = "wasm32")]
    page::open(wasm_bindgen::closure::Closure::<dyn FnMut(String)>::new(then).into_js_value());
}

/// Calls back whenever another window saved something under `name`.
#[cfg(target_arch = "wasm32")]
pub fn on_other_window(name: &str, then: impl FnMut() + 'static) {
    let then = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(then);
    page::on_other(name, then.into_js_value());
}

/// Tells a measuring script, when one is listening, that a frame was drawn.
#[cfg(target_arch = "wasm32")]
pub fn frame_drawn(ms: f64) {
    page::frame_drawn(ms);
}
