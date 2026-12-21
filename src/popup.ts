import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { el } from "./item";
import { reportCard, type Report } from "./report";

const root = document.getElementById("report")!;
const self = getCurrentWebviewWindow();

async function loadTextSize() {
  const { settings } = await invoke<{ settings: { textSize: string } }>("get_status");
  document.documentElement.dataset.textSize = settings.textSize;
}

function popupCard(report: Report): HTMLElement {
  const card = reportCard(report, true);
  card.append(el("div", "muted closing", "Press Esc or click elsewhere to close."));
  return card;
}

// The window is hidden until place_popup gives it this size and a position.
void self.listen<Report>("report", ({ payload }) => {
  root.replaceChildren(popupCard(payload));
  const { width, height } = root.getBoundingClientRect();
  void invoke("place_popup", { width, height });
});
void self.listen("settings-changed", loadTextSize);
void loadTextSize();
