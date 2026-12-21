# Security

Please don't open a public issue for a security problem. [Report it privately](https://github.com/instylevii/exile-workbench/security/advisories/new) instead.

Only the latest release gets fixes.

## What the app can access

- **Clipboard:** read only after you copy something while PoE 2 is the active window, or when you right-click the **Import Code** box to paste.
- **Keyboard and mouse:** only while the overlay is open, to close it. The app checks Esc and the mouse buttons. PoE 2 doesn't get Esc while the overlay is open. Nothing is recorded or sent.
- **Files:** its own settings and saved gear and imported build, and the data folder if you choose one.
- **Network:** GitHub, to check for and download updates (turn automatic checks off in **Settings**), and pobb.in or poe.ninja, to fetch a build when you import its link. Import codes are read on your PC.

Updates are signed. The app refuses any update that doesn't match the public key in `src-tauri/tauri.conf.json`.
