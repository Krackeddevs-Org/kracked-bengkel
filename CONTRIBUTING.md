# Contributing to Kracked Bengkel

Thank you for helping. Small fixes are as welcome as big ones. For a larger change, please open an issue first so we can agree on the direction before you spend time on it.

## Set up

You need [Node.js](https://nodejs.org) 22 or newer. Add [Python](https://www.python.org) 3.9 or newer to change the app, and [Rust](https://rustup.rs) 1.85 or newer to change the database engine.

```sh
git clone https://github.com/Krackeddevs-Org/kracked-bengkel.git
cd kracked-bengkel/classic
npm start
```

## Change the app

`classic/Bengkel.html` is the finished app in one file. Most of it is copied in from smaller files, so edit those and rebuild:

| To change | Edit |
| --- | --- |
| Widgets, pages, the board, databases | [classic/docs/widgets/](classic/docs/widgets) |
| Template packs | [classic/docs/template-packs/](classic/docs/template-packs) |
| Themes | [classic/web/theme.js](classic/web/theme.js) and [appearance.css](classic/web/appearance.css) |
| Homepage and kit gallery | [classic/site/](classic/site) |
| Everything else in the app | [classic/Bengkel.html](classic/Bengkel.html), outside the `pack-styles`, `pack-source` and `appearance` markers |

Then run `npm run build:workshop` and commit `Bengkel.html` with your change. If you edit between those markers by hand, the next build overwrites it.

Please keep the saved data as it is. People have backups in the `bengkel.workspace/3`, `bengkel.workspace/4` and `bengkel.kit/1` formats, and the browser storage names start with `bengkel`. The old name stays there on purpose.

## Work on the new app, or with an AI tool

[skills/kracked-bengkel/SKILL.md](skills/kracked-bengkel/SKILL.md) is a short guide to both versions of the app: what must never break, how we keep the new one fast on phones, and how to check a change. It is written for people and for AI tools alike.

## Test

Run these from `classic/`:

```sh
npm test
npm install --no-save --package-lock=false playwright@1.65.2
npx playwright install chromium webkit
npm run build:workshop
npm run test:browser
npm run test:landing
npm run test:gallery
```

`npm test` is quick and needs no extra packages. The others open real browsers with throwaway profiles. To run a few browser tests, add part of their names: `npm run test:browser -- pages sidebar`.

For the database engine, run `cargo test --locked` in `crates/records/`. To put a changed engine into the app, run `build-database.sh` there, then `npm run build:workshop`.

For the new app's boards, pages, databases, undo and saving, run `cargo test --locked` in `crates/model/`.

GitHub runs all of this on every pull request. It does not build the new app itself yet: run `cargo test --lib` in `app/` yourself, after its [README](app/README.md) has you set up.

## Sign off your commits

We use the [Developer Certificate of Origin](https://developercertificate.org). Signing off says that you wrote the change, or have the right to share it, under this project's licence. Add it with `-s`:

```sh
git commit -s -m "Fix the board on small screens"
```

That adds a line with the name and email from your Git settings, and both become public. If you would rather keep your email private, use the [noreply address](https://docs.github.com/account-and-profile/setting-up-and-managing-your-personal-account-on-github/managing-email-preferences/setting-your-commit-email-address) that GitHub gives you. Forgot to sign off? Run `git commit --amend -s` for the last commit.

## Licence of your work

What you add is shared under GPL-3.0-or-later. If you bring in code, fonts, icons or pictures by someone else, check that their licence allows it and add them to [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

Danial's own [Bengkel](https://github.com/enonforetsam/bengkel) is under the MIT License. His changes can come into this project. Changes made here can't go into his without the permission of the people who wrote them.

## Keep private things private

Use made-up data in issues, tests and screenshots. Please don't post real projects, backups, passwords or keys.
