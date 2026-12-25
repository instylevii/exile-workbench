# Prices

What currency and uniques sell for, from [poe.ninja](https://poe.ninja/poe2/economy). Exile Workbench replaces the files here, so do not edit them.

| File           | Contents                                                                                      |
| -------------- | --------------------------------------------------------------------------------------------- |
| `currency.tsv` | Currency, runes, essences, omens, catalysts, uncut and lineage gems, and everything like them |
| `uniques.tsv`  | Uniques and tablets, with their modifiers                                                     |

The first line of each has the league, when it was made and what a Divine Orb is worth. The second names the columns.

- **They are large.** Search them for a name or a modifier. Do not read all of `uniques.tsv`.
- **Prices change.** Say how old they are if that is more than a day. In the first days of a league they are rough.
- **`change in 7 days (%)`** shows a trend. After a big change, tell the player to check the price before buying.
- **`id`** and **`traded for`** are the trade site's short names for a currency and for what it is mostly traded for.
- **`listed`** is how many are for sale. With fewer than 10, the price is a guess.
- **Uniques** are priced at a usual roll. One with great rolls can cost far more. `(10-20)` is what a modifier can roll, and `(not always)` means that only some have it.
- **Rare and magic gear is not here.** It has no set price: see `trade/README.md`.

## Newer prices

The app updates them every hour while it runs, if **Price Check** is on and a league is chosen under **Settings**. If they are missing or old, ask the player to start it. If the files are not here at all, poe.ninja's prices may not be collected for that league: only the current league, its hardcore version and Standard are. Standard has no uniques, and only a few currencies.

If you can download files, you may get the newest ones yourself. Use the league's exact name, with `%20` for each space:

`https://raw.githubusercontent.com/instylevii/exile-workbench/prices/<league>/currency.tsv` and `uniques.tsv`

Do not get prices from poe.ninja with a script. These files exist so that it is asked once for everyone.
