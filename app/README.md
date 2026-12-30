# The new Kracked Bengkel

One endless board with cards, notes and task lists, and pages and databases beside it, drawn by [Rune](https://github.com/anomalyco/rune) in Rust. Until it can do everything the current app does, that one stays in [`classic/`](../classic/).

What works today:

- Add cards, notes and task lists, write in them, move them, resize them, copy and remove them
- Labels on cards, ticks on tasks
- Text, shapes, arrows, frames, a pen, a marker and an eraser. An arrow stays with what it joins, and a frame takes along what lies in it
- Several things at once: with a box or Shift, then move, copy, line up, spread, connect, lock, or put in front or behind
- A small map in the corner, and frames presented one after the other in full screen
- Pictures and files: paste them, drop them or choose them, up to 10 MB each and 250 MB in all
- Pages: headings, lists, tasks, bold, links between pages, pages inside pages, and which pages link here
- Databases: seven kinds of field, and four views (table, board, calendar, list) with search, conditions and order
- A graph of how pages link to each other
- Six widgets on the board: a list from a database, a focus timer, a countdown, a goal, habits and links
- Four starter packs: Study Hub, Dev Workspace, Client Studio and Founder HQ. A pack adds widgets, databases and pages beside what is there, replaces nothing, and one Undo takes it back
- Open a backup from the current app. Its pages and databases are added to what is there
- Undo and redo for all of it
- Everything is saved on the device as you go. Two windows with the same board stay the same
- Download a copy of everything with its pictures and files, one page as Markdown, or a database for a spreadsheet

What comes next: the other widgets and packs of the current app, picked one at a time by how much they are used.

## Where things are

| Folder | What is in it |
| --- | --- |
| `app/src/state.rs` | What the app knows, and what happens when someone does something |
| `app/src/places.rs` | Where someone is: the board, a page, a database, the graph. The address in the browser and Back follow it |
| `app/src/things.rs` | What cards, notes and task lists look like |
| `app/src/draw.rs`, `drawn.rs` | The tools for drawing and their bars, and what is drawn with them |
| `app/src/chosen.rs` | Several things at once |
| `app/src/map.rs`, `present.rs` | The small map, and presenting frames |
| `app/src/pictures.rs` | Pictures and files: what happens, what they look like, and which pixels are held |
| `app/src/menus.rs`, `hands.rs` | The menus under the right button, and what the mouse and fingers do |
| `app/src/widgets.rs`, `widget_view.rs` | Widgets on the board: what happens, and what they look like |
| `app/src/packs.rs` | The place where starter packs are picked. What is in them is in `crates/model/src/packs.rs` |
| `app/src/pages.rs` | Reading and writing a page |
| `app/src/tables.rs`, `table_view.rs`, `side.rs` | Databases: what happens, the four views, and the panel beside them |
| `app/src/graph.rs`, `list.rs` | The graph, and the list of everything |
| `app/src/view.rs` | The board, the bars, and where everything goes |
| `app/src/settings.rs`, `looks.rs`, `ground.rs` | The panel for look and controls, and what lies under the board in each look |
| `app/src/camera.rs`, `scene.rs` | Moving and zooming, and which things are drawn |
| `app/src/device.rs` | The browser: storage, files, other windows |
| `app/web/index.html` | What shows while the app loads, and when it can't |
| `app/web/files.js`, `work.js` | What is in pictures and files: on the device, and in a downloaded copy. `work.js` does the heavy part beside the page |
| [`crates/model`](../crates/model/) | Boards, pages, databases, undo, saving and merging (`keep.rs`, `merge.rs`), and reading old backups (`old.rs`). Plain Rust, no screen |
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
mkdir -p target/web/fonts && cp fonts/space-grotesk.woff2 target/web/fonts/ && cp web/* target/web/
```

Serve `target/web` with any web server and open it. It needs a browser with WebGPU.

## Test it

```bash
cargo test --manifest-path ../crates/model/Cargo.toml    # boards, pages, databases, undo, saving, merging
cargo test --lib                                         # the real screen, without a browser
```

To see a screen without a browser, draw it to a picture. `--script` plays taps and keys first:

```bash
cargo run --features picture --bin picture -- --snap board.png --size 1280x800 --settle
```

`BOARD` names a downloaded copy to open first, `ADDRESS` a place in it, such as `#graph` or `#page/<id>`, and `LOOK` a look, such as `Lamp`.

Text looks a little different in pictures than in a browser, which loads its own fonts.

## Looks

Choose one of seven under More > Look and controls. Everyone starts with Workbench.

| Look | What it is |
| --- | --- |
| Workbench | Coloured paper and tape on a green cutting mat, with dark tools |
| Paper | A bright desk with a dotted notebook ground and blue ink |
| Kopitiam | Cream paper on a floor of six-sided clay tiles, with dark wood around it |
| Blueprint | White lines on blue, with a yellow pencil |
| Lamp | A dark pegboard under a warm lamp that follows the pointer |
| Glass | Clear cards over slow fields of colour, far behind the board |
| Kracked | Black and green, with light coming out of cracks in the ground |

- **The choice stays in the browser,** under `kracked-bengkel.look`, for everyone who uses it. It isn't part of a board, and Undo leaves it alone. Other open windows follow. A name nobody knows gives Workbench, so never rename a look.
- **`web/index.html` reads it too,** so the loading screen and a phone's own bars match from the first moment. Its colours are a copy: change them there as well.
- **The board opens whole.** Rune draws the cards before the graphics chip is ready, but only the chip can draw what they lie on. The loading screen stays until the chip has drawn (Rune's mark `web.handover.done`), at most 4 seconds longer. When the chip is ready first, on a quick return, Rune makes no handover and there is no such mark: then it goes at once. So the background never comes in after the cards. When you move to a newer Rune, check that it still makes that mark.
- **Colours** are one table in `crates/kit-kd/src/theme.rs`, a column for each look. `lift`, `face`, `rim`, `over` and `glow` in `crates/kit-kd/src/lib.rs` make shadows, surfaces, edges, floating panels and lights from them. A button that lies on a card or a widget is filled with `soft`, so that the paper shows through. Use those, not a fill and a border of your own. A `memo` needs `look()` in what it depends on.
- **What lies under the board** is a small program for the graphics chip for each look, in `app/src/ground.rs`. It is only drawn again when the board or the lamp moves.
- **Only bars and panels blur what is behind them.** A blur for each of 200 cards would be too much for a phone.
- **Measured on 30 December 2026 with 200 things:** 60 frames a second swiping on a POCO F6 in every look, and 58 (Lamp), 56 (Glass) and 59 (Workbench) pinching, against 60 for the flat look the board had before. The download grew by 0.22 MB. With 200 widgets, on the same phone: 60 swiping in every look, and 55 (Lamp) to 58 (Glass, Workbench) pinching.
- **What is drawn has seven inks,** named, not coloured: each look mixes its own shade for the ground and for paper (`on_ground`, `on_paper` in `drawn.rs`). A line on a card in Workbench or Kopitiam is dark, beside it light.
- **Words stay readable:** a test in `ground.rs` mixes each colour with what can lie above and below it, and asks for 4.5 to 1 in every look.

## How fast and how large it is

On 29 December 2026, on a POCO F6 with 200 cards, notes and task lists: 59 to 60 frames a second while swiping and pinching, close by and zoomed out. With pages and databases, on 30 December 2026 on the same phone: 60 frames a second while scrolling a database of 12,000 records or a page of 400 parts, and writing or searching in them stays at 60 with a slower frame now and then. With 200 widgets on the board, 34 of them running timers, on the same day and phone: 60 frames a second while swiping, close by and zoomed out. The program is 6.1 MB compressed, of which the looks are 0.22 MB and the widgets and packs 0.04 MB. That is about 0.9 MB more than the [test board](../experiments/rune-board/README.md) it grew from. How to measure both is explained there. With 200 things, among them 40 arrows and 50 lines of 90 points drawn by hand, on 30 December 2026 on the same phone: 59 swiping, 58 pinching, 60 drawing and 58 erasing. Drawing and arranging added 0.07 MB to the download. Nobody has tried the new app on an iPhone yet.

## How saving works

The board is one piece of text in the browser's `localStorage`, under `kracked-bengkel.board`. It is saved 0.4 seconds after a change, and at once when the page closes or goes to the back.

- **It never writes over what it can't read.** A damaged board is put aside, the one from last time opens, and the damaged one can be downloaded from the More menu. A board from a newer version of the app is left alone.
- **Two windows don't undo each other.** Each saves on top of what the other saved, one thing at a time. If both rewrote the same words, both versions stay. Every save names the ones it grew from, so this also works when two windows save in the same instant.
- **It says so when it can't save**, because the browser is full or keeps nothing, and offers a download.

The format is `kracked-bengkel.board/1`, `/2` once there are pages or databases, `/3` once there is a widget on the board, `/4` once something is drawn or locked, or `/5` once there is a picture or a file on it, so that an older version of the app says the board is newer instead of dropping them. Boards saved with any of them have to open for good: `crates/model/src/file.rs` has tests with some that must never change.

A focus timer saves the moment it ends, not how much is left, so it goes on while the app is closed and shows the same on every device. A list from a database saves only which database and view it shows; the records stay where they are.

An arrow saves which things it joins and at which point it last ended, not its way, so it follows them on every device; without them it stays where it was. A line drawn by hand saves its steps in tenths of a point, without those that say nothing new: a line across the screen is about half a kilobyte.

### Pictures and files

The board only says which file lies where: its name, its size and the SHA-256 of what is in it. The same picture twice is one file. What is in it is kept in the browser's `IndexedDB` first, and only then does the board show it.

- **Made smaller first.** A photo is written anew at 2560 pixels at most, which also takes away where it was taken. Other pictures only when they are larger than that. What can't be opened as a picture is kept as it is, and only ever downloaded.
- **The program never holds a file,** only the pixels of pictures near the screen, about as large as they are seen: 96 MB of them at most, 48 MB on a phone.
- **250 MB are 250 MB of what the board shows** (`ROOM` in `crates/model/src/files.rs`). Whatever is taken off gives its room back at once and is deleted after 30 days, so Undo works. When there is no room, new files are refused and everything else goes on being saved.
- **A downloaded copy** of a board with files is a ZIP: `board.json`, and the files under their own names. Without files it is the one text it always was.

Measured on 30 December 2026 on a POCO F6 with 60 pictures of 2048 pixels and 106 other things: 59 to 60 frames a second while swiping, pinching and drawing. The download grew by 0.03 MB.

### Backups from the current app

`crates/model/src/old.rs` opens `bengkel.workspace/3` and `/4`. Pages and databases come over as they are, tasks and shop records become databases, and what someone wrote in the widgets of a page becomes a page beneath it. The widgets themselves and the assistant's chat stay behind. Everything is added to what is there, and opening the same backup twice brings it once.

## Keys

| Key | What it does |
| --- | --- |
| Arrow keys | Move the board, or go to the next thing in that direction |
| Page Down, Page Up | Next and previous thing |
| Enter | Pick up, then write |
| Escape | Stop writing, then let go |
| C, N, K | Add a card, a note, a task list |
| V, H | The pointer, the hand |
| T, S, A, L, F | Text, a shape, an arrow, a line, a frame. Enter puts one in the middle |
| P, M, E | The pen, the marker, the eraser |
| Shift + Enter | Pick up one more, or put it back |
| Ctrl + A | Pick up everything |
| P, not on the board | Add a page |
| B, G | Go to the board, or the graph |
| W | Write in the page that is open |
| Shift + arrow | Move the thing |
| Alt + arrow | Make it larger or smaller |
| Ctrl + D, Delete | Copy, remove |
| Ctrl + Z, Ctrl + Shift + Z | Undo, redo |
| + and −, 1, 0 | Zoom, full size, show everything |
