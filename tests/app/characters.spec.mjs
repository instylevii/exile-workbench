import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { deflateSync } from "node:zlib";
import { expect, test } from "./app.mjs";
import { build } from "./items.mjs";

const pack = (xml) => deflateSync(xml).toString("base64").replaceAll("+", "-").replaceAll("/", "_");
const witch = build.replace("Duelist", "Witch").replace("Master at Arms", "Lich").replace("Loath Clasp", "Grim Charm");

async function importBuild(main, xml) {
  await main.locator("#code").fill(pack(xml));
  await main.getByRole("button", { name: "Import", exact: true }).click();
  await expect(main.locator("#import-message")).toContainText("Build imported");
}
const add = async (main, name) => {
  await main.locator("#character").selectOption("New Character…");
  await main.locator("#new-character").fill(name);
  await main.getByRole("button", { name: "Add", exact: true }).click();
};

test("each character has its own build and gear", async ({ app: { main, tab, folder } }) => {
  const read = (name) => readFileSync(join(folder, "Documents/Exile Workbench/characters", name), "utf8");
  await tab("settings");
  await expect(main.locator("#character-row")).toBeHidden();
  await importBuild(main, build);
  const list = main.locator("#character");
  await expect(list.locator("option")).toHaveText(["Master at Arms", "New Character…"]);
  expect(read("Master at Arms/notes/current-build.xml")).toBe(build);
  expect(read("Master at Arms/notes/current-build.md")).toContain("Loath Clasp");

  await add(main, "master at arms");
  await expect(main.locator("#add-message")).toHaveText("A character with that name already exists.");
  await add(main, "../Witch");
  await expect(main.locator("#add-message")).toHaveText("Invalid character name.");
  await add(main, "Minions");
  await expect(main.locator("#import-message")).toContainText("Minions added");
  await expect(main.locator("#add-character")).toBeHidden();
  await expect(list).toHaveValue("Minions");
  await expect(main.locator("#build")).toHaveText("None");
  await importBuild(main, witch);
  await expect(main.locator("#build")).toContainText("Lich");
  expect(read("active.txt")).toBe("Minions");

  // An item removed from one character can't be put back on another.
  await tab("gear");
  await expect(main.locator("#gear")).toContainText("Grim Charm");
  await main.getByRole("button", { name: "Remove Amulet" }).click();
  await expect(main.getByRole("button", { name: "Use Build's Item" })).toBeVisible();
  expect(read("Minions/notes/gear/changed.txt")).toBe("amulet");

  await tab("settings");
  await list.selectOption("Master at Arms");
  await expect(main.locator("#message")).toHaveText("Switched to Master at Arms.");
  await expect(main.locator("#build")).toContainText("Master at Arms");
  await tab("gear");
  await expect(main.locator("#gear")).toContainText("Loath Clasp");
  await tab("settings");
  await list.selectOption("Minions");
  await expect(main.locator("#build")).toContainText("Changed since: amulet");
});

test("a new character can be cancelled", async ({ app: { main, tab } }) => {
  await tab("settings");
  await importBuild(main, build);
  await main.locator("#character").selectOption("New Character…");
  await expect(main.locator("#new-character")).toBeFocused();
  await expect(main.locator("#import")).toBeHidden();
  await main.getByRole("button", { name: "Cancel" }).click();
  await expect(main.locator("#character")).toHaveValue("Master at Arms");
  await expect(main.locator("#import")).toBeVisible();
});

test("the default folder is ready for an AI assistant", async ({ app: { main, folder } }) => {
  const root = join(folder, "Documents", "Exile Workbench");
  await expect(main.locator("#folder")).toHaveText(root);
  for (const name of ["AGENTS.md", "CLAUDE.md", ".gitignore", "characters/README.md"]) {
    expect(existsSync(join(root, name)), name).toBe(true);
  }
});

test.describe("with a folder chosen in 0.3.0", () => {
  test.use({
    settings: { dataFolder: "{folder}/mine", pobBuild: "{folder}/imported-build.xml" },
    files: { "imported-build.xml": build, "mine/notes/character.md": "my goals" },
  });

  test("it stays in use, and nothing else is added", async ({ app: { main, folder } }) => {
    await expect(main.locator("#build")).toContainText("Level 82");
    expect(readFileSync(join(folder, "mine/notes/current-build.xml"), "utf8")).toBe(build);
    expect(readFileSync(join(folder, "mine/notes/character.md"), "utf8")).toBe("my goals");
    expect(existsSync(join(folder, "mine/AGENTS.md"))).toBe(false);
    expect(existsSync(join(folder, "Documents"))).toBe(false);
    // The folder picker belongs to Windows, so this does what choosing a folder in it does.
    const choose = (name) =>
      main.evaluate((path) => window.__TAURI_INTERNALS__.invoke("choose_folder", { folder: path }), join(folder, name));
    await choose("mine");
    expect(existsSync(join(folder, "mine/AGENTS.md"))).toBe(true);
    expect(readFileSync(join(folder, "mine/notes/character.md"), "utf8")).toBe("my goals");
    mkdirSync(join(folder, "other"));
    await choose("other");
    const copied = join(folder, "other/characters/Master at Arms/notes");
    expect(readFileSync(join(copied, "current-build.xml"), "utf8")).toBe(build);
    expect(readFileSync(join(copied, "character.md"), "utf8")).toBe("my goals");
    await expect(main.locator("#build")).toContainText("Level 82");
    await expect(main.locator("#folder")).toHaveText(join(folder, "other"));
  });
});

test.describe("after updating from 0.3.0", () => {
  const ring =
    "Item Class: Rings\nRarity: Rare\nTest Loop\nSapphire Ring\n--------\nItem Level: 75\n--------\n+20% to Fire Resistance";
  test.use({
    settings: { pobBuild: "{folder}/imported-build.xml", theme: "light" },
    files: { "imported-build.xml": build, "data/notes/gear/ring-1.txt": ring },
  });

  test("the build and gear are still there", async ({ app: { main, tab, folder, saved } }) => {
    const now = "Documents/Exile Workbench/characters/Master at Arms/notes";
    expect(readFileSync(join(folder, now, "gear/ring-1.txt"), "utf8")).toBe(ring);
    await tab("settings");
    await expect(main.locator("#build")).toContainText("Level 82 Master at Arms");
    await expect(main.locator("#character")).toHaveValue("Master at Arms");
    expect(saved().pobBuild).toBeUndefined();
    expect(saved().theme).toBe("light");
    expect(readFileSync(join(folder, now, "current-build.xml"), "utf8")).toBe(build);
    await add(main, "Bow");
    await expect(main.locator("#build")).toHaveText("None");
    await main.locator("#character").selectOption("Master at Arms");
    await expect(main.locator("#build")).toContainText("Level 82");
  });
});
