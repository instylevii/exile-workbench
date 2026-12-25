// What the app keeps in the data folder for AI assistants.
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "./app.mjs";

const inFolder = (folder, name) => join(folder, "Documents/Exile Workbench", name);
const prices = (sites) => sites.requests.filter((path) => path.includes("/prices/"));

test.describe("with a league", () => {
  test.use({ settings: { league: "Test League" } });

  test("prices and the trade guide are saved", async ({ app: { folder }, sites }) => {
    const uniques = inFolder(folder, "prices/uniques.tsv");
    await expect.poll(() => existsSync(uniques)).toBe(true);
    expect(readFileSync(inFolder(folder, "prices/currency.tsv"), "utf8")).toContain("Divine Orb");
    expect(readFileSync(inFolder(folder, "trade/modifiers.tsv"), "utf8")).toContain("pseudo.pseudo_total_life");
    expect(existsSync(inFolder(folder, "trade/README.md"))).toBe(true);
    expect(prices(sites)).toHaveLength(2);
  });
});

test.describe("with a league that has no prices", () => {
  test.use({
    settings: { league: "Old League" },
    files: {
      "Documents/Exile Workbench/AGENTS.md": "mine",
      "Documents/Exile Workbench/prices/currency.tsv": "# League: Test League. \n",
    },
  });

  test("another league's are removed", async ({ app: { folder }, sites }) => {
    await expect.poll(() => existsSync(inFolder(folder, "prices/currency.tsv"))).toBe(false);
    expect(prices(sites)).toHaveLength(1);
    expect(readFileSync(inFolder(folder, "AGENTS.md"), "utf8")).toBe("mine");
  });
});
