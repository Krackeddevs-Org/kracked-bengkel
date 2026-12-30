//! Draws the app to a picture, and plays taps and keys, without a browser. See ../../README.md.
//! `BOARD` names a file with a board to show, `ADDRESS` where to start, such as `#graph`, and `LOOK` a look.

fn main() {
    rune::gpu::register_wgsl_compiler();
    rune::web::storage::enable_memory_store(true);
    let var = |name| std::env::var(name).unwrap_or_default();
    let board = Some(var("BOARD")).filter(|b| !b.is_empty());
    let text = board.map(|b| std::fs::read_to_string(b).expect("the file named in BOARD"));
    bengkel_app::show(&text.unwrap_or_default(), &var("ADDRESS"), &var("LOOK"));
    bengkel_app::start();
}
