// The tray icon's menu.

import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";

const menu = document.getElementById("menu")!;
const items = [...menu.querySelectorAll("button")];

void getCurrentWebviewWindow().listen("open-menu", async () => {
  const { settings, update } = await invoke<{
    settings: { mode: string; theme: string; textSize: string };
    update: string | null;
  }>("get_status");
  const system = matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark";
  document.documentElement.dataset.theme = settings.theme === "system" ? system : settings.theme;
  document.documentElement.dataset.textSize = settings.textSize;
  for (const item of items) {
    if (item.dataset.mode) item.ariaChecked = String(item.dataset.mode === settings.mode);
    if (item.dataset.choice === "update") {
      item.textContent = update ? `Update Available: v${update}` : "Check for Updates";
    }
  }
  (document.activeElement as HTMLElement | null)?.blur();
  // The empty space around it is for its shadow.
  const { left: edge, width, height } = menu.getBoundingClientRect();
  await invoke("place_menu", { width: width + 2 * edge, height: height + 2 * edge, edge });
});

for (const item of items) {
  const { choice, mode } = item.dataset;
  item.addEventListener(
    "click",
    () => void (mode ? invoke("choose_mode", { mode }) : invoke("choose_in_menu", { choice })),
  );
  // The pointer and the arrow keys move the same highlight.
  item.addEventListener("pointermove", () => item.focus());
  item.addEventListener("pointerleave", () => item.blur());
}
document.addEventListener("keydown", (event) => {
  const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
  if (event.key === "Escape") void invoke("close_menu");
  if (!step) return;
  event.preventDefault();
  const now = items.indexOf(document.activeElement as HTMLButtonElement);
  const next = now < 0 ? (step > 0 ? 0 : items.length - 1) : now + step;
  items[(next + items.length) % items.length].focus();
});
document.addEventListener("contextmenu", (event) => event.preventDefault());
