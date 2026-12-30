---
name: kracked-bengkel
description: Work on Kracked Bengkel, KrackedDevs' open source workspace app (boards, notes, tasks, pages, databases). Use when changing the app in classic/, the database engine in crates/records/, or the Rune rebuild, and before reviewing a change to any of them.
---

# Kracked Bengkel

There are two versions of the app in this repository. Find out which one your change belongs to first.

| | Where | State |
|---|---|---|
| **Today's app** | `classic/`, plain JavaScript | What people use. Fix bugs and add features here. |
| **Database engine** | `crates/records/`, Rust | Used by today's app only. The new app's databases are in `crates/model/src/table.rs`. |
| **The new app** | `app/`, `crates/model/`, `crates/kit-kd/`, Rust and Rune | Being built. So far: the board, pages, databases, the graph, six widgets, four starter packs, drawing, pictures and files, saved in the browser. |
| **The Rune test** | `experiments/rune-board/`, Rust | The board we measured before starting. Leave it as it is. |

## Always

- **Never lose someone's work.** The saved formats (`bengkel.workspace/3`, `bengkel.workspace/4`,
  `bengkel.kit/1`, and `kracked-bengkel.board/1` to `/5` in the new app) and the browser storage names keep
  their names. Old files must keep opening.
- **The app contacts nobody.** No analytics, no fonts or scripts from other sites, no AI service. If a
  feature needs a server, open an issue first.
- **Every control works with a keyboard and a screen reader**, has a name, and shows when it has focus.
- **Check it at phone size** (390 by 844) and laptop size, and with reduced motion.
- **Use made-up data** in tests, issues and pictures. No real names, projects, keys or backups.
- **Anything you bring in** (code, fonts, icons, pictures) needs a licence that fits GPL-3.0-or-later and
  a line in `THIRD-PARTY-NOTICES.md`. No licence means you can't use it.
- **Sign off commits** (`git commit -s`), as `CONTRIBUTING.md` explains.

## Today's app

`classic/Bengkel.html` is built from smaller files. Edit those, never the built parts: the table in
`CONTRIBUTING.md` says which. From `classic/`:

```sh
npm start                 # http://127.0.0.1:4173
npm run build:workshop    # after editing widgets, packs or themes; commit Bengkel.html with your change
npm test                  # quick, nothing to install
npm run test:browser      # needs Playwright, see CONTRIBUTING.md
```

## The new app

[Rune](https://github.com/anomalyco/rune) draws the whole interface with the graphics chip. It has no
releases yet and changes every day, so we use one exact commit, named in `app/README.md` with the build
steps and a table of what is in which file.

### Where a change belongs

- **What a board is, undo, saving and merging:** `crates/model`. Plain Rust with no screen, so test it there.
- **Colours, type, icons and controls:** `crates/kit-kd`.
- **What the app does:** `app/src/state.rs`. Everything that changes the board goes through `Board`, or it
  can't be undone, and through `State::changed`, or it isn't saved.
- **Where someone is:** `app/src/places.rs`. A new place needs an address there, or Back and reload lose it.
- **A widget:** what it keeps in `crates/model/src/widget.rs` (and how two devices' changes join in `merge.rs`),
  what happens in `app/src/widgets.rs`, what it looks like in `widget_view.rs`. One that moves by itself, like the
  timer, moves `Live` values and lays nothing out again.
- **A starter pack:** `crates/model/src/packs.rs`. It only adds, and its databases come empty.
- **Something drawn:** what it keeps in `crates/model/src/drawn.rs`, the tools in `app/src/draw.rs`, what it looks like
  in `drawn.rs`. Its colour is an `Ink`, never a colour value: every look has its own. Lines are found by how close the
  pointer is (`line_at`), so their rectangle must not take presses from what lies under it.
- **Pictures and files:** the board keeps only their names (`crates/model/src/files.rs`), `app/web/files.js` what is in
  them. A file is on the device before the board shows it, and nothing is ever opened that isn't a picture.
- **What it looks like:** `app/src/things.rs` for what lies on the board, `pages.rs`, `table_view.rs`, `side.rs`,
  `graph.rs` and `list.rs` for the places, `app/src/view.rs` for the bars and where everything goes.
- **A bar that comes or goes over the board:** count it in `State::cover`, or new things are shown under it.

A change to what is saved needs a new test in `crates/model/src/file.rs` that opens a board from before it.

### Look things up in our Rune, not from memory

In order, inside your copy of Rune at that commit:

1. `skills/rune/SKILL.md`, Rune's own skill. Read it first.
2. The code in `crates/`, which wins over any guide.
3. `docs/api-index.md` and `docs/kit-api-index.md`: every public function. Search them, don't read them
   through.
4. `WEB.md` for anything about the browser, `docs/kit-theming.md` for the look of controls.

Guides and skills from elsewhere are written for other versions. Do not paste from them.

### Moving to a newer Rune

One change that does only that: the new commit in the README, a fresh `Cargo.lock`, and every
measurement below run again. Pick a commit whose own checks passed.

### Keep it fast on a phone

A mid-range Android phone should draw 60 frames a second while a board of 200 cards moves and zooms.
These are the things that got us there, each measured:

- **Rune goes through every element on every frame, on screen or not.** Put only what is near the
  screen on the page (`app/src/scene.rs`), and keep each card's place in the list for screen readers with
  `position_in_set`.
- **Movement never rebuilds the view.** Pan and zoom are `Live` values. Handlers that only move them end
  with `tx.live_only()`. When other cards must appear, use `tx.instant()`.
- **What scrolling and the right button do is each person's choice,** kept in the browser (`app/src/hands.rs`); the
  graph of pages follows it too. Taking a moment to get somewhere belongs to `Camera` (`go`, `turn`, `travel`), never to
  a spring of your own.
- **What is being drawn or pulled is one `LiveShape`** (`Draw::live`), drawn again for each movement without touching the
  view. Only when the hand lets go does it become a thing on the board. An element that is being dragged has to stay in
  the view until then, or the drag ends: make it invisible instead.
- **Less detail when far away.** Below about 60% zoom, soft lines replace small text; below about 40%,
  cards are plain blocks. Text is redrawn at every new size, so it is the most expensive thing to zoom.
- **Wrap what rarely changes in `memo`,** with a version that covers everything it shows.
- **Long lists draw only the rows near the screen** (`virtual_rows`), and what they show is worked out once per
  change (`Look` in `app/src/places.rs`), never while drawing.
- **Never judge speed from a build made only with `--size`.** It slows the parts that run on every frame.
  `Cargo.toml` builds those for speed (`opt-level = 3`) and the rest small. A new Rune crate that works
  on every frame belongs in that list.
- **Draw at two dots per point on phones,** not three (`app/web/index.html`).
- `cache()` on every card did not help, and Rune's `--split` build crashed on slow lines. Measure again
  before trying either.

### Keep the download small

The program is about 6.2 MB compressed, which is already a lot. Say what a change
adds. Leave Rune's default features off and switch on only what you use. Keep `jspi` off: it shuts out
iPhones before iOS 27.

### Starting, and browsers that can't

`app/web/index.html` is our own page around the app. Keep these working:

- progress that follows the real download, and a message when the line drops;
- a check for WebGPU **before** anything large is fetched. Rune's fallback without it runs at 8 to 30
  frames a second and can crash the tab, so we show a short message instead.

### Look and feel

Seven looks to choose from: Workbench (the first), Paper, Kopitiam, Blueprint, Lamp, Glass and Kracked. Check a
change in all of them. Colours, type and springs live in `crates/kit-kd/src/theme.rs`, a column for each look (Workbench
and Kopitiam have a second one, for the dark bars around the board); use those names, not new numbers. `green()` is what
matters most in a look and isn't always green: use `leaf()` where green means something. Surfaces, edges, shadows and
floating panels come from `face`, `rim`, `lift`, `over`, `soft` and `chip_fill` in `crates/kit-kd/src/lib.rs`.

The grounds are drawn on the graphics chip in `app/src/ground.rs`, one small program for each look. A new one must also
draw the patterns people can choose (`patterned`), stay calm when zoomed out, and be added to `app/web/index.html`.

- Space Grotesk for headings, Inter for everything else.
- Controls are at least 44 points tall. Hover, press and focus all show, and move with a spring.
- No plain browser controls, and no coloured bar along one edge of a card. Use a raised or tinted
  surface, or a small tag.
- Text needs a contrast of 4.5 to 1. Never say something with colour alone.
- Words are short and plain: what happened, and what to do next.

### Controls: start from rune-kit

Before you draw a control yourself, look for it in Rune's own set, rune-kit. It has pickers with search,
menus, dialogs, tabs, tables and more, with the keyboard and screen reader work done.
`experiments/rune-board/src/kit.rs` shows ten of them in our look.

- Take the look from `kit()`. Don't style one control on its own: fix `kit()`, so all of them follow.
- Build what floats (menus, pickers, dialogs, messages) into the `layer` list and end the view with
  `rune_kit::root(page, layer)`.
- Keep `default-features = false`, and add only the parts you use.
- On a phone the keyboard takes away more than a third of the page. A picker's list has to fit in what is
  left (`max_height`), or it changes sides while people type.
- A browser shows its own menu in a text field only when nothing around the field drags with the right button, so what
  is being written in must not lie inside something that does (`view.rs`, `bare`).
- Menus under the right button are in `app/src/menus.rs`. Give a thing a long press too (`menus::held`): Safari on an
  iPhone never says that a finger rests.
- Give a panel that floats over the board `no_window_drag()`, or a finger on it moves the board.
- Draw your own only when rune-kit has nothing that fits, such as the board and its cards.

### Check it before you say it works

- `cargo test` in `crates/model`, and `cargo test --lib` in `app/`, which uses the real screen without a
  browser: presses, drags, typing, saving and opening again.
- Open the built page and look at it, at both sizes. That it compiles proves nothing about how it looks.
- Read the accessibility tree: every control has a role, a name and its state. Then use the change with
  Tab, the arrow keys, Enter and Escape only.
- Type in the fields on a real phone: suggestions, autocorrect, copy and paste.
- Measure speed on a real phone with a release build and `experiments/rune-board/measure/hand.js`, in a fresh tab
  for each run.
  A laptop, or a browser pretending to be a phone, hides every problem we had.
- **Is your code really in the build?** Cargo can reuse an old result when two folders hold a package of
  the same name and share a target folder. If a build ends in under a second, compare the files.

Say what you tried and on which device, and what you did not. Nobody has tried the Rune screen on an
iPhone yet.
