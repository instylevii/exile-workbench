# Exile Workbench

A desktop toolkit for Path of Exile 2. Hover over an item, press `Ctrl+C`, and see how it compares with what you're wearing.

It reads the clipboard only when you copy something with PoE 2 as the active window. It sends nothing to the game and doesn't go online.

This product isn't affiliated with or endorsed by Grinding Gear Games in any way.

## Install

Download the latest `setup.exe` from Releases and run it. Windows may warn about an unknown publisher because the app isn't signed.

On first launch, choose your `poe2-helper` folder. The popup needs PoE 2 in **Windowed Fullscreen**.

## Use

| To | Do this |
|---|---|
| Check an item | `Ctrl+C` in game |
| Set your baseline | **Settings** → **Choose build…** and pick your Path of Building 2 build |
| Update it after changing gear | Re-import your character in PoB2 and save the build |
| Set your weapon's damage | Copy your weapon in game once, then click **Equipped in …** on its card |
| See saved gear | **Gear** tab |
| Change where results show | **Settings** tab, or right-click the tray icon |
| Close completely | Right-click the tray icon → **Exit** (closing the window keeps it in the tray) |

Automatic mode uses the window with two or more monitors and a popup with one.

PoB2 builds don't include weapon damage, which is why weapons need one copy from the game. Without PoB2 sync, save every slot that way instead and keep the resistances in `notes/character.md` up to date.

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
