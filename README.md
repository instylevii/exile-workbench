# Exile Workbench

[![Test](https://github.com/instylevii/exile-workbench/actions/workflows/test.yml/badge.svg)](https://github.com/instylevii/exile-workbench/actions/workflows/test.yml) [![Licence: MIT](https://img.shields.io/badge/licence-MIT-blue.svg)](LICENSE)

A desktop toolkit for Path of Exile 2. Hover over an item, press `Ctrl+C`, and see how it compares with what you're wearing.

![Popup saying a ring is an upgrade because chaos resistance goes from 4% to 21%](docs/popup.png)

It reads the clipboard only when you copy something with PoE 2 as the active window. It sends nothing to the game. It goes online only to check GitHub for updates, which you can turn off, and to fetch a pobb.in build when you paste a link.

This product isn't affiliated with or endorsed by Grinding Gear Games in any way.

## Install

Needs Windows 10 or 11.

1. Download [Exile-Workbench-setup.exe](https://github.com/instylevii/exile-workbench/releases/latest/download/Exile-Workbench-setup.exe) and run it. Windows may warn about an unknown publisher.
2. Paste your build when the app opens: a [pobb.in](https://pobb.in) link, or a Path of Building 2 export code. You don't need PoB2 installed to use someone's link.
3. Set PoE 2 to **Windowed Fullscreen** so the popup can show over it.

The app tells you when there's a new version. It installs only when you click **Install and restart**.

## Use

| To | Do this |
|---|---|
| Check an item | `Ctrl+C` in game |
| Load your gear | **Settings** → paste a pobb.in link or PoB2 export code → **Import** |
| Update it after changing gear | Copy the new item in game and click **Equipped in …** on its card, or import again |
| Get exact weapon damage | Copy your weapon in game and click **Equipped in …** on its card |
| Follow a build you save in PoB2 | **Settings** → **Sync with a PoB2 save file…** |
| See saved gear | **Gear** tab |
| Change where results show | **Settings** tab, or right-click the tray icon |
| Close completely | Right-click the tray icon → **Exit** (closing the window keeps it in the tray) |

Automatic mode uses the window with two or more monitors and a popup with one.

Builds don't include weapon damage, so the app works it out from the weapon's type, quality and modifiers, and marks it as estimated. Differences under 3% aren't counted.

### Without a build

You can save every slot with **Equipped in …** instead. For resistance totals, choose a data folder in **Settings** and add them to `notes/character.md` inside it:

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

Scored: resistances, life, mana, energy shield, armour, evasion, spirit, attributes, movement speed, weapon DPS. Anything else is listed as "Not scored".

## Develop

Needs Rust, Node.js and the Visual Studio C++ Build Tools. Run `npm install`, then `npm run tauri dev`. See [AGENTS.md](AGENTS.md) for the layout and release steps, and [CONTRIBUTING.md](CONTRIBUTING.md) to help out.

## Licence

[MIT](LICENSE). Uses some rules from Path of Building, credited in [THIRD-PARTY.md](THIRD-PARTY.md).
