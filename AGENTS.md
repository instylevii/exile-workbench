# Agent Rules: Exile Workbench

A Windows desktop toolkit for Path of Exile 2: Tauri 2, Rust, and plain TypeScript with Vite.
These rules are for every AI assistant. Change them here, not in tool-specific files. `CLAUDE.md` only points here, and tools such as Antigravity read this file directly. Keep it under 24,000 bytes, because Antigravity cuts off the rest.

## Starting out

1. Set up the project as the [README](README.md#development) describes: Rust, Node.js, the Visual Studio C++ Build Tools, then `npm install`.
2. Work on the release branch (now `next-release`), and check `git status` and `git log` first: another assistant may have left work there.
3. The Unreleased part of `CHANGELOG.md` lists what has changed since the last release.

Anything the next assistant needs to know belongs in this repo, not only in one assistant's memory. Private notes don't: the repo is public.

## Layout

| Path                                                 | Contents                                                                                                                                                                 |
| ---------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `src-tauri/core/`                                    | Item parsing and comparison rules. Pure Rust: no UI, OS or file access                                                                                                   |
| `src-tauri/src/lib.rs`                               | App setup, clipboard watcher, tray, commands                                                                                                                             |
| `src-tauri/core/src/trade.rs`                        | Price checks: what to search the trade site for                                                                                                                          |
| `src-tauri/core/src/estimate.rs`, `listing.rs`       | Price checks: estimating a price, and reading the items in listings                                                                                                      |
| `src-tauri/core/src/market.rs`                       | Price checks: matching currency and uniques to poe.ninja's prices                                                                                                        |
| `src-tauri/src/prices.rs`                            | Price checks: searching the trade site within its limits                                                                                                                 |
| `src-tauri/src/titlebar.rs`                          | The title bar's buttons and snap layouts                                                                                                                                 |
| `src-tauri/src/ninja.rs`                             | Price checks: going prices and exchange rates, from the prices GitHub collected                                                                                          |
| `src-tauri/core/data/weapons.tsv`                    | Weapon damage by type, made by `scripts/weapons.mjs`                                                                                                                     |
| `src-tauri/core/data/mods.tsv`, `bases.tsv`          | Modifier tiers and item types, made by `scripts/mods.mjs`                                                                                                                |
| `src-tauri/core/data/trade.tsv`, `trade-filters.tsv` | Every modifier, category and filter the trade site can search for, made by `scripts/trade.mjs`                                                                           |
| `src-tauri/src/characters.rs`                        | Adding and switching characters                                                                                                                                          |
| `src-tauri/src/data.rs`                              | With `characters.rs`, the only code that touches the data folder                                                                                                         |
| `src-tauri/template/`                                | The files an AI assistant needs, added to the data folder. Its `AGENTS.md` is for players' assistants, not for this repo                                                 |
| `src-tauri/src/assistant.rs`                         | Prices and the trade guide in the data folder, for AI assistants                                                                                                         |
| `scripts/prices.mjs`, `.github/workflows/prices.yml` | Collecting poe.ninja's prices for everyone, about hourly, on the `prices` branch. GitHub skips most scheduled runs, so `service/` starts it from Cloudflare, on the hour |
| `src-tauri/src/import.rs`                            | Importing from import codes, and pobb.in and poe.ninja links                                                                                                             |
| `src-tauri/src/updates.rs`                           | Checking for and installing updates                                                                                                                                      |
| `src-tauri/src/windows.rs`                           | Showing windows without taking focus from the game                                                                                                                       |
| `tests/app/`                                         | Tests that run the real app                                                                                                                                              |
| `src/`                                               | Interface: `main.ts` (window), `popup.ts` (overlay), `menu.ts` (tray menu), `report.ts`, `prices.ts` and `item.ts` (shared)                                              |

## Data folder contract

By default this is `Exile Workbench` in Documents. Users can choose their own in Settings. Versions up to 0.3.0 used `data` next to the app's settings: its characters are copied over once. Changing this breaks existing folders.

Each character has a folder, `characters/<name>/`, and `characters/active.txt` names the one being played. The list of characters is whatever folders are there. In each:

- `notes/current-build.xml`: the imported build. The app's only copy.
- `notes/gear/<slot>.txt`: read and write. Raw item text as copied from the game.
- `notes/gear/changed.txt`: the slots changed in the app since the build was imported.
- `notes/current-build.md`: a summary, written when the build or gear changes, for AI assistants to read.
- `notes/character.md`: read only. Uses the `Fire/Cold/Lightning/Chaos res` table rows.
- `guides/`: for the player and their assistant. The app doesn't read it.

In the top folder, for every character, the app replaces the files in `prices/` (poe.ninja's prices, see `assistant.rs`) and `trade/` (how to search the trade site, with its lists). Assistants only give players links to searches: they never search themselves. The same goes for the player's stash: the player opens the search and copies items over. The app doesn't scan it.

Folders chosen in 0.3.0 and earlier have one character straight in the data folder, with the same `notes` inside. It stays there and keeps working (the maintainer's private repo, `poe2-helper`, is one).

When there is a build, it replaces `character.md` and `notes/gear/`, except for:

- slots in `changed.txt`. One without a saved item is empty
- a saved copy of the same weapon, because builds don't include weapon damage and ours is an estimate

The files in `src-tauri/template/` are added to the default folder, and to any other when it is chosen, so that any AI assistant can work there. Files the player changed are never replaced. `AGENTS.md` and `README.md` are brought up to date if they are still exactly as an older version added them: when changing those two, add the released text to `template/old/` and `OLD` in `data.rs`. The app owns the build and gear, and the assistant owns `character.md` and `guides/`: each thing has one writer, so don't store it twice.

## Names

Use one name for each thing, in the app, its messages and the docs:

- **import code**: the text PoB2 generates to share a build. Not "export code" or "build code".
- **data folder**: where gear is saved.
- **Overlay**, **Overlay and App** and **App**: where item results show, in Settings and the tray. The code calls the overlay `popup`.
- **Set as …**: the button that saves an item as the one you're wearing.

Use Title Case for headings, setting names, options, buttons and menu items. Use sentence case for sentences, such as notes and messages.

## Interface text

The README and other public docs use the same tone. Keep the README a general overview, and put details in `docs/guide.md`.

- **Show the maintainer the exact wording first**, with the old wording next to it, and wait for approval before adding or changing any text users see: labels, helper text, placeholders, tooltips, messages and errors.
- Write in a formal, neutral tone: "and" rather than "&", no contractions, chatty phrases or exclamation marks.
- Less is more. Add helper text only for what the name and options don't already say, and keep it to one short, direct phrase. Most settings need none.

## Design patterns

Use these everywhere, so the overlay, History, Gear and Settings look like one app:

- **Answer first:** a panel starts with its verdict or price in large text (`.answer`), then why, then the details in grey.
- **One set of columns:** tables use `.table`: kind, name, numbers, then tier or change. Headings come from `sectionHeading`, which names the number columns. A minimum is always under Min.
- **On or off:** a switch in Settings, where changes apply at once. In a price check, buttons for what is about the item (blue outline when on), with its number to change inside, and checkboxes for modifiers. One that is off keeps its number, in grey.
- **Badges** (`.badge`) for states such as Corrupted, Fractured or Outlier.
- **Grey, never faded:** use `--muted` for what is off. Text keeps a contrast of 4.5:1, and is at least 12px, or 14px in semibold.
- **Colour is never the only sign:** pair it with a word, a heading or ⚠.
- Semibold, not bold. Do not confirm a setting that was changed: the control shows it.

## Rules

- **Follow [GGG's third-party rules](https://www.pathofexile.com/developer/docs#policy):** read the clipboard only, once per copy, and only while the game is the active window. The one other read is when the user right-clicks the Import Code box. While the overlay is open it may claim Esc and watch for clicks. Clicks on a price check stay in the overlay. Never block other clicks or any other key, except while the player types in the overlay. Never send input to the game, read its memory or automate play.
- **Never take focus from the game** when showing results or when the overlay is clicked. The one exception is a click on a box to type in, and the game gets the keyboard back straight after. Don't use Tauri's `set_focus()` on the overlay: it can press Alt, which the game would receive.
- The trade site's API (`/api/trade2`) is the only undocumented GGG endpoint to use, and only from `prices.rs`: for a search the player clicked, never just because an item was copied, always through its rate limiter, and with the app's own user agent. The one exception is `npm run trade`, which GitHub runs once for each release to read the site's two lists of filters and modifiers. The app itself never does. Never search in the background, and never message sellers or buy anything. Don't use another app's OAuth client. Direct character sync needs our own registered client.
- Keep trade site searches simple and easy to read. Optimize one only when there is a reason, such as the site refusing it as too complex, and never in a way that breaks easily when the site changes. Cheap habits are fine: "and" rather than "count" when everything is needed, and no filters that can't matter.
- New rules go in `core` with a test. Real item text makes the best test case.
- Item text is untrusted: show it with `textContent`, never `innerHTML`.
- Don't guess game numbers or item formats. Ask for a real copied item.
- The app only goes online for updates (`updates.rs`), for the data folder's prices once a league is chosen and Price Check is on (`ninja.rs`, at most every 15 minutes, from this repo's `prices` branch), for trade site prices once a league is chosen (`prices.rs`, which also lists the leagues when Settings opens with Price Check on), and for a pobb.in or poe.ninja link the user just pasted (`import.rs`). Never get prices from poe.ninja in the app: its [API rules](https://poe.ninja/docs/api) ask desktop apps to go through their own backend, which is the `prices` branch here. Its prices change about hourly, so don't collect them more often. Check a site's terms before adding it: Maxroll's don't allow automated downloads without permission. Never install an update without a click, and never fetch builds in the background.
- Credit code or data taken from other projects in `THIRD-PARTY.md`.
- This repo is public: no real names, emails, PC paths, keys or personal builds in code, tests or commits.
- Use the latest stable version of tools and libraries, and look it up rather than rely on memory. Say so first when an older one is the better choice.
- Follow the operating system's own guidelines for everything it shows, such as the title bar, tray and startup entry. Keep Windows-only code separate, so that a macOS version stays possible.
- Keep dependencies few, and ask before adding one. Playwright and Biome are only for development and aren't shipped.
- `rust-toolchain.toml` and `.node-version` set the Rust and Node.js versions, here and on GitHub. Dependabot proposes new Rust versions; move Node.js to each new long-term release by hand.

## Commands

- `npm run format`: formats every file, and sorts imports
- `npm run check`: builds the interface, and checks formatting and code with [Biome](https://biomejs.dev), rustfmt and Clippy
- `npm test`: rules tests, which also run on Linux
- `npm run test:rust`: all Rust tests
- `npm run test:app`: builds the app and tests it, offline
- `npm run test:all`: all of the above
- `npm run test:live`: one search on the real trade site
- `npm run tauri dev`: run the app with live reload
- `npm run tauri build`: build the installer into `src-tauri/target/release/bundle/nsis/`

To try it without touching real settings, set `EXILE_WORKBENCH_CONFIG` to a scratch folder. Set `EXILE_WORKBENCH_ANY_WINDOW=1` to accept copies from any window, not just the game. In debug builds, `EXILE_WORKBENCH_SITES` sends every website request except updates to another server, and `EXILE_WORKBENCH_TEST_PORT` lets Playwright connect.

## Commits

Commit at natural points as the work goes, on the release branch (now `next-release`), once the tests for that change pass. Never merge into `main` until the maintainer says so.

## Which tests to run

Save builds and full test runs for a finished batch of changes, not each one. While working, run only the quickest check that covers the change, such as `npm test` for item rules. Build a copy for the maintainer to try when they ask, or when a batch is ready.

Run only what the change needs. Everything runs before a release.

| Change                                      | Run                                               |
| ------------------------------------------- | ------------------------------------------------- |
| Wording, docs                               | `npm run check`                                   |
| Layout, styles                              | The same, and a look at the screen                |
| Rules, saved data                           | `npm run check` and `npm run test:rust`           |
| Windows, settings, item views, price checks | `npm run check` and `npm run test:app`            |
| A release                                   | `npm run test:all`, then `npm run test:live` once |

`test:app` runs the real app with [Playwright](https://playwright.dev), against stand-ins for the trade site, the `prices` branch and pobb.in (`tests/app/sites.mjs`). It never reaches the real ones, but it uses the clipboard and briefly shows the overlay. GitHub runs everything except `test:live` on each push to `main` and `next-release`, and again before a release is built.

Live searches count against the maintainer's own trade site limit. Say so before running any outside a release, use as few as possible, and never repeat them just to be sure.

## After a game patch

Update Path of Building 2, run `node scripts/weapons.mjs "<PoB2 folder>"` and `node scripts/mods.mjs "<PoB2 folder>"`, and check the changes in `src-tauri/core/data/`. The trade site's lists are updated by the next release.

## Releasing

1. Run `npm run test:all`.
2. Run `npm run test:live`.

Set the same version in `package.json`, `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`, add it to `CHANGELOG.md`, commit, then push a matching tag such as `v0.2.0`. GitHub updates the trade site's lists, runs the tests, builds the installer, signs it and publishes `latest.json`, which installed copies read.

The lists tell the app everything the trade site can search for. The release job's log shows what was new or gone; the repo's own copy stays as it was. The release fails if the site has a kind of gear the app doesn't know, or no longer has something the app uses: fix that first. If the site refuses the two requests, the job warns and uses the repo's copy: don't work around it, and don't use another project's copy.

Signing needs the repo secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Its public half is `pubkey` in `tauri.conf.json`. Never replace that key: installed copies would refuse every later update.
