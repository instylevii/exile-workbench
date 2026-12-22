# Exile Workbench

[![Test](https://github.com/instylevii/exile-workbench/actions/workflows/test.yml/badge.svg)](https://github.com/instylevii/exile-workbench/actions/workflows/test.yml) [![Licence: MIT](https://img.shields.io/badge/licence-MIT-blue.svg)](LICENSE)

A desktop toolkit for Path of Exile 2. Hover over an item, press `Ctrl+C`, and see how it compares with what you're wearing.

<img src="docs/overlay.png" width="420" alt="Overlay saying a helmet is a sidegrade: it gains resistances and evasion but loses armour and life. Its modifiers are listed below with their tiers.">

It reads the clipboard only when you copy something with PoE 2 as the active window, or paste into its import box. It sends nothing to the game. It goes online only to check GitHub for updates, which you can turn off, and to fetch a build from pobb.in or poe.ninja when you paste a link. If you choose a league, it also gets prices from the trade site for items you copy.

This product isn't affiliated with or endorsed by Grinding Gear Games in any way.

## Install

Needs Windows 10 or 11.

1. Download [Exile-Workbench-setup.exe](https://github.com/instylevii/exile-workbench/releases/latest/download/Exile-Workbench-setup.exe) and run it. Windows may warn about an unknown publisher.
2. Load your build when the app opens. Paste an import code or link: see [Import a build](#import-a-build).
3. Set PoE 2 to **Windowed Fullscreen** so the overlay can appear on top.

A green dot on the **Settings** tab means there's a new version. It installs only when you click **Install and Restart** there.

## Use

| To | Do this |
|---|---|
| Check an item | `Ctrl+C` in game |
| Check its price | Choose your league in **Settings**, then copy the item. See [Check prices](#check-prices) |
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

### Check prices

Choose your league in **Settings** → **Price Checks**. After that, copying an item with `Ctrl+C` also searches the [trade site](https://www.pathofexile.com/trade2) for similar ones, and shows their prices next to the comparison:

| Item | What it searches for |
|---|---|
| Unique | Its name and type |
| Magic or rare | The same kind of item with the modifiers buyers usually want, such as life, resistances and movement speed. Each has to be the same tier or better |
| Normal | Its type, item level and sockets |

Currency, runes, essences, omens and similar items show their going price from [poe.ninja](https://poe.ninja/poe2/economy) instead, for one and for your stack. Uniques show both. poe.ninja's price for a unique doesn't depend on what yours rolled.

To change a search:

- **Modifiers:** click one to switch it off or on. If four or more are on, an item can miss some of them: change that with **Modifiers Needed**.
- **Min and Max:** click a box, type a number and press Enter. An empty box accepts any roll. While you type, the overlay has the keyboard instead of PoE 2.
- **Item:** switch on its base, item level, quality or sockets, or accept corrupted items too.

Elemental resistances count as one total, and so do armour, evasion, energy shield and DPS. Like the trade site, the app compares those with 20% quality, unless the item is corrupted.

**Lowest Roll** in **Settings** changes where minimums start. Add your **Account Name** there to mark your own listings.

The **estimated price** comes from the 20 cheapest listings. It counts each seller once, skips your own, and leaves out prices far below the rest, which are often bait. It says **Rough** when there are few listings or their prices are far apart. Asking prices aren't sales, so treat it as a guide. Exchange rates come from [poe.ninja](https://poe.ninja/poe2/economy).

You see up to 10 of the cheapest listings. Point at one to see the whole item. **Open in Browser** opens the same search on the trade site. The site limits how often you can search (about 25 times in 5 minutes), and the app tells you when to wait.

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
