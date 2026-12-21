# Agent Rules: Exile Workbench

A Windows desktop toolkit for Path of Exile 2: Tauri 2, Rust, and plain TypeScript with Vite.
These rules are for every AI assistant. Change them here, not in tool-specific files.

## Layout

| Path | Contents |
|---|---|
| `src-tauri/core/` | Item parsing and comparison rules. Pure Rust: no UI, OS or file access |
| `src-tauri/src/lib.rs` | App setup, clipboard watcher, tray, commands |
| `src-tauri/src/data.rs` | The only code that touches the user's data folder |
| `src-tauri/src/windows.rs` | Showing windows without taking focus from the game |
| `src/` | Interface: `main.ts` (window), `popup.ts` (overlay), `report.ts` (shared) |

## Data folder contract

The user's notes are in a separate folder, chosen in Settings (the maintainer uses a private repo, `poe2-helper`). Changing this breaks existing folders.

- `notes/character.md`: read only. Uses the `Fire/Cold/Lightning/Chaos res` table rows.
- `notes/gear/<slot>.txt`: read and write. Raw item text as copied from the game.
- `notes/current-build.md`: written on each PoB2 sync, for AI assistants to read.

The PoB2 build file (chosen per PC) is read only. When set, it replaces `character.md` and `notes/gear/`, except for weapons: PoB2 doesn't save weapon damage.

## Rules

- **Follow [GGG's third-party rules](https://www.pathofexile.com/developer/docs#policy):** read the clipboard only, once per copy, and only while the game is the active window. Never send input to the game, read its memory or automate play.
- **Never take focus from the game** when showing results.
- Don't use GGG's undocumented endpoints or another app's OAuth client. Direct character sync needs our own registered client.
- New rules go in `core` with a test. Real item text makes the best test case.
- Item text is untrusted: show it with `textContent`, never `innerHTML`.
- Don't guess game numbers or item formats. Ask for a real copied item.
- The app only goes online for updates (`updates.rs`). Never install one without a click.
- Credit code or data taken from other projects in `THIRD-PARTY.md`.
- This repo is public: no real names, emails, PC paths, keys or personal builds in code, tests or commits.
- Keep dependencies few, and ask before adding one.

## Commands

- `npm test`: rules tests
- `npm run tauri dev`: run the app with live reload
- `npm run tauri build`: build the installer into `src-tauri/target/release/bundle/nsis/`

To test without touching real settings, set `EXILE_WORKBENCH_CONFIG` to a scratch folder. Set `EXILE_WORKBENCH_ANY_WINDOW=1` to accept copies from any window, not just the game.

## Releasing

Set the same version in `package.json`, `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`, add it to `CHANGELOG.md`, commit, then push a matching tag such as `v0.2.0`. GitHub builds the installer, signs it and publishes `latest.json`, which installed copies read.

Signing needs the repo secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Its public half is `pubkey` in `tauri.conf.json`. Never replace that key: installed copies would refuse every later update.
