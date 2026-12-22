import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { el } from "./item";
import { hasPrice, pricePanel } from "./prices";
import { reportCard, type Report } from "./report";

const root = document.getElementById("report")!;
const self = getCurrentWebviewWindow();
let league = "";

async function loadSettings() {
  const { settings } = await invoke<{ settings: { textSize: string; league: string } }>("get_status");
  document.documentElement.dataset.textSize = settings.textSize;
  league = settings.league;
}

function popupCard(report: Report): HTMLElement {
  const card = reportCard(report, true);
  if (!hasPrice(report)) {
    card.append(el("div", "muted closing", "There's no price check for this kind of item yet."));
  } else if (!league) {
    card.append(el("div", "muted closing", "To see prices here, choose your league in Settings."));
  }
  card.append(el("div", "muted closing", "Press Esc or click elsewhere to close."));
  return card;
}

// The window is hidden until place_popup gives it this size and a position.
void self.listen<Report>("report", async ({ payload }) => {
  let id: number | undefined;
  const size = () => {
    const { width, height } = root.getBoundingClientRect();
    return { width, height };
  };
  const card = popupCard(payload);
  root.replaceChildren(card);
  root.style.minHeight = "";
  // Nothing in a price from poe.ninja can be clicked.
  const clickable = !!(payload.search && league);
  if (hasPrice(payload) && league) {
    // A listing's details cover the item's card. The window is made tall enough for the
    // longest one first, so nothing moves while the player points at them.
    const all = el("div", "all-details");
    const panel = pricePanel(payload, league, {
      resized: () => {
        if (id !== undefined) void invoke("resize_popup", { id, ...size() });
      },
      allowTyping: (allowed) => void invoke("allow_typing", { allowed }),
      startTyping: () => invoke("start_typing"),
      stopTyping: () => void invoke("stop_typing"),
      details: (cards) => {
        all.replaceChildren(...cards);
        card.classList.remove("covered");
        root.style.minHeight = cards.length ? `${all.offsetHeight}px` : "";
        return (shown) => {
          for (const each of cards) each.classList.toggle("shown", each === shown);
          card.classList.toggle("covered", !!shown);
        };
      },
    });
    panel.classList.add("card");
    panel.style.maxHeight = `${screen.availHeight}px`; // scrolls if there is even more
    root.append(panel, all);
  }
  id = await invoke<number>("place_popup", { ...size(), clickable });
});
// The empty part under a shorter card counts as somewhere else.
document.addEventListener("pointerdown", ({ target }) => {
  if (!(target as Element).closest(".card")) void invoke("close_popup");
});
void self.listen("settings-changed", loadSettings);
void loadSettings();
