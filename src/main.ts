import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { disable, enable, isEnabled } from "@tauri-apps/plugin-autostart";
import { open } from "@tauri-apps/plugin-dialog";
import {
  el,
  itemTitle,
  modifierTable,
  propertyRow,
  slotLabel,
  titleCase,
  type Modifier,
  type Rarity,
} from "./item";
import { reportCard, type Report } from "./report";

interface Settings {
  dataFolder: string | null;
  pobBuild: string | null;
  mode: "popup" | "both" | "window";
  textSize: "small" | "medium" | "large";
  theme: "system" | "light" | "dark";
  checkUpdates: boolean;
  swapped: { buildSaved: number; slots: string[] };
}
interface Status {
  settings: Settings;
  dataFolderOk: boolean;
  gameActive: boolean;
  buildSummary: string | null;
  buildError: string | null;
  /** Milliseconds since 1970. */
  buildSaved: number;
  isNew: boolean;
  version: string;
  update: string | null;
}
interface GearSlot {
  slot: string;
  /** Its own name if it has one, then its type. */
  name: string | null;
  rarity: Rarity;
  properties: [string, string][];
  mods: Modifier[];
  estimated: boolean;
}

const HISTORY_SIZE = 20;
const $ = <T extends HTMLElement>(selector: string) => document.querySelector<T>(selector)!;
const items = $("#history");
const gear = $("#gear");
const message = $("#message");
const importMessage = $("#import-message");
const textSize = $<HTMLSelectElement>("#text-size");
const theme = $<HTMLSelectElement>("#theme");
const systemLight = matchMedia("(prefers-color-scheme: light)");
const autostart = $<HTMLInputElement>("#autostart");
const checkUpdates = $<HTMLInputElement>("#check-updates");
const mode = $<HTMLSelectElement>("#mode");

let settings: Settings;

function say(text: string, isError = false, place = message) {
  place.textContent = text;
  place.className = isError ? "error" : "";
  place.hidden = !text;
}

/** Runs an action and shows any error instead of failing silently. */
async function attempt(action: () => Promise<void>, place = message) {
  try {
    await action();
  } catch (error) {
    say(String(error), true, place);
  }
}

function showTab(name: string) {
  for (const section of document.querySelectorAll<HTMLElement>("main > section")) {
    section.hidden = section.id !== name;
  }
  for (const button of document.querySelectorAll<HTMLElement>("nav button")) {
    button.setAttribute("aria-current", String(button.dataset.tab === name));
  }
  say("");
  if (name === "gear") void attempt(loadGear);
}

function gearCard({ slot, name, rarity, properties, mods, estimated }: GearSlot) {
  const slotName = titleCase(slotLabel(slot));
  if (!name) {
    const card = el("article", "card");
    card.append(el("strong", "title", slotName), el("div", "muted", "Nothing saved"));
    return card;
  }
  const card = el("article", `card item ${rarity}`);
  card.append(itemTitle(name, `${slotName} - `));
  if (properties.length) {
    const named = properties.map(([property, value]): [string, string] => [
      property === "DPS" && estimated ? "DPS (Estimated)" : property,
      value,
    ]);
    card.append(propertyRow(named));
  }
  if (mods.length) card.append(modifierTable(mods));
  return card;
}

async function loadGear() {
  const slots = await invoke<GearSlot[]>("get_gear");
  gear.replaceChildren(...slots.map(gearCard));
}

function addReport(report: Report) {
  items.querySelector(".empty")?.remove();
  const card = reportCard(report);
  const actions = el("div", "actions");
  for (const slot of report.slots) {
    const button = el("button", "", `Set as ${titleCase(slotLabel(slot))}`);
    button.title = "Save this as the item you're wearing in that slot";
    button.addEventListener("click", () =>
      attempt(async () => {
        await invoke("equip", { slot, text: report.text });
        say(`${report.name} is now your ${slotLabel(slot)}.`);
      }),
    );
    actions.append(button);
  }
  card.append(actions);
  items.prepend(card);
  while (items.children.length > HISTORY_SIZE) items.lastElementChild!.remove();
}

function describeBuild(status: Status) {
  const { pobBuild, swapped } = status.settings;
  if (!pobBuild) return "None yet. Until you import one, only items you save with “Set as …” are compared.";
  if (status.buildError) return status.buildError;
  if (!status.buildSummary) return "Loading…";
  const date = new Date(status.buildSaved).toLocaleDateString(undefined, { dateStyle: "medium" });
  const changes = swapped.buildSaved === status.buildSaved ? swapped.slots.map(slotLabel) : [];
  const since = changes.length ? ` Changed since: ${changes.join(", ")}.` : "";
  return `${status.buildSummary}, ${date}.${since}`;
}

function applyAppearance() {
  const system = systemLight.matches ? "light" : "dark";
  document.documentElement.dataset.textSize = settings.textSize;
  document.documentElement.dataset.theme = settings.theme === "system" ? system : settings.theme;
}

function showWatching(gameActive: boolean) {
  const watching = $("#watching");
  watching.textContent = gameActive
    ? "Ready. Hover over an item in PoE 2 and press Ctrl+C."
    : "Waiting for PoE 2. Items are only read while it's the active window.";
  watching.className = gameActive ? "good" : "muted";
}

async function refresh() {
  const status = await invoke<Status>("get_status");
  settings = status.settings;
  applyAppearance();
  showWatching(status.gameActive);
  const folder = $("#folder");
  folder.textContent = settings.dataFolder ?? "The app's own folder.";
  if (!status.dataFolderOk) folder.textContent += " (missing)";
  folder.className = status.dataFolderOk ? "muted" : "bad";
  $("#own-folder").hidden = !settings.dataFolder;
  if (!status.dataFolderOk) $<HTMLDetailsElement>("#advanced").open = true;
  const build = $("#build");
  build.textContent = describeBuild(status);
  build.className = status.buildError ? "bad" : "muted";
  $("#stop-build").hidden = !settings.pobBuild;
  if (!gear.hidden) await loadGear();
  textSize.value = settings.textSize;
  theme.value = settings.theme;
  mode.value = settings.mode;
  checkUpdates.checked = settings.checkUpdates;
  $("#version").textContent = status.version;
  $("#update").hidden = !status.update;
  $("#update span").textContent = `Version ${status.update} is available. `;
  autostart.checked = await isEnabled();
  return status;
}

async function save(change: Partial<Settings>) {
  try {
    await invoke("save_settings", { settings: { ...settings, ...change } });
    say("Settings saved.");
  } finally {
    await refresh(); // put the controls back if it was refused
  }
}

for (const button of document.querySelectorAll<HTMLElement>("nav button")) {
  button.addEventListener("click", () => showTab(button.dataset.tab!));
}
mode.addEventListener("change", () => attempt(() => save({ mode: mode.value as Settings["mode"] })));
textSize.addEventListener("change", () => attempt(() => save({ textSize: textSize.value as Settings["textSize"] })));
theme.addEventListener("change", () => attempt(() => save({ theme: theme.value as Settings["theme"] })));
systemLight.addEventListener("change", applyAppearance);
autostart.addEventListener("change", () =>
  attempt(async () => {
    await (autostart.checked ? enable() : disable());
    say("Settings saved.");
  }),
);
$("#choose-folder").addEventListener("click", () =>
  attempt(async () => {
    const folder = await open({ directory: true, title: "Choose your data folder" });
    if (folder) await save({ dataFolder: folder });
  }),
);

$("#own-folder").addEventListener("click", () => attempt(() => save({ dataFolder: null })));

const code = $<HTMLInputElement>("#code");
const codeStatus = $("#code-status");
const importButton = $<HTMLButtonElement>("#import button");
let checks = 0;

/** Says whether what's in the box can be imported, and only then allows it. */
async function checkCode() {
  const check = ++checks; // an older answer may arrive after a newer one
  importButton.disabled = true;
  say("", false, importMessage);
  if (!code.value.trim()) {
    codeStatus.hidden = true;
    return;
  }
  let text: string;
  let valid = true;
  try {
    text = `✓ Valid: ${await invoke<string>("check_import", { text: code.value })}`;
  } catch (error) {
    text = `✕ Invalid: ${error}`;
    valid = false;
  }
  if (check !== checks) return;
  codeStatus.textContent = text;
  codeStatus.className = valid ? "good" : "bad";
  codeStatus.hidden = false;
  importButton.disabled = !valid;
}
code.addEventListener("input", () => void checkCode());
// Right-click pastes, like in Path of Building 2.
code.addEventListener("contextmenu", (event) => {
  event.preventDefault();
  void attempt(async () => {
    code.value = (await invoke<string>("read_clipboard")).trim();
    code.focus();
    await checkCode();
  }, importMessage);
});
$("#import").addEventListener("submit", async (event) => {
  event.preventDefault();
  if (importButton.disabled) return;
  importButton.disabled = true;
  say("");
  say("Importing…", false, importMessage);
  await attempt(async () => {
    await invoke("import_build", { text: code.value });
    code.value = "";
    await checkCode();
    await refresh();
    say("Build imported. Your gear is in the Gear tab.", false, importMessage);
  }, importMessage);
  importButton.disabled = !code.value; // a failed download can be tried again
});
$("#stop-build").addEventListener("click", () => attempt(() => save({ pobBuild: null })));

const checkNow = () =>
  attempt(async () => {
    say("Checking for updates…");
    const version = await invoke<string | null>("check_for_update");
    say(version ? "" : "You have the latest version.");
  });
$("#check-now").addEventListener("click", checkNow);
checkUpdates.addEventListener("change", () => attempt(() => save({ checkUpdates: checkUpdates.checked })));
const install = $<HTMLButtonElement>("#install-update");
install.addEventListener("click", async () => {
  install.disabled = true;
  say("Downloading the update…");
  await attempt(() => invoke("install_update")); // the app closes if this works
  install.disabled = false;
});
$("#show-licenses").addEventListener("click", () =>
  attempt(async () => {
    const licenses = $("#licenses");
    if (!licenses.textContent) licenses.textContent = await (await fetch("/licenses.txt")).text();
    licenses.hidden = !licenses.hidden;
    $("#show-licenses").textContent = licenses.hidden ? "Show" : "Hide";
  }),
);

const self = getCurrentWebviewWindow();
void self.listen("check-updates", checkNow);
void self.listen<Report>("report", ({ payload }) => addReport(payload));
void self.listen<boolean>("game-active", ({ payload }) => showWatching(payload));
void self.listen("settings-changed", () => attempt(async () => void (await refresh())));

showTab("items");
void attempt(async () => {
  const status = await refresh();
  if (!status.dataFolderOk) {
    showTab("settings");
    say("Your data folder is missing. Choose it again.", true);
  } else if (status.isNew) {
    showTab("settings");
    say("Welcome! Paste an import code or link to load your gear.");
  }
});
