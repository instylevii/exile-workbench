# Finding upgrades on the trade site

How to help the player find gear on the [trade site](https://www.pathofexile.com/trade2). Exile Workbench replaces the files here, so do not edit them.

| File            | Contents                                                      |
| --------------- | ------------------------------------------------------------- |
| `modifiers.tsv` | The id and text of every modifier the site can search for     |
| `filters.tsv`   | Its other filters, such as item types, prices and item levels |

Both are large: search them, do not read them whole.

**Give the player a link, and let them open it.** Never search the site yourself, with a script, a browser or its API: automated searches are against its rules and use up the player's search limit. Never message sellers or buy anything. The link works best in the browser the player always uses: the site may ask them to confirm that they are human, which can fail in an assistant's own browser.

## Plan the search

1. **Find the weakest slot.** Compare the build, the guide and its next stage. Consider resistances that a swap would lose, chaos resistance above all.
2. **Ask for the budget** if it is not known, and what the player has to spend.
3. **Look for a unique first,** in `prices/uniques.tsv`. It has a price already.
4. **Choose three to five modifiers** that matter for that slot. More find almost nothing.
5. **Set minimums below what is ideal.** Start at about 80% of a good roll, and ask for most of the modifiers instead of all of them.
6. **Say what to do with the results:** what to compare, and which modifier to drop if there are too few or to raise if there are too many.

The player can copy an item from the site and paste it to you. In game, `Ctrl+C` over an item compares it in Exile Workbench.

## Write the link

`https://www.pathofexile.com/trade2/search/poe2/<league>?q=<search>`

`<league>` is the exact name, with `%20` for each space. The first line of `prices/currency.tsv` has it. `<search>` is JSON on one line, encoded for a URL. Encode it with a tool if you have one, not by hand.

This finds rings with two of three modifiers, for up to 2 Divine Orbs, the cheapest first:

```json
{
  "query": {
    "status": { "option": "securable" },
    "stats": [
      {
        "type": "count",
        "value": { "min": 2 },
        "filters": [
          { "id": "pseudo.pseudo_total_life", "value": { "min": 80 } },
          { "id": "pseudo.pseudo_total_elemental_resistance", "value": { "min": 60 } },
          { "id": "pseudo.pseudo_total_chaos_resistance", "value": { "min": 15 } }
        ]
      }
    ],
    "filters": {
      "type_filters": {
        "filters": { "category": { "option": "accessory.ring" }, "rarity": { "option": "nonunique" } }
      },
      "trade_filters": { "filters": { "price": { "max": 2, "option": "divine" } } }
    }
  },
  "sort": { "price": "asc" }
}
```

- **Modifiers:** take ids from `modifiers.tsv`, and never make one up. `#` stands for the number. For gear, use `pseudo.` totals where there is one, such as life and resistances, because they add up everything on the item. Otherwise use `explicit.`.
- **Groups in `stats`:** `count` needs some of its modifiers, `and` needs all, and `not` leaves items out. Use an `and` group next to a `count` group for what the player cannot do without.
- **`filters.tsv`** has a group, a filter, an option and its text on each line. They go in as `"<group>": { "filters": { "<filter>": … } }`. A choice is `{ "option": "<option>" }`, and a number is `{ "min": 1, "max": 5 }`. A line whose option is `-` is what the site uses when the filter is left out.
- **`status`:** `securable` is instant buyout. `available` adds sellers who trade in person.
- **A unique:** put `"name": "<name>"` and `"type": "<base>"` in `query`, and leave `rarity` out.

## Search the player's own stash

Many players put everything they pick up in one tab and sort it later. If that tab is public, a link can search it for upgrades, crafting bases or things to sell. Do it together: you choose what to look for, and the player opens the link and brings back what it finds.

The link needs:

- **Seller:** `"account": { "input": "<account name>" }` in `trade_filters`. Ask for the name with its number, such as `Name#1234`, and keep it in the character's `notes/character.md`.
- **Unpriced items too:** `"sale_type": { "option": "any" }` in `trade_filters`, and leave `price` out.
- **Whether online or not:** `"any"` as the `status`.

Then:

1. **Ask what they want from it:** upgrades, bases or things to sell. Anyone can see a public tab, so say that first if they would have to make one public.
2. **Give one link at a time,** for one kind of item. Leave the minimums low: there is far less to find than on the whole site. For a crafting base, search by `type` and item level.
3. **Ask them to copy what looks promising** and paste it to you, a few items at a time. In game, `Ctrl+C` over an item also compares it in Exile Workbench and shows what similar ones cost.
4. **Judge each one:** wear, craft on, sell or throw away, with the reason in a few words.

## Show the search

Next to the link, list what it searches for in plain words, so that the player can check it or enter it by hand.
