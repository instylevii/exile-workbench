# Changelog

## Unreleased

- Price checks search for fractured modifiers as fractured. Select a modifier's tier to mark or unmark it.
- **Open in Browser** lists modifiers in the same order as the app.
- Fixed: "Fractured Item" was listed as a modifier.

## 0.5.1

- **Settings** shows when the poe.ninja prices were last updated.
- Prices are now collected every hour. Before, it could take many hours.
- Removed poe.ninja prices for Standard. The current league and its hardcore version still have them.
- The app checks for newer poe.ninja prices every 15 minutes instead of every hour.
- Fixed: an item you copied could be listed twice in **History**.

## 0.5.0

- The data folder now has prices for your AI assistant: currency, uniques and everything else poe.ninja lists for the current league, its hardcore version and Standard. The app updates them every hour while **Price Check** is on.
- Price checks use the same prices, so the app no longer contacts poe.ninja for them.
- The folder also has a guide that helps your assistant write trade site searches for you to open, for upgrades or for what is in your public stash tabs. If you changed the folder's `AGENTS.md`, ask your assistant to read `prices/README.md` and `trade/README.md`.

## 0.4.1

- Fixed: tower shields, crest shields and targes were not compared with your gear, and price checks on them could not use the base.
- Price checks know the modifiers that were added or renamed in 1.0.
- Price checks can search for modifiers that take up several lines, and ones such as "Allocates" with the name of a passive skill. They were left out before.

## 0.4.0

- Add several characters in **Settings** and switch between them. Each has its own build, gear and guides.
- Your characters are now kept in `Exile Workbench` in Documents, unless you chose another folder. Open that folder in an AI assistant, such as Claude or Gemini, for help with your build. Add build guides to a character's `guides` folder for the assistant to use.
- The data folder has the full imported build, for an AI assistant to read. **Open Folder** in **Settings** shows it.
- **Remove Build** is gone from **Settings**. Import another build to replace the current one.
- Price checks start at the item's own **Item Level**. Uncheck it to accept any.
- Prices no longer show currencies they are only a small part of, such as 0.02 Divine. The main one always shows.
- Price checks only look at instant buyout listings unless you choose otherwise. **Listings** in **Settings** changes that to in-person listings or both, and so does a click on **Instant Buyout** in a price check, for that search only.
- Price checks on normal items start with their implicits, such as a belt's charm slots.
- Price checks leave out corrupted, mirrored, sanctified and fractured items, unless yours is one.
- Price checks only look at items of the same rarity, so magic items no longer lower the price of a normal one. Click the item's rarity, such as **Rare**, to include the others. Normal items also start with their exact base.
- The overlay has a new layout. The verdict or the estimated price comes first, and both panels use the same columns.
- Price checks no longer require similar armour, evasion or energy shield, which hid too many items. Select them to include them. The modifiers behind them, and behind a weapon's DPS, are now listed too.
- Item level, quality, sockets, armour, evasion, energy shield and DPS are buttons in a price check, with a number to change inside. **Quality** also changes what the armour and so on are compared at.
- When an item has the same modifier twice, price checks search for the trade site's own total where it has one.
- Comparisons say why an item is **Risky**, and list what is worse and what is better. Resistances that stay capped share one line.
- **Search** is highlighted when you change a price check, until the results match it. Listings at the same price share a row: click it to see each one.
- Text is easier to read: the overlay is no longer see-through, options that are off are no longer faded, and the smallest text is larger.
- **Settings** uses switches, and changes no longer show a message that moves the page. **Price Check** is now under **Price Checks**.
- Windows now shows InstyleVII as the publisher in **Startup apps**, **Installed apps** and Task Manager, instead of "github".

## 0.3.0

- Price checks in the overlay. Choose your league in **Settings**, then copy an item: an estimated price and the cheapest similar listings on the trade site show next to the comparison.
- Searches start with the modifiers buyers usually want, each at the lowest roll of its tier. Switch modifiers on or off, and type any minimum or maximum. **Lowest Roll** in **Settings** changes where minimums start.
- Switch **Item Comparison** and **Price Check** on or off in **Settings**. Each works without the other.
- Price checks list the item first, then its implicits, prefixes and suffixes, with their tiers.
- **Implicit**, **Prefix** and **Suffix** are now next to the first modifier of each kind, instead of on lines of their own, so cards are shorter.
- Price checks can also use the item's base, item level, quality and sockets. For a corrupted item they only look at corrupted ones.
- Estimates exclude outliers priced far below the rest, and count each seller once.
- Point at a listing to see the whole item. Enter your **Account Name** in **Settings** to mark your own.
- Currency, runes, essences, omens and similar items show their going price from poe.ninja, each and for your stack. Uniques show it next to the trade site's prices.
- Prices show in Exalted, Chaos and Divine Orbs. The one most of the listings ask for comes first, even if it's another, such as Regal Orbs. Currency starts with what it is traded for the most.
- Add, change or remove each piece in the **Gear** tab. Paste an item to add it, and undo a removal or go back to your build's item.
- The title bar is taller, and it and the tray menu follow Microsoft's Windows 11 design guidance.
- Shorter, clearer text throughout the app. The data folder is now under **Data and Integrations** in **Settings**.
- Items look the same in the Gear tab, History, the overlay and trade listings, and always show sockets and whether they are corrupted, mirrored or sanctified.
- Drop-down lists match the tray menu, and long league names no longer run into the edge.
- Fixed: clicking beside a drop-down in **Settings** no longer opens it.
- Fixed: clicking the tray icon didn't bring the window to the front, and copying an item could shrink a maximized window.
- The Items tab is now **History**: the last 20 items you copied, wherever their results show.
- **Price Check** in **History** does the same, and **Open in Browser** opens the search on the trade site.
- Clicks on the overlay no longer reach PoE 2 while it shows a price check.
- Checking for updates and installing them show their progress inside the button in **Settings**. A green dot on the Settings tab means there's a new version.
- Wide and maximized windows show items, gear and settings in columns, instead of one stretched list.

## 0.2.0

- Results show in an overlay by default, however many monitors you have. The Automatic mode is gone. Choose **Overlay**, **Overlay and App** or **App** in **Settings**.
- The Gear tab lays items out like the game: titles in the rarity's colour, quality near the top, then every modifier in order with its tier and what it could have rolled. Good rolls are green. Flasks and charms from your build are there too.
- The Import Code box says whether a code or link is valid before you import it. Right-click it to paste.
- Import builds from poe.ninja links, as well as pobb.in links and import codes.
- Following a PoB2 save file is gone: import your build again when it changes. If you used one, the app keeps your build as it was last saved.
- Simpler Settings, with every control lined up on the right. The data folder is under **Advanced**.
- Text is a little larger, and the same size in every tab and the overlay. Choose Small, Medium or Large in **Settings**.
- Light and dark themes. The app follows Windows unless you choose one.
- The overlay stays open until you press Esc or click elsewhere, instead of closing after a set time. PoE 2 ignores Esc while the overlay is open, but still gets the click.
- The overlay and the Items tab use the same layout as the Gear tab: what would change against each item you wear, then the item's modifiers with their tiers. With two rings or weapons, each gets its own verdict.
- The Items tab says whether the app is ready to read items.
- Messages stay in view, and import problems show next to the import box.
- Clearer names: **Equipped in …** is now **Set as …**, and "export code" is now "import code".

## 0.1.3

- Import a build from a pobb.in link or a Path of Building 2 export code. PoB2 no longer needs to be installed.
- Weapon damage is estimated automatically. Copying your weapon in game still gives the exact number.
- **Equipped in …** works on every slot with a build loaded, and updates your resistances.
- Choosing a data folder is now optional.

## 0.1.2

- Updates can be installed from inside the app. Automatic checks can be turned off in Settings.
- Released as open source under the MIT licence.
- Long folder paths no longer make Settings scroll sideways.

## 0.1.1

- Gear and resistances sync from a saved Path of Building 2 build.
- The clipboard is read only while PoE 2 is the active window.

## 0.1.0

- Compare a copied item with your equipped gear, in a popup or a window.
