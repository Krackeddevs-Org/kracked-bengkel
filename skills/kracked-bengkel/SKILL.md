---
name: kracked-bengkel
description: Work on Kracked Bengkel, KrackedDevs' open source workspace app (boards, notes, tasks, pages, databases). Use when changing the app in classic/, the database engine in crates/records/, or the Rune rebuild, and before reviewing a change to any of them.
---

# Kracked Bengkel

There are two versions of the app in this repository. Find out which one your change belongs to first.

| | Where | State |
|---|---|---|
| **Today's app** | `classic/`, plain JavaScript | What people use. Fix bugs and add features here. |
| **Database engine** | `crates/records/`, Rust | Used by today's app, and later by the new one. |
| **The new app** | `app/`, `crates/model/`, `crates/kit-kd/`, Rust and Rune | Being built. So far: one board with cards, notes and task lists. |
| **The Rune test** | `experiments/rune-board/`, Rust | The board we measured before starting. Leave it as it is. |

## Always

- **Never lose someone's work.** The saved formats (`bengkel.workspace/3`, `bengkel.workspace/4`,
  `bengkel.kit/1`, and `kracked-bengkel.board/1` in the new app) and the browser storage names keep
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
- **What it looks like:** `app/src/things.rs` for what lies on the board, `app/src/view.rs` for the rest.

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
- **Less detail when far away.** Below about 60% zoom, soft lines replace small text; below about 40%,
  cards are plain blocks. Text is redrawn at every new size, so it is the most expensive thing to zoom.
- **Wrap what rarely changes in `memo`,** with a version that covers everything it shows.
- **Never judge speed from a build made only with `--size`.** It slows the parts that run on every frame.
  `Cargo.toml` builds those for speed (`opt-level = 3`) and the rest small. A new Rune crate that works
  on every frame belongs in that list.
- **Draw at two dots per point on phones,** not three (`app/web/index.html`).
- `cache()` on every card did not help, and Rune's `--split` build crashed on slow lines. Measure again
  before trying either.

### Keep the download small

The program is about 5.2 MB compressed, which is already a lot. Say in your pull request what a change
adds. Leave Rune's default features off and switch on only what you use. Keep `jspi` off: it shuts out
iPhones before iOS 27.

### Starting, and browsers that can't

`app/web/index.html` is our own page around the app. Keep these working:

- progress that follows the real download, and a message when the line drops;
- a check for WebGPU **before** anything large is fetched. Rune's fallback without it runs at 8 to 30
  frames a second and can crash the tab, so we show a short message instead.

### Look and feel

KrackedDevs' dark look. Colours, type and springs live in `crates/kit-kd/src/theme.rs`; use those names, not new
numbers.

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
