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

The user's notes are in a separate repo (`poe2-helper`), chosen in Settings. Changing this affects both repos.

- `notes/character.md`: read only. Uses the `Fire/Cold/Lightning/Chaos res` table rows.
- `notes/gear/<slot>.txt`: read and write. Raw item text as copied from the game.

## Rules

- **Stay within what the game allows:** read the clipboard only. Never send input to the game, read its memory or automate play.
- **Never take focus from the game** when showing results.
- New rules go in `core` with a test. Real item text makes the best test case.
- Item text is untrusted: show it with `textContent`, never `innerHTML`.
- Don't guess game numbers or item formats. Ask for a real copied item.
- Keep dependencies few, and ask before adding one.

## Commands

- `npm test`: rules tests
- `npm run tauri dev`: run the app with live reload
- `npm run tauri build`: build the installer into `src-tauri/target/release/bundle/nsis/`

To test without touching real settings, set `EXILE_WORKBENCH_CONFIG` to a scratch folder.

## Releasing

Set the same version in `package.json`, `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`, commit, then push a matching tag such as `v0.2.0`.
