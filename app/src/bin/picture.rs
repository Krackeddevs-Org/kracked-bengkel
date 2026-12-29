//! Draws the app to a picture, and plays taps and keys, without a browser. See ../../README.md.

fn main() {
    rune::web::storage::enable_memory_store(true);
    bengkel_app::start();
}
