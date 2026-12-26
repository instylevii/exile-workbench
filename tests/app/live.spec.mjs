// Checks that the real trade site and the collected prices still answer the way the app expects.
// Makes one search. Run it before a release: npm run test:live
import { copy, expect, test } from "./app.mjs";
import { ring } from "./items.mjs";

test.use({ live: true });

test("a real price check works", async ({ app: { main, overlay, tab } }) => {
  await tab("settings");
  const league = main.getByLabel("League");
  // The first is the current league.
  await expect.poll(() => league.locator("option").count()).toBeGreaterThan(1);
  await league.selectOption({ index: 1 });
  await main.waitForTimeout(500);
  copy(ring);
  await overlay.getByRole("button", { name: "Search", exact: true }).click();
  await expect(overlay.locator(".prices .listing").first()).toBeVisible({ timeout: 20_000 });
  await expect(overlay.locator(".prices .estimate")).toBeVisible();
});
