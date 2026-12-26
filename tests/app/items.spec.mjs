import { copy, copyInSteps, expect, test } from "./app.mjs";
import { boots, ring } from "./items.mjs";

/** What every view must show for the boots. */
const details = [
  "Sockets",
  "+148 to maximum Life",
  "Fractured",
  "140-159",
  "T1",
  "+39% to Cold Resistance",
  "Corrupted",
];

test("an item looks the same in the overlay, History and Gear", async ({ app: { main, overlay, tab } }) => {
  copy(boots);
  const views = [overlay.locator(".card"), main.locator("#cards .card")];
  for (const view of views) for (const text of details) await expect(view).toContainText(text);

  await tab("history");
  await main.getByRole("button", { name: "Set as Boots" }).click();
  await expect(main.locator("#message")).toContainText("is now your boots");
  await tab("gear");
  const worn = main.locator("#gear .card.item");
  for (const text of details) await expect(worn).toContainText(text);
  // The same rows, in the same order.
  const rows = await worn.locator(".by-kind > *").allTextContents();
  for (const view of views) expect(await view.locator(".by-kind > *").allTextContents()).toEqual(rows);
});

test("one copy is only listed once", async ({ app: { main } }) => {
  copyInSteps(boots);
  await expect(main.locator("#cards .card").first()).toContainText(details[0]);
  await main.waitForTimeout(500);
  expect(await main.locator("#cards .card").count()).toBe(1);
});

test("an item is compared with what is worn", async ({ app: { main, overlay, tab } }) => {
  copy(ring);
  await tab("history");
  await main.getByRole("button", { name: "Set as Ring 1" }).click();
  copy(ring.replace("+92", "+60").replace("Test Loop", "Worse Loop"));
  await expect(overlay.locator(".verdict")).toHaveText("Skip");
  await expect(overlay.locator(".card")).toContainText("Compared With Ring 1 - Test Loop");
});

test("a risky item says why", async ({ app: { main, overlay, tab } }) => {
  copy(`${ring}\n+20% to Chaos Resistance`);
  await tab("history");
  await main.getByRole("button", { name: "Set as Ring 1" }).click();
  copy(ring.replace("+92", "+99"));
  const answer = overlay.locator(".report .answer");
  await expect(answer).toContainText("Risky 1 better, 1 worse");
  await expect(answer).toContainText("Lowers Chaos Resistance");
  // The row for it is enough.
  await expect(overlay.locator(".report")).not.toContainText("No Chaos Resistance on this item");
});

test("gear can be pasted in, removed and restored", async ({ app: { main, tab } }) => {
  await tab("gear");
  const card = main.locator("#gear .card", { hasText: "Ring 1" });
  await card.getByRole("button", { name: "Add Item" }).click();
  await card.getByRole("textbox").fill("not an item");
  await card.getByRole("button", { name: "Save" }).click();
  await expect(card.getByRole("alert")).toHaveText("Invalid item.");
  await card.getByRole("textbox").fill(ring);
  await card.getByRole("button", { name: "Save" }).click();
  await expect(card).toContainText("Test Loop");
  await card.getByRole("button", { name: "Remove Ring 1" }).click();
  await expect(card).toContainText("Empty");
  await card.getByRole("button", { name: "Undo Remove" }).click();
  await expect(card).toContainText("Test Loop");
});

test.describe("with comparisons off", () => {
  test.use({ settings: { compare: false } });

  test("the overlay shows the whole item", async ({ app: { overlay } }) => {
    copy(boots);
    const card = overlay.locator(".card");
    for (const text of details) await expect(card).toContainText(text);
    await expect(card).toHaveClass(/item rare/);
    await expect(card.locator(".verdict")).toHaveCount(0);
  });
});

test.describe("with everything off", () => {
  test.use({ settings: { compare: false, priceCheck: false } });

  test("copying only adds the item to History", async ({ app: { main, overlay } }) => {
    copy(boots);
    await expect(main.locator("#cards .card")).toContainText("Carrion Span");
    await main.waitForTimeout(500);
    await expect(overlay.locator(".card")).toHaveCount(0);
  });
});
