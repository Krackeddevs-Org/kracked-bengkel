# Rune test board

One real screen of Kracked Bengkel built with [Rune](https://github.com/anomalyco/rune): an endless
board with 200 cards, a note you type in and a task list, in KrackedDevs' look. It is a test, not the
product. It answers one question: is Rune good enough to rebuild the app in?

## The result, 29 December 2026

Rune can move and zoom this board smoothly on a phone, once the board is drawn with care. The download
misses its mark; that was accepted, with a loading screen that shows real progress. Browsers without
WebGPU get a short message instead of the board.

| Check | Mark | Result | |
|---|---|---|---|
| First load | 2 MB or less compressed | 5.2 MB for the program alone. Today's app is 1.4 MB when compressed | Missed |
| Moving and zooming, laptop | steady 60 frames a second | 113 to 162, at most 0.7% of frames late in any test | Passed |
| Moving and zooming, POCO F6 | steady 60 frames a second | 58 to 60, with a few late frames while pinching (just under 5% over 25 ms). Feels smooth by hand | Passed |
| Typing on a phone | autocorrect, copy and paste | works, checked by hand on the first version | Passed |
| Without WebGPU (laptop) | still usable | Rune's fallback runs at 8 to 30 frames a second, and zooming the whole board crashes the tab (3 of 3). `web/index.html` now says so before loading anything large | Missed |
| Screen reader and keyboard | every control reachable | all of them, each with a role and a name | Passed |

A first visit downloads 5.4 MB in all and shows the board after 7.0 seconds on 4G (9 Mbps) or 28.8 on
slow 4G (1.6 Mbps); today's app, compressed, needs 2.0 and 7.7. A second visit takes under a second,
as long as the host lets browsers keep the files (each once, measured on a laptop with a simulated line).

No iPhone was tried, and the screen reader check read what the browser hands to one rather than using
one by ear. Only nearby cards are on the page; each says its place ("5 of 200"), and the arrow keys
reach the rest.

## What made the phone fast

Frames a second on the POCO F6. The same cards as an ordinary web page (`measure/plain.html`) run at
60 in all four.

| | Moving | Pinching | Moving, whole board | Pinching, whole board |
|---|---|---|---|---|
| First version, built with `--size` | 52 | 37 to 41 | 16 to 18 | 22 |
| The same, built for speed | 59 | 42 | 29 | 24 |
| Only nearby cards, blocks when far away | 58 | 46 | 60 | 54 (*) |
| Lines instead of small text, softer picture | 60 | 58 | 60 | 60 |

(*) That test had a stretch with nothing to draw, corrected in the last row.

The last row is the same for the build made fully for speed and for the smaller one described below
(two runs). One of those runs had a single pause of 0.9 seconds in its first swipe; it did not come
back in the other run or in four more fresh loads, and its cause is not known.

- **Rune's own code was the limit, not the graphics chip.** It goes through every card on every
  frame, on screen or not, so `src/scene.rs` keeps only the cards near the screen.
- **`--size` makes that code slow.** `Cargo.toml` now builds the parts that run on every frame for
  speed and the rest for size. All for speed is 5.7 MB, all for size 4.4 MB.
- **Text is redrawn at each new size while pinching**, and that is work for the graphics chip. Cards
  drop their small text below about 60% zoom and all text below about 40%, and `web/index.html` draws at
  two dots per point on phones instead of three.

What did not help: `cache()` on every card (slightly slower), and Rune's split build (a 2.03 MB first
picture, but it crashed the tab on a slow line in 4 of 5 runs, or took 31 seconds to show anything).

## Ready-made controls: rune-kit

Rune comes with its own set of controls, rune-kit. `src/kit.rs` tries ten of them in KrackedDevs' look: a
text field, a picker with search, a row of choices, a slider, a switch, a checkbox, buttons, a menu, a
question and a short message. Build with `--features kit` to see them.

- **They take our look.** Colours, corners, sizes and movement come from one place, `kit()`.
- **They add 0.46 MB** compressed for all ten (5.30 to 5.75 MB).
- **They work without a mouse.** The picker searches and chooses by keyboard, Escape closes the question
  (24 of 24 times) and focus goes back to the button it came from. Each has a role and a name.
- **Their own sizes are made for a mouse,** 28 points or less, and their "off" edges are faint on a dark
  page. `kit()` sets 44 points and clearer edges. The row of choices is 40 and the slider's own area 24.
- **Two things to know.** Pop-ups fade in but do not grow: that needs Rune's `layer-effects`, which is
  off to keep the download small. And a screen reader can hear about a new question up to 0.9 seconds
  after it shows.

On the POCO F6 every control answers to touch, the keyboard opens and closes when it should, and the
page never zooms. The board still moves and zooms at 58 to 60 frames a second, the same as without them
(two runs with, one without). Two things had to be fixed there, both in `src/kit.rs`:

- A picker's list opened above its field when the phone's keyboard left too little room below, then
  jumped below it while typing, search box and all. A shorter list (132 points) fits below from the start.
- A finger on the settings panel moved the board behind it. `no_window_drag()` keeps the touch.

## The pinned Rune

Rune has no releases yet, so this test uses one exact commit, the newest one at the time whose own
checks had all passed:

```
0afe3b8a947495bd9be9127e78e17aeb714e9c4b
```

`Cargo.lock` starts from that commit's own lock file, so the other libraries are the ones Rune was
tested with.

## Build it

You need [rustup](https://rustup.rs), Python 3.11 or newer, and `wasm-bindgen` 0.2.129. Get a small
copy of Rune next to this repository (its full history is several hundred MB):

```sh
cd ..   # the folder that holds this repository
git init rune && cd rune
git remote add origin https://github.com/anomalyco/rune.git
git sparse-checkout set crates examples scripts tools skills docs themes .cargo assets perf www/app
git fetch --depth 1 --filter=blob:none origin 0afe3b8a947495bd9be9127e78e17aeb714e9c4b
git checkout FETCH_HEAD
```

Then, from this folder:

```sh
bash ../../../rune/scripts/web-build.sh rune-board --size --out target/web
cp web/index.html target/web/ && cp -r fonts target/web/
```

Serve `target/web` with any static file server that compresses, on `localhost` or over HTTPS
(browsers only offer WebGPU there).

## How it works

- `src/camera.rs`: where the board is and how far it is zoomed. Both are live values, so moving
  the board never rebuilds the cards.
- `src/scene.rs`: which cards are drawn, and how much of each.
- `src/items.rs`: the cards, the note, the tasks, and which card an arrow key goes to.
- `src/theme.rs`: KrackedDevs' colours and type.
- `src/kit.rs`: the trial of rune-kit, left out unless you build with `--features kit`.
- `web/index.html`: the loading screen, the message without WebGPU or after a dropped connection, and
  the limit on sharpness for phones.
- `src/lib.rs`: what happens on input, and what it looks like.

Keys: Tab moves between parts. Arrow keys go from card to card, or move the board when the board has
focus. Shift and an arrow key moves a card. `+`, `-` and `0` zoom. On a phone, drag to move the
board, tap a card to pick it, then drag it.

## Licences

This test is GPL-3.0-or-later like the rest of the repository. Rune is MIT. The Space Grotesk font is
under the SIL Open Font License (`fonts/OFL-space-grotesk.txt`).

## Measuring it again

`measure/hand.js` runs inside the page (paste it in the console as `await (...)()`). It moves one or
two fingers once per frame and reports how evenly frames were drawn. Set `window.__boardFrames = []`
before the page loads, and use a fresh tab for each run. For the comparison, serve this folder and
open `measure/plain.html`. `?sharp=3` on the board's address draws at a phone's full sharpness.
