import { deflateSync } from "node:zlib";
import { expect, test } from "./app.mjs";
import { build } from "./items.mjs";

const code = deflateSync(build).toString("base64").replaceAll("+", "-").replaceAll("/", "_");

test("settings are saved", async ({ app: { main, tab, saved } }) => {
  await tab("settings");
  await main.getByLabel("Theme").selectOption("light");
  await expect(main.locator("html")).toHaveAttribute("data-theme", "light");
  await main.getByLabel("Listings", { exact: true }).selectOption("inPerson");
  await main.getByLabel("Item Comparison").uncheck();
  await main.getByLabel("Price Check", { exact: true }).uncheck();
  await expect(main.locator("#nothing-on")).toBeVisible();
  await expect.poll(saved).toMatchObject({ theme: "light", listings: "inPerson", compare: false, priceCheck: false });
});

test.describe("with a league", () => {
  test.use({ settings: { league: "Test League" } });

  test("the age of the prices shows, and they can be refreshed", async ({ app: { main, tab }, sites }) => {
    const ago = (minutes) => new Date(Date.now() - minutes * 60_000).toISOString().slice(0, 16).replace("T", " ");
    const time = main.locator("#price-time");
    const refresh = main.getByRole("button", { name: "Refresh" });
    await tab("settings");
    await expect(time).toContainText(/^Updated \d+ (hours|days) ago$/);
    sites.answers.updated = ago(130);
    await refresh.click();
    await expect(time).toHaveText("Updated 2 hours ago (latest available)");
    sites.answers.noPrices = true;
    await refresh.click();
    await expect(time).toHaveText("There are no poe.ninja prices for this league.");
    await expect(refresh).toBeEnabled();
    await main.getByLabel("Price Check", { exact: true }).uncheck();
    await expect(refresh).toBeDisabled();
    await expect(time).toBeHidden();
  });
});

test("the data folder button lines up with its name", async ({ app: { main, tab } }) => {
  await tab("settings");
  await expect(main.locator("#no-folder")).toBeHidden();
  await main.locator("#open-folder").scrollIntoViewIfNeeded();
  const middle = async (locator) => {
    const { y, height } = await locator.boundingBox();
    return y + height / 2;
  };
  const name = await main.locator(".row.tall > span").evaluate((node) => {
    const range = document.createRange();
    range.selectNode(node.firstChild);
    const { y, height } = range.getBoundingClientRect();
    return y + height / 2;
  });
  expect(Math.abs((await middle(main.locator("#open-folder"))) - name)).toBeLessThan(3);
});

test.describe("with a data folder that is gone", () => {
  test.use({ settings: { dataFolder: "Z:/not/here" } });

  test("Settings says so", async ({ app: { main } }) => {
    await expect(main.locator("#no-folder")).toBeVisible();
    await expect(main.locator("#message")).toHaveText("Data folder not found.");
  });
});

test("a drop-down only opens when it is clicked", async ({ app: { main, tab } }) => {
  await tab("settings");
  const list = main.getByLabel("Show Results In");
  const open = () => list.evaluate((node) => node.matches(":open"));
  await main.getByText("Show Results In", { exact: true }).click();
  expect(await open()).toBe(false);
  await list.click();
  await expect.poll(open).toBe(true);
});

test.describe("with a long league name", () => {
  const name = "HC Conquerors of Wraeclast and Beyond";
  test.use({ settings: { league: name } });

  test("only the list shows all of it", async ({ app: { main, tab } }) => {
    await tab("settings");
    const list = main.getByLabel("League");
    const shown = list.locator("selectedcontent");
    await expect(shown).toHaveText(name);
    expect(await shown.evaluate((node) => node.scrollWidth > node.clientWidth)).toBe(true);
    // The stand-in site has other leagues, and the saved one is kept.
    await expect(list.locator("option")).toHaveText(["Choose a League", "Test League", name]);
    await list.click();
    const space = await list
      .locator("option")
      .last()
      .evaluate((node) => {
        const range = document.createRange();
        range.selectNodeContents(node);
        const [text, box] = [range.getBoundingClientRect(), node.getBoundingClientRect()];
        return { left: text.left - box.left, right: box.right - text.right };
      });
    expect(space.left).toBeGreaterThan(8);
    expect(space.right).toBeGreaterThanOrEqual(space.left - 1);
  });
});

test("the licences open from the bottom of Settings", async ({ app: { main, tab } }) => {
  await tab("settings");
  await main.getByRole("button", { name: "Open Source Licences" }).click();
  await expect(main.locator("#licenses")).toContainText("MIT License");
});

test("a build is imported from a code", async ({ app: { main, tab } }) => {
  await tab("settings");
  await main.locator("#code").fill(code);
  await expect(main.locator("#code-status")).toContainText("Level 82 Master at Arms");
  await main.getByRole("button", { name: "Import", exact: true }).click();
  await expect(main.locator("#build")).toContainText("Level 82");
  await tab("gear");
  await expect(main.locator("#gear")).toContainText("Loath Clasp");
});

test("a build is imported from a link", async ({ app: { main, tab }, sites }) => {
  await tab("settings");
  const box = main.locator("#code");
  const button = main.getByRole("button", { name: "Import", exact: true });
  await box.fill("https://pobb.in/missing");
  await button.click();
  await expect(main.locator("#import-message")).toHaveText("Build not found. Check the link.");
  sites.answers.build = code;
  await box.fill("https://pobb.in/abc123");
  await button.click();
  await expect(main.locator("#build")).toContainText("Level 82");
  expect(sites.requests).toContain("/pobb.in/abc123/raw");
});

test("only Maxroll links get the message about Maxroll", async ({ app: { main, tab } }) => {
  await tab("settings");
  const status = main.locator("#code-status");
  await main.locator("#code").fill("https://maxroll.gg/poe2/planner/abc");
  await expect(status).toContainText("Maxroll links are not supported");
  await main.locator("#code").fill("https://example.com/abc");
  await expect(status).toContainText("Only pobb.in and poe.ninja links work");
});
