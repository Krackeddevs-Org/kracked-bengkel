//! Kracked Bengkel, drawn by Rune: one endless board with cards, notes, task lists and widgets, and pages and
//! databases beside it.

#![forbid(unsafe_code)]

mod camera;
mod chosen;
mod controls;
mod device;
mod draw;
mod drawn;
mod graph;
mod ground;
mod hands;
mod list;
mod looks;
mod map;
mod menus;
mod packs;
mod pages;
mod pictures;
mod places;
mod present;
mod scene;
mod settings;
mod side;
mod starter;
mod state;
mod table_view;
mod tables;
#[cfg(test)]
mod tests;
mod things;
mod view;
mod widget_view;
mod widgets;

use rune::{App, AppSpec};

use state::State;

fn app() -> App<State> {
    let spec = AppSpec {
        poll: Some(State::poll),
        on_key: Some(State::any_key),
        ..AppSpec::new("Kracked Bengkel", (1280.0, 800.0), State::open, view::view)
    };
    App::new(spec).font_url("fonts/space-grotesk.woff2")
        // A page that goes to the back may never run again: save and send at once. When it closes, Rune
        // only tells it to quit.
        .on_quit(State::leave)
        .on_url_change(State::follow_address)
        .on_key_up_capture(State::key_up)
        .on_focus(State::looked_at)
        .on_visibility(|s, shown, tx| if shown { s.catch_up_with_time() } else { s.leave(tx) })
}

/// For pictures: starts at `address` with the board in `text`, in the look named `look`.
#[cfg(feature = "picture")]
pub fn show(text: &str, address: &str, look: &str) {
    use bengkel_model::Shelf;

    device::pretend::ADDRESS.set(address.into());
    device::Device::of("").set(looks::LOOK, look).expect("room for a name");
    if !text.is_empty() {
        device::Device::of("").set(bengkel_model::SHELF, text).expect("room for a board");
    }
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen(start))]
pub fn start() {
    looks::wear();
    looks::take_pattern();
    hands::remember();
    map::remember();
    let app = app();
    #[cfg(target_arch = "wasm32")]
    let app = {
        let (begun, handle) = (rune::time::now(), app.handle());
        let own = handle.clone();
        handle.update(move |s: &mut State, tx: &mut rune::Tx| {
            s.handle = Some(own);
            s.tidy_files();
            tx.live_only();
        });
        let here = device::Device::of("");
        let other = handle.clone();
        device::on_other_window(&here.name(bengkel_model::SHELF), move || {
            other.update(|s: &mut State, tx: &mut rune::Tx| s.heard(tx));
        });
        for (name, take_up) in [(looks::LOOK, looks::wear as fn()), (looks::PATTERN_KEPT, looks::take_pattern), (hands::KEPT[0], hands::remember), (hands::KEPT[1], hands::remember), (map::KEPT, map::remember)] {
            let other = handle.clone();
            device::on_other_window(name, move || other.update(move |_: &mut State, _: &mut rune::Tx| take_up()));
        }
        let other = handle.clone();
        let seen = handle.clone();
        device::on_files(move |what, words, x, y| {
            other.update(move |s: &mut State, tx: &mut rune::Tx| s.files_say(&what, &words, [x, y], tx));
        }, move |file, w, h, rgba| {
            let Ok(file) = file.parse() else { return };
            seen.update(move |s: &mut State, tx: &mut rune::Tx| s.picture_came(file, [w, h], rgba, tx));
        });
        app.on_frame_drawn(move |_| device::frame_drawn(begun.elapsed().as_secs_f64() * 1000.0))
    };
    app.run();
}
