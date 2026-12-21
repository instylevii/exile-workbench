# Exile Workbench

[![Test](https://github.com/instylevii/exile-workbench/actions/workflows/test.yml/badge.svg)](https://github.com/instylevii/exile-workbench/actions/workflows/test.yml) [![Licence: MIT](https://img.shields.io/badge/licence-MIT-blue.svg)](LICENSE)

A desktop toolkit for Path of Exile 2. Hover over an item, press `Ctrl+C`, and see how it compares with what you're wearing.

<img src="docs/overlay.png" width="420" alt="Overlay saying a helmet is a sidegrade: it gains resistances and evasion but loses armour and life. Its modifiers are listed below with their tiers.">

It reads the clipboard only when you copy something with PoE 2 as the active window, or paste into its import box. It sends nothing to the game. It goes online only to check GitHub for updates, which you can turn off, and to fetch a build from pobb.in or poe.ninja when you paste a link.

This product isn't affiliated with or endorsed by Grinding Gear Games in any way.

## Install

Needs Windows 10 or 11.

1. Download [Exile-Workbench-setup.exe](https://github.com/instylevii/exile-workbench/releases/latest/download/Exile-Workbench-setup.exe) and run it. Windows may warn about an unknown publisher.
2. Load your build when the app opens. Paste an import code or link: see [Import a build](#import-a-build).
3. Set PoE 2 to **Windowed Fullscreen** so the overlay can appear on top.

The app tells you when there's a new version. It installs only when you click **Install and Restart**.

## Use

| To | Do this |
|---|---|
| Check an item | `Ctrl+C` in game |
| Load a different build | **Settings** → **Your Build** |
| Update it after changing gear | Copy the new item in game and click **Set as …** on its card, or load your build again |
| Get exact weapon damage | Copy your weapon in game and click **Set as …** on its card |
| See your gear and its modifier tiers | **Gear** tab. T1 is the best |
| Get every tier on an item you copy | Copy it with `Ctrl+Alt+C` before clicking **Set as …** |
| Close the overlay | Press `Esc` or click anywhere else |
| Change the theme or text size | **Settings** tab |
| Change where results show | **Settings** tab, or right-click the tray icon |
| Close completely | Right-click the tray icon → **Exit** (closing the window keeps it in the tray) |

### Import a build

| From | Paste into **Import Code** |
|---|---|
| Path of Building 2 | The code from **Import/Export Build** → **Generate** |
| [pobb.in](https://pobb.in) or [poe.ninja](https://poe.ninja/poe2) | The link to a shared Path of Building build |
| Mobalytics | The Path of Building code, if the build's page has one |
| Maxroll | Import the link in Path of Building 2, then paste the code it generates |

When your build changes, import it again.

Builds don't include weapon damage, so the app works it out from the weapon's type, quality and modifiers, and marks it as estimated. Differences under 3% aren't counted.

### Without a build

You can save every slot with **Set as …** instead. For resistance totals, choose a data folder under **Settings** → **Advanced** and add them to `notes/character.md` inside it:

```markdown
| Stat | Value |
|---|---|
| Fire res | 80% |
| Cold res | Capped |
| Lightning res | 75% |
| Chaos res | 19% |
```

## Verdicts

| Verdict | Meaning |
|---|---|
| Upgrade | Scored stats only go up |
| Sidegrade | Some up, some down |
| Risky | Loses chaos resistance, may uncap an element, or has a dangerous map/trial modifier |
| Skip | Scored stats only go down |

Scored: resistances, life, mana, energy shield, armour, evasion, spirit, attributes, movement speed, weapon DPS. Anything else is shown, but doesn't change the verdict.

## Develop

Needs Rust, Node.js and the Visual Studio C++ Build Tools. Run `npm install`, then `npm run tauri dev`. See [AGENTS.md](AGENTS.md) for the layout and release steps, and [CONTRIBUTING.md](CONTRIBUTING.md) to help out.

## Licence

[MIT](LICENSE). Uses some rules from Path of Building, credited in [THIRD-PARTY.md](THIRD-PARTY.md).
