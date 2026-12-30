<h1 align="center"><img src="classic/docs/banner.png" alt="Kracked Bengkel. Your workspace in one HTML file." width="100%"></h1>

Kracked Bengkel is a workspace you can run yourself. It has pages, notes, databases, an infinity board and a library of widgets, and it works offline without an account. *Bengkel* is Malay for workshop.

It started as [Bengkel](https://github.com/enonforetsam/bengkel) by [Danial Alias](https://github.com/enonforetsam). The [KrackedDevs](https://krackeddevs.com) community looks after this version, and you are welcome to try it and help.

![A launch workspace with campaign results, a social calendar and sales leads](classic/docs/workspace.png)

## Try it

**The quick way:** [download the app](https://github.com/Krackeddevs-Org/kracked-bengkel/raw/refs/heads/main/classic/Bengkel.html), save it, and open it in your browser. That one file is the whole app.

**The full site**, with the homepage, kit gallery and emoji packs, needs [Node.js](https://nodejs.org) 22 or newer:

```sh
git clone https://github.com/Krackeddevs-Org/kracked-bengkel.git
cd kracked-bengkel/classic
npm start
```

Then open [127.0.0.1:4173](http://127.0.0.1:4173/). There is nothing to install and no key to add.

Your work stays in your browser on your device. Before you change browser or clear its data, choose **Data & kits → Download backup**. Backups from Danial's Bengkel open here too.

## What is in this repository

| Folder | What it holds |
| --- | --- |
| [classic/](classic) | The app you can use today, in plain JavaScript. Start with the [user guide](classic/docs/workshop-guide.md). |
| [crates/records/](crates/records) | The database engine, in Rust. The app runs it as WebAssembly. |
| [app/](app) | The new app, being built in Rust: an endless board with drawing, pictures and widgets, pages and databases beside it, and seven looks. |
| [crates/model/](crates/model), [crates/kit-kd/](crates/kit-kd) | What the new app is made of: boards and saving, and our look. |
| [experiments/rune-board/](experiments/rune-board) | A test of the new interface: one board, built with Rune, and what we measured. |
| [skills/kracked-bengkel/](skills/kracked-bengkel/SKILL.md) | A short guide for working on the app, for people and AI tools. |

## What comes next

We are rebuilding the app in Rust, with an interface made in [Rune](https://github.com/anomalyco/rune). Rune is still experimental, so we [tested it on one board first](experiments/rune-board). It moves smoothly on a mid-range Android phone. The first visit is a bigger download than today, and it needs a browser with WebGPU. You can build it yourself from [app/](app), and it can already do most of what you need for daily work:

- **An endless board** with cards, notes, task lists, text, shapes, arrows, frames, a pen, pictures and files. The wheel zooms, the right button moves the board, and you can change both.
- **Pages and databases** beside it, with links, a graph, and four views: table, board, calendar and list.
- **Six widgets and four starter packs**, and frames you can present in full screen.
- **Seven looks,** from a green cutting mat to a floor of clay tiles.
- **Backups from the app in `classic/`** open in it.

![The new board: a frame with a card, shapes joined by arrows, and lines drawn by hand](app/docs/board.webp)

Everything stays in your browser. There is no account and no server in this repository. The app in `classic/` stays here and keeps working until the new one can do the same things.

## What is different from Bengkel

- **Agent runs** and **Design with AI** are not here. Design with AI relies on a compiled file whose source isn't in the original repo, and the files Agent runs was built from aren't there either.
- The board now checks for overlaps in [plain JavaScript](classic/docs/widgets/board-check.js) instead of a compiled file.
- The app never contacts a server or an AI service. **Ask Bengkel** plans with built-in rules on your device.

## Help out

Read [CONTRIBUTING.md](CONTRIBUTING.md) to get set up. To report a bug or suggest an idea, [open an issue](https://github.com/Krackeddevs-Org/kracked-bengkel/issues/new/choose). For a security problem, follow [SECURITY.md](SECURITY.md) instead.

## Licence

Kracked Bengkel is free software under the [GNU General Public License](LICENSE), version 3 or any later version (`GPL-3.0-or-later`).

Commits up to and including `073fef8` are Danial Alias's work under the [MIT License](LICENSES/MIT-Bengkel.txt). The GPL applies from the first commit after that. Fonts, icons and libraries by other people keep their own licences, listed in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
