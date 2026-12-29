//! The browser's side of things: storage, files, and the other windows of this app.

use bengkel_model::{Shelf, Trouble};
use rune::web::{WebStorageError, storage};

/// The browser's `localStorage`. It answers at once, so a last change is safe even while the
/// page is closing.
pub struct Device;

impl Shelf for Device {
    fn get(&self, name: &str) -> Result<Option<String>, Trouble> {
        storage::get(name).map_err(trouble)
    }

    fn set(&mut self, name: &str, text: &str) -> Result<(), Trouble> {
        storage::set(name, text).map_err(trouble)
    }

    fn remove(&mut self, name: &str) {
        let _ = storage::remove(name);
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
export const reload = () => location.reload();
export const frameDrawn = ms => { window.__boardFrames?.push(ms); };

export function download(name, text) {
  const link = document.createElement('a');
  link.href = URL.createObjectURL(new Blob([text], { type: 'application/json' }));
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 60000);
}

export function pick(then) {
  const field = document.createElement('input');
  field.type = 'file';
  field.accept = '.json,application/json';
  field.onchange = async () => {
    const file = field.files[0];
    if (file) then(file.size < 5e7 ? await file.text().catch(() => '') : '');
  };
  field.click();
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
        pub fn reload();
        #[wasm_bindgen(js_name = frameDrawn)]
        pub fn frame_drawn(ms: f64);
        pub fn download(name: &str, text: &str);
        pub fn pick(then: JsValue);
        #[wasm_bindgen(js_name = onOther)]
        pub fn on_other(name: &str, then: JsValue);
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

/// Downloads `text` as a file named after today.
pub fn download(name: &str, text: &str) {
    #[cfg(target_arch = "wasm32")]
    page::download(&format!("{name}-{}.json", page::today()), text);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (name, text);
}

/// Lets someone choose a file, and hands over what is in it.
#[cfg_attr(not(target_arch = "wasm32"), expect(unused_variables))]
pub fn pick(then: impl FnMut(String) + 'static) {
    #[cfg(target_arch = "wasm32")]
    page::pick(wasm_bindgen::closure::Closure::<dyn FnMut(String)>::new(then).into_js_value());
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
