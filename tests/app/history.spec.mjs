import { readFileSync } from "node:fs";
import { join } from "node:path";
import { copy, expect, test } from "./app.mjs";
import { ring, unique } from "./items.mjs";

const league = "Test League";
const exalted = (amount) => ({ amount, currency: "exalted" });
/** Two items from before the app was started, the older one with a price. */
const before = [
  {
    id: 1,
    text: ring,
    prices: [
      {
        at: Date.now() - 3 * 3_600_000,
        prices: [[exalted(20), exalted(25)]],
        search: {
          league,
          total: 12,
          rough: true,
          listings: "inPerson",
          filters: [
            ["Rarity: Rare", null, null, false],
            ["Item Level", 75, null, false],
            ["+92 to maximum Life", 80, 99, true],
          ],
          need: [1, 2],
        },
      },
    ],
  },
  { id: 2, text: unique, prices: [] },
];

test.use({ settings: { league } });

test("price checks are added to the item's entry", async ({ app: { main, overlay, tab, folder } }) => {
  await tab("history");
  await expect(main.locator("#no-history")).toBeVisible();
  copy(ring);
  const search = overlay.getByRole("button", { name: "Search", exact: true });
  await search.click();
  const log = main.locator("#cards .card").first().locator(".checked");
  await expect(log).toContainText("Trade Site, just now, 10 found in Test League");
  await expect(log).toContainText("Rare, ");
  await expect(log).toContainText("Instant Buyout");
  await expect(log.locator("strong")).toHaveText([/^\d+ - \d+ Exalted$/]);

  // Another search goes below. The same one again doesn't.
  await overlay.getByRole("button", { name: "Listings: " }).click();
  await search.click();
  await expect(log.locator("strong")).toHaveCount(2);
  await expect(log).toContainText("In Person");
  await search.click();
  await expect(overlay.locator(".estimate")).toBeVisible();
  await expect(log.locator("strong")).toHaveCount(2);

  // A unique keeps the price from poe.ninja, without a search.
  copy(unique);
  const first = main.locator("#cards .card").first().locator(".checked");
  await expect(first).toContainText("2 Divine poe.ninja, just now");
  const saved = JSON.parse(readFileSync(join(folder, "history.json"), "utf8"));
  expect(saved.map(({ prices }) => prices.length)).toEqual([2, 1]);
});

test.describe("after a restart", () => {
  test.use({ files: { "history.json": JSON.stringify(before) } });

  test("the items and prices are still there, until they are cleared", async ({ app: { main, tab, folder } }) => {
    await tab("history");
    const cards = main.locator("#cards .card");
    await expect(cards).toHaveCount(2);
    await expect(cards.first()).toContainText("Test Bow");
    const log = cards.nth(1).locator(".checked");
    await expect(log).toContainText("20 - 25 Exalted Rough Trade Site, 3h ago, 12 found in Test League");
    await expect(log).toContainText(
      "Rare, Item Level (75+), +92 to maximum Life (80-99) Fractured, 1 of 2 modifiers, In Person",
    );
    await main.getByRole("button", { name: "Clear History" }).click();
    await expect(cards).toHaveCount(0);
    await expect(main.locator("#no-history")).toBeVisible();
    expect(readFileSync(join(folder, "history.json"), "utf8")).toBe("[]");
  });
});
