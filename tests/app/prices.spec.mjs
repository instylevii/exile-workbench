import { copy, expect, test } from "./app.mjs";
import { boots, currency, fracturedBoots, hybrid, normalBelt, ring, towerShield, twoLines } from "./items.mjs";

test.use({ settings: { league: "Test League", account: "Me#1234" } });

test("copying an item shows its price", async ({ app: { overlay }, sites }) => {
  copy(ring);
  const prices = overlay.locator(".prices");
  await expect(prices.locator(".estimate")).toContainText("Exalted");
  await expect(prices).toContainText("1 outlier excluded");
  await expect(prices.locator(".listing").first()).toContainText("Outlier");
  await expect(prices.locator(".listing", { hasText: "You" })).toHaveCount(1);
  expect(sites.searches()).toBe(1);

  // The same item again soon doesn't search again.
  copy("");
  copy(ring);
  await expect(prices.locator(".estimate")).toBeVisible();
  expect(sites.searches()).toBe(1);
});

test("listings at the same price share a row until it is clicked", async ({ app: { overlay }, sites }) => {
  sites.answers.amounts = [1, 20, 21, 21, 21, 25, 26, 27, 28, 30];
  copy(ring);
  const rows = overlay.locator(".listing:visible");
  const shared = overlay.locator(".listing[role=button]");
  await expect(shared).toHaveText(/21 Exalted 3 listings/);
  await expect(rows).toHaveCount(8);
  await shared.click();
  await expect(rows).toHaveCount(11);
  await shared.click();
  await expect(rows).toHaveCount(8);
});

test("a listing shows its item like every other view", async ({ app: { overlay } }) => {
  copy(ring);
  await overlay.locator(".listing").nth(2).dispatchEvent("mouseenter");
  const details = overlay.locator(".details.shown");
  for (const text of ["Listed Loop", "Sockets", "85-99", "T2", "Corrupted"]) await expect(details).toContainText(text);
  const width = async (locator) => (await locator.boundingBox()).width;
  expect(await width(details)).toBe(await width(overlay.locator(".report")));
});

test("a normal item is only compared with normal ones", async ({ app: { overlay }, sites }) => {
  copy(normalBelt);
  const button = overlay.getByRole("button", { name: "Rarity: Normal" });
  await expect(button).toHaveText("Normal");
  await expect(button).toHaveAttribute("aria-pressed", "true");
  await expect(overlay.locator(".estimate")).toBeVisible();
  await button.click();
  await expect(button).toHaveAttribute("aria-pressed", "false");
  await overlay.getByRole("button", { name: "Search", exact: true }).click();
  await expect.poll(() => sites.queries.length).toBe(2);
  const rarity = (query) => query.filters.type_filters.filters.rarity.option;
  expect(sites.queries.map(rarity)).toEqual(["normal", "nonunique"]);
  expect(sites.queries[0].type).toBe("Heavy Belt");
});

test("both panels have the same columns", async ({ app: { overlay } }) => {
  copy(boots);
  await expect(overlay.locator(".estimate")).toBeVisible();
  // How far each is from the edges of its own panel.
  const place = (selector) =>
    overlay
      .locator(selector)
      .first()
      .evaluate((node) => {
        const [own, panel] = [node, node.closest(".card")].map((each) => each.getBoundingClientRect());
        return [own.left - panel.left, panel.right - own.right].map(Math.round);
      });
  expect((await place(".filters .options"))[0]).toBe((await place(".by-kind .properties"))[0]);
  expect((await place(".filters .tier"))[1]).toBe((await place(".by-kind .tier"))[1]);
  // A minimum is under "Min".
  const [heading] = await place(".filters .column");
  expect((await place('[aria-label="Minimum: +148 to maximum Life"]'))[0]).toBe(heading);
});

test("armour and its modifiers are listed, but only searched for when chosen", async ({ app: { overlay }, sites }) => {
  copy(boots);
  await expect(overlay.locator(".estimate")).toBeVisible();
  const armour = overlay.getByRole("button", { name: "Armour", exact: true });
  await expect(armour).toHaveAttribute("aria-pressed", "false");
  await expect(overlay.getByLabel("+50 to Armour", { exact: true })).not.toBeChecked();
  // Its value is there already.
  await expect(overlay.getByLabel("Minimum: Armour")).toHaveValue("162");
  await armour.click();
  await overlay.getByRole("button", { name: "Search", exact: true }).click();
  await expect.poll(() => sites.queries.length).toBe(2);
  const [before, after] = sites.queries.map((query) => query.filters.equipment_filters?.filters);
  expect(before).toBeUndefined();
  expect(after).toEqual({ ar: { min: 162 } });
});

test("the quality changes the armour that is searched for", async ({ app: { overlay }, sites }) => {
  // 180 with 20% quality is 150 without.
  copy(boots.replace("\n--------\nCorrupted", ""));
  await expect(overlay.locator(".estimate")).toBeVisible();
  const quality = overlay.getByLabel("Minimum: Quality");
  const [armour, evasion] = ["Armour", "Evasion"].map((name) => overlay.getByLabel(`Minimum: ${name}`));
  await expect(quality).toHaveValue("20");
  await expect(armour).toHaveValue("162");
  // Both fit on one line.
  const top = async (box) => (await box.boundingBox()).y;
  expect(await top(armour)).toBe(await top(evasion));
  const type = async (box, text) => {
    await box.click();
    await box.fill(text);
    await box.blur();
  };
  await type(evasion, "100");
  await type(quality, "0");
  await expect(armour).toHaveValue("135");
  await expect(evasion).toHaveValue("100"); // typed, so it stays
  await type(quality, "28");
  await expect(armour).toHaveValue("172");
  // Off, the armour is for the usual 20% again.
  const button = overlay.getByRole("button", { name: "Quality", exact: true });
  await button.click();
  await expect(armour).toHaveValue("162");
  await button.click();
  await expect(armour).toHaveValue("172");
  await overlay.getByRole("button", { name: "Search", exact: true }).click();
  await expect.poll(() => sites.queries.length).toBe(2);
  const { type_filters: type_, equipment_filters: equipment } = sites.queries[1].filters;
  expect(type_.filters.quality).toEqual({ min: 28 });
  expect(equipment.filters).toEqual({ ev: { min: 100 } });
});

test("modifiers with the same text are one row", async ({ app: { overlay }, sites }) => {
  copy(hybrid);
  await expect(overlay.locator(".estimate")).toBeVisible();
  const both = overlay.getByLabel("100% increased Armour and Evasion", { exact: true });
  await expect(both).not.toBeChecked();
  await both.check();
  // All were needed, so this one is too.
  await expect(overlay.getByText("4 of 4")).toBeVisible();
  await overlay.getByRole("button", { name: "Search", exact: true }).click();
  await expect.poll(() => sites.queries.length).toBe(2);
  expect(sites.queries[1].stats[0].filters).toContainEqual({ id: "explicit.stat_2451402625", value: { min: 95 } });
});

test("a tower shield can be searched for by its base", async ({ app: { overlay }, sites }) => {
  copy(towerShield);
  await expect(overlay.locator(".estimate")).toBeVisible();
  await expect(overlay.locator(".report")).toContainText("+176 to maximum Life");
  await overlay.getByRole("button", { name: "Base: Stone Tower Shield", exact: true }).click();
  await overlay.getByRole("button", { name: "Search", exact: true }).click();
  await expect.poll(() => sites.queries.length).toBe(2);
  expect(sites.queries[1].type).toBe("Stone Tower Shield");
});

test("modifiers with two lines or a choice can be searched for", async ({ app: { overlay }, sites }) => {
  copy(twoLines);
  await expect(overlay.locator(".estimate")).toBeVisible();
  const both = overlay.getByLabel("Requires no charge to use Cannot be used more than once per second");
  // One checkbox, with a line for each.
  const height = async (text) => (await overlay.locator(".prices label", { hasText: text }).boundingBox()).height;
  expect(await height("Requires no charge")).toBeGreaterThan((await height("Upgrades Radius")) * 1.5);
  await both.check();
  await overlay.getByRole("checkbox", { name: "Upgrades Radius to Large" }).check();
  await overlay.getByRole("button", { name: "Search", exact: true }).click();
  await expect.poll(() => sites.queries.length).toBe(2);
  expect(sites.queries[1].stats[0].filters).toEqual([
    { id: "explicit.stat_3891355829|2" },
    { id: "explicit.stat_239702896" },
  ]);
});

test("a modifier's tier can be clicked to search for it as fractured", async ({ app: { overlay }, sites }) => {
  copy(fracturedBoots);
  const prices = overlay.locator(".prices");
  await expect(prices.locator(".estimate")).toBeVisible();
  const tier = (text) => prices.getByRole("button", { name: new RegExp(`^Fracture: .*${text}`) });
  await expect(tier("Evasion Rating$").first()).toHaveAttribute("aria-pressed", "true");
  await expect(tier("Movement Speed")).toHaveAttribute("aria-pressed", "true");
  await expect(prices.locator(".filters .badge.fractured")).toHaveCount(2);
  await expect(tier("maximum Mana")).toHaveAttribute("title", "Fracture");

  // Marking one only changes the search. It doesn't start it.
  await tier("maximum Mana").click();
  await expect(tier("maximum Mana")).toHaveAttribute("aria-pressed", "true");
  await expect(prices.getByRole("checkbox", { name: "maximum Mana" })).toBeChecked();
  await tier("Movement Speed").click();
  await expect(prices.locator(".filters .badge.fractured")).toHaveCount(2);
  await overlay.waitForTimeout(700);
  expect(sites.searches()).toBe(1);

  await prices.getByRole("button", { name: "Search", exact: true }).click();
  await expect.poll(() => sites.queries.length).toBe(2);
  const [before, after] = sites.queries.map(({ stats }) => stats.map((group) => JSON.stringify(group.filters)));
  expect(before.slice(1).join()).toContain("fractured.stat_2250533757");
  expect(after[0]).toContain("explicit.stat_2250533757");
  expect(after.slice(1).join()).toContain("fractured.stat_1050105434");
});

test("Search stands out until the results are for what is chosen", async ({ app: { overlay } }) => {
  copy(ring);
  await expect(overlay.locator(".estimate")).toBeVisible();
  const search = overlay.getByRole("button", { name: "Search", exact: true });
  await expect(search).not.toHaveClass(/primary/);
  const rarity = overlay.getByRole("button", { name: "Rarity: Rare" });
  await rarity.click();
  await expect(search).toHaveClass(/primary/);
  await rarity.click();
  await expect(search).not.toHaveClass(/primary/);
  await rarity.click();
  await search.click();
  await expect(overlay.locator(".estimate")).toBeVisible();
  await expect(search).not.toHaveClass(/primary/);
});

test("the listings can be changed for one search", async ({ app: { overlay, saved }, sites }) => {
  copy(ring);
  await expect(overlay.locator(".estimate")).toBeVisible();
  const listings = overlay.getByRole("button", { name: "Listings: " });
  await expect(listings).toHaveText("Instant Buyout");
  await listings.click();
  await expect(listings).toHaveText("In Person");
  await overlay.getByRole("button", { name: "Search", exact: true }).click();
  await expect.poll(() => sites.queries.map((query) => query.status.option)).toEqual(["securable", "onlineleague"]);
  expect((await saved()).listings ?? "instant").toBe("instant");
});

test.describe("with other listings chosen in Settings", () => {
  test.use({ settings: { league: "Test League", listings: "both" } });

  test("searches start with those", async ({ app: { overlay }, sites }) => {
    copy(ring);
    await expect(overlay.getByRole("button", { name: "Listings: " })).toHaveText("Instant Buyout and In Person");
    await expect.poll(() => sites.queries.map((query) => query.status.option)).toEqual(["available"]);
  });
});

test("the search limit is reported", async ({ app: { overlay }, sites }) => {
  sites.answers.busy = true;
  copy(ring);
  await expect(overlay.locator(".prices")).toContainText("Search limit reached. Try again in 3");
  expect(sites.searches()).toBe(1);
});

test("currency shows its going price without a search", async ({ app: { overlay }, sites }) => {
  copy(currency);
  const prices = overlay.locator(".prices");
  await expect(prices).toContainText("20 Exalted");
  await expect(prices).toContainText("Your stack of 10: 200 Exalted");
  expect(sites.searches()).toBe(0);
});

test.describe("with comparisons off", () => {
  test.use({ settings: { league: "Test League", compare: false } });

  test("the price card has the item's name and colour", async ({ app: { overlay } }) => {
    copy(ring);
    const card = overlay.locator("#report > .card");
    await expect(card).toHaveClass(/item rare/);
    await expect(card.locator(".title")).toContainText("Test Loop");
  });
});

test.describe("with price checks off", () => {
  test.use({ settings: { league: "Test League", priceCheck: false } });

  test("nothing goes online", async ({ app: { main, overlay, tab }, sites }) => {
    copy(ring);
    await expect(overlay.locator(".card")).toContainText("Test Loop");
    await tab("settings");
    await main.waitForTimeout(1000);
    expect(sites.requests).toEqual([]);
  });
});
