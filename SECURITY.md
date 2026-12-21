# Security

Please don't open a public issue for a security problem. [Report it privately](https://github.com/instylevii/exile-workbench/security/advisories/new) instead.

Only the latest release gets fixes.

## What the app can access

- **Clipboard:** read only after you copy something while PoE 2 is the active window.
- **Files:** its own settings and saved gear, the data folder if you choose one, and the PoB2 save file if you choose one (read only).
- **Network:** GitHub, to check for and download updates (turn automatic checks off in **Settings**), and pobb.in, to fetch a build when you import its link. Export codes are read on your PC.

Updates are signed. The app refuses any update that doesn't match the public key in `src-tauri/tauri.conf.json`.
