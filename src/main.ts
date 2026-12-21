import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { disable, enable, isEnabled } from "@tauri-apps/plugin-autostart";
import { open } from "@tauri-apps/plugin-dialog";
import { el, reportCard, type Report } from "./report";

interface Settings {
  dataFolder: string | null;
  pobBuild: string | null;
  mode: "auto" | "popup" | "window";
  popupSeconds: number;
  checkUpdates: boolean;
}
interface Status {
  settings: Settings;
  effectiveMode: "popup" | "window";
  dataFolderOk: boolean;
  buildsFolder: string | null;
  buildSummary: string | null;
  buildError: string | null;
  version: string;
  update: string | null;
}
interface GearSlot {
  slot: string;
  name: string | null;
  stats: [string, number][];
  other: string[];
  note: string | null;
}

const HISTORY_SIZE = 20;
const $ = <T extends HTMLElement>(selector: string) => document.querySelector<T>(selector)!;
const items = $("#items");
const gear = $("#gear");
const message = $("#message");
const seconds = $<HTMLInputElement>("#seconds");
const autostart = $<HTMLInputElement>("#autostart");
const checkUpdates = $<HTMLInputElement>("#check-updates");
const modes = document.querySelectorAll<HTMLInputElement>("input[name=mode]");
const slotLabel = (slot: string) => slot.replaceAll("-", " ");

let settings: Settings;
let buildsFolder: string | null = null;

function say(text: string, isError = false) {
  message.textContent = text;
  message.className = isError ? "error" : "";
  message.hidden = !text;
}

/** Runs an action and shows any error instead of failing silently. */
async function attempt(action: () => Promise<void>) {
  try {
    await action();
  } catch (error) {
    say(String(error), true);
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

async function loadGear() {
  const slots = await invoke<GearSlot[]>("get_gear");
  gear.replaceChildren(
    ...slots.map((slot) => {
      const card = el("article", "card");
      card.append(el("strong", "", slotLabel(slot.slot)));
      if (slot.name) {
        card.append(
          el("div", "name", slot.name),
          ...slot.stats.map(([name, value]) => el("div", "info", `${name}: ${value}`)),
          ...slot.other.map((text) => el("div", "muted", text)),
        );
      } else {
        card.append(el("div", "muted", "Nothing saved"));
      }
      if (slot.note) card.append(el("div", "warn", slot.note));
      return card;
    }),
  );
}

function addReport(report: Report) {
  items.querySelector(".empty")?.remove();
  const card = reportCard(report);
  const actions = el("div", "actions");
  // With PoB2 sync on, only weapons still need saving by hand.
  const slots = settings?.pobBuild ? report.slots.filter((s) => s.startsWith("weapon")) : report.slots;
  for (const slot of slots) {
    const button = el("button", "", `Equipped in ${slotLabel(slot)}`);
    button.title = "Save this as the item you're wearing in that slot";
    button.addEventListener("click", () =>
      attempt(async () => {
        await invoke("equip", { slot, text: report.text });
        say(`Saved ${report.name} as ${slotLabel(slot)}.`);
      }),
    );
    actions.append(button);
  }
  card.append(actions);
  items.prepend(card);
  while (items.children.length > HISTORY_SIZE) items.lastElementChild!.remove();
}

async function refresh() {
  const status = await invoke<Status>("get_status");
  settings = status.settings;
  $("#folder").textContent = settings.dataFolder ?? "Not chosen yet";
  buildsFolder = status.buildsFolder;
  const build = $("#build");
  build.textContent = settings.pobBuild
    ? `${settings.pobBuild.split(/[\\/]/).pop()}: ${status.buildError ?? status.buildSummary ?? "loading…"}`
    : "Off. Items you save by hand are used instead.";
  build.className = status.buildError ? "bad" : "muted";
  $("#stop-build").hidden = !settings.pobBuild;
  if (!gear.hidden) await loadGear();
  seconds.value = String(settings.popupSeconds);
  for (const input of modes) input.checked = input.value === settings.mode;
  checkUpdates.checked = settings.checkUpdates;
  $("#version").textContent = `Version ${status.version}`;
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
for (const input of modes) {
  input.addEventListener("change", () => attempt(() => save({ mode: input.value as Settings["mode"] })));
}
seconds.addEventListener("change", () =>
  attempt(() => save({ popupSeconds: Math.round(seconds.valueAsNumber) || 7 })),
);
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

$("#choose-build").addEventListener("click", () =>
  attempt(async () => {
    const file = await open({
      title: "Choose your PoB2 build",
      defaultPath: settings.pobBuild ?? buildsFolder ?? undefined,
      filters: [{ name: "PoB2 build", extensions: ["xml"] }],
    });
    if (file) await save({ pobBuild: file });
  }),
);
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
  }),
);

const self = getCurrentWebviewWindow();
void self.listen("check-updates", checkNow);
void self.listen<Report>("report", ({ payload }) => addReport(payload));
void self.listen("settings-changed", () => attempt(async () => void (await refresh())));

showTab("items");
void attempt(async () => {
  const status = await refresh();
  if (!status.dataFolderOk) {
    showTab("settings");
    say("Welcome! Choose a data folder to get started.");
  }
});
