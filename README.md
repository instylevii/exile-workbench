# Exile Workbench

[![Test](https://github.com/instylevii/exile-workbench/actions/workflows/test.yml/badge.svg)](https://github.com/instylevii/exile-workbench/actions/workflows/test.yml) [![Licence: MIT](https://img.shields.io/badge/licence-MIT-blue.svg)](LICENSE)

A desktop companion for Path of Exile 2. It evaluates items as you find them and keeps your gear and build information in one place.

<img src="docs/overlay.png" width="420" alt="The overlay comparing a helmet with the one equipped, with its modifiers and their tiers listed below.">

## Features

- **Item comparison:** see how an item compares with your equipped gear.
- **Price checks:** view an estimated price and similar listings.
- **Gear overview:** review every equipped item, with modifier tiers and roll ranges.
- **Build import:** load a build from Path of Building 2, pobb.in or poe.ninja.
- **In-game overlay:** view results without leaving the game, or show them in the app window.
- **AI assistant support:** store gear and build data in a folder that an assistant can read.

## Installation

Requires Windows 10 or 11.

1. Download and run [Exile-Workbench-setup.exe](https://github.com/instylevii/exile-workbench/releases/latest/download/Exile-Workbench-setup.exe). Windows may display an unknown publisher warning.
2. Set Path of Exile 2 to **Windowed Fullscreen** so that the overlay can appear above it.

## Getting Started

1. Open **Settings** and import a build.
2. To enable price checks, select a league.
3. In game, hover over an item and press `Ctrl+C`.

The [user guide](docs/guide.md) covers each feature in detail.

## Privacy

Exile Workbench reads the clipboard only when you copy an item in game or paste into the app. It does not send input to the game or read its memory. It connects to the internet only for updates, build imports and price checks. See [SECURITY.md](SECURITY.md) for details.

## Development

Requires [Rust](https://rustup.rs), Node.js 26 and the Visual Studio C++ Build Tools. Rustup installs the right Rust version the first time.

```
npm install
npm run tauri dev
```

See [CONTRIBUTING.md](CONTRIBUTING.md) to contribute, and [AGENTS.md](AGENTS.md) for the project structure and release process.

## Licence

Released under the [MIT licence](LICENSE). Third-party code and data are credited in [THIRD-PARTY.md](THIRD-PARTY.md).

This product isn't affiliated with or endorsed by Grinding Gear Games in any way.
