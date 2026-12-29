//! Kracked Bengkel, drawn by Rune: one endless board with cards, notes and task lists.

#![forbid(unsafe_code)]

mod camera;
mod device;
mod scene;
mod starter;
mod state;
#[cfg(test)]
mod tests;
mod things;
mod view;

use rune::{App, AppSpec};

use state::State;

fn app() -> App<State> {
    let spec = AppSpec {
        poll: Some(State::poll),
        on_key: Some(State::any_key),
        ..AppSpec::new("Kracked Bengkel", (1280.0, 800.0), State::open, view::view)
    };
    App::new(spec).font_url("fonts/space-grotesk.woff2")
        // A page that closes or goes to the back may never run again: save at once.
        .on_quit(State::save)
        .on_visibility(|s, shown, tx| if !shown { s.save(tx) })
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen(start))]
pub fn start() {
    let app = app();
    #[cfg(target_arch = "wasm32")]
    let app = {
        let (begun, handle) = (rune::time::now(), app.handle());
        let own = handle.clone();
        handle.update(move |s: &mut State, tx: &mut rune::Tx| {
            s.handle = Some(own);
            tx.live_only();
        });
        device::on_other_window(bengkel_model::SHELF, move || {
            handle.update(|s: &mut State, tx: &mut rune::Tx| s.heard(tx));
        });
        app.on_frame_drawn(move |_| device::frame_drawn(begun.elapsed().as_secs_f64() * 1000.0))
    };
    app.run();
}
