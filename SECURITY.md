# Security

Please don't open a public issue for a security problem. [Report it privately](https://github.com/instylevii/exile-workbench/security/advisories/new) instead.

Only the latest release gets fixes.

## What the app can access

- **Clipboard:** read only after you copy something while PoE 2 is the active window.
- **Files:** its own settings, the data folder you choose, and the PoB2 build you choose (read only).
- **Network:** GitHub only, to check for and download updates. Turn automatic checks off in **Settings**.

Updates are signed. The app refuses any update that doesn't match the public key in `src-tauri/tauri.conf.json`.
