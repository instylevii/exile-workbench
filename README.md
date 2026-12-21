# Exile Workbench

A desktop toolkit for Path of Exile 2. Hover over an item, press `Ctrl+C`, and see how it compares with what you're wearing.

It only reads the clipboard. It sends nothing to the game and doesn't go online.

## Install

Download the latest `setup.exe` from Releases and run it. Windows may warn about an unknown publisher because the app isn't signed.

On first launch, choose your `poe2-helper` folder. The popup needs PoE 2 in **Windowed Fullscreen**.

## Use

| To | Do this |
|---|---|
| Check an item | `Ctrl+C` in game |
| Set your baseline | Copy an item you're wearing, then click **Equipped in …** on its card |
| See saved gear | **Gear** tab |
| Change where results show | **Settings** tab, or right-click the tray icon |
| Close completely | Right-click the tray icon → **Exit** (closing the window keeps it in the tray) |

Automatic mode uses the window with two or more monitors and a popup with one.

## Verdicts

| Verdict | Meaning |
|---|---|
| Upgrade | Scored stats only go up |
| Sidegrade | Some up, some down |
| Risky | Loses chaos resistance, may uncap an element, or has a dangerous map/trial modifier |
| Skip | Scored stats only go down |

Scored: resistances, life, mana, energy shield, armour, evasion, spirit, attributes, movement speed, weapon DPS. Anything else is listed as "Not scored".

## Develop

Needs Rust, Node.js and the Visual Studio C++ Build Tools. Run `npm install`, then `npm run tauri dev`. See [AGENTS.md](AGENTS.md) for the layout and release steps.
