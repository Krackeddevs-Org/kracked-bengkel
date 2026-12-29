# The new Kracked Bengkel

One endless board with cards, notes and task lists, drawn by [Rune](https://github.com/anomalyco/rune) in Rust. This is the first piece of the rebuild. Until it can do everything the current app does, that one stays in [`classic/`](../classic/).

What works today:

- Add cards, notes and task lists, write in them, move them, resize them, copy and remove them
- Labels on cards, ticks on tasks
- Undo and redo for all of it
- Everything is saved on the device as you go. Two windows with the same board stay the same
- Download a copy of the board, and open one again

What comes next: saving to an account, pages and databases, opening backups from the current app, starter packs and widgets.

## Where things are

| Folder | What is in it |
| --- | --- |
| `app/src/state.rs` | What the app knows, and what happens when someone does something |
| `app/src/things.rs` | What cards, notes and task lists look like |
| `app/src/view.rs` | The board and the bars above it |
| `app/src/camera.rs`, `scene.rs` | Moving and zooming, and which things are drawn |
| `app/src/device.rs` | The browser: storage, files, other windows |
| `app/web/index.html` | What shows while the app loads, and when it can't |
| [`crates/model`](../crates/model/) | Boards, undo, saving and merging. Plain Rust, no screen |
| [`crates/kit-kd`](../crates/kit-kd/) | KrackedDevs' colours, type, icons and controls |

## Build and run it

Get Rune, the version this app is made for, next to this repository:

```bash
git clone https://github.com/anomalyco/rune ../rune
git -C ../rune checkout 0afe3b8a947495bd9be9127e78e17aeb714e9c4b
```

Then, from `app/`:

```bash
bash ../../rune/scripts/web-build.sh bengkel-app --dev --out target/web    # --size for the small one
mkdir -p target/web/fonts && cp fonts/space-grotesk.woff2 target/web/fonts/ && cp web/index.html target/web/
```

Serve `target/web` with any web server and open it. It needs a browser with WebGPU.

## Test it

```bash
cargo test --manifest-path ../crates/model/Cargo.toml    # boards, undo, saving, merging
cargo test --lib                                         # the real screen, without a browser
```

To see a screen without a browser, draw it to a picture. `--script` plays taps and keys first:

```bash
cargo run --features picture --bin picture -- --snap board.png --size 1280x800 --settle
```

Text looks a little different in pictures than in a browser, which loads its own fonts.

## How fast and how large it is

On 29 December 2026, on a POCO F6 with 200 cards, notes and task lists: 59 to 60 frames a second while swiping and pinching, close by and zoomed out. The program is 5.7 MB compressed, half a megabyte more than the [test board](../experiments/rune-board/README.md) it grew from. How to measure both is explained there. Nobody has tried the new app on an iPhone yet.

## How saving works

The board is one piece of text in the browser's `localStorage`, under `kracked-bengkel.board`. It is saved 0.4 seconds after a change, and at once when the page closes or goes to the back.

- **It never writes over what it can't read.** A damaged board is put aside, the one from last time opens, and the damaged one can be downloaded from the More menu. A board from a newer version of the app is left alone.
- **Two windows don't undo each other.** Each saves on top of what the other saved, one thing at a time. If both rewrote the same words, both versions stay. Every save names the ones it grew from, so this also works when two windows save in the same instant.
- **It says so when it can't save**, because the browser is full or keeps nothing, and offers a download.

The format is `kracked-bengkel.board/1`. Boards saved with it have to open for good: `crates/model/src/file.rs` has a test with one that must never change.

## Keys

| Key | What it does |
| --- | --- |
| Arrow keys | Move the board, or go to the next thing in that direction |
| Page Down, Page Up | Next and previous thing |
| Enter | Pick up, then write |
| Escape | Stop writing, then let go |
| C, N, T | Add a card, a note, a task list |
| Shift + arrow | Move the thing |
| Alt + arrow | Make it larger or smaller |
| Ctrl + D, Delete | Copy, remove |
| Ctrl + Z, Ctrl + Shift + Z | Undo, redo |
| + and −, 1, 0 | Zoom, full size, show everything |
