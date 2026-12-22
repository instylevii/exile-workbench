import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { el, itemTitle } from "./item";
import { hasPrice, pricePanel } from "./prices";
import { plainCard, reportCard, type Report } from "./report";

const root = document.getElementById("report")!;
const self = getCurrentWebviewWindow();
let settings = { textSize: "medium", league: "", compare: true, priceCheck: true };

async function loadSettings() {
  ({ settings } = await invoke<{ settings: typeof settings }>("get_status"));
  document.documentElement.dataset.textSize = settings.textSize;
}

/** What to say when there are no prices, and how to close the overlay. */
function notes(report: Report) {
  const texts = ["Press Esc or click elsewhere to close."];
  if (settings.priceCheck && !hasPrice(report)) texts.unshift("Price check unavailable for this item.");
  else if (settings.priceCheck && !settings.league) {
    texts.unshift("Select a league in Settings to view prices.");
  }
  return texts.map((text) => el("div", "muted closing", text));
}

// The window is hidden until place_popup gives it this size and a position.
void self.listen<Report>("report", async ({ payload }) => {
  let id: number | undefined;
  const size = () => {
    const { width, height } = root.getBoundingClientRect();
    return { width, height };
  };
  const { league, compare } = settings;
  const priced = settings.priceCheck && hasPrice(payload) && !!league;
  root.replaceChildren();
  let card: HTMLElement | undefined;
  if (compare || !priced) {
    card = compare ? reportCard(payload, true) : plainCard(payload);
    card.append(...notes(payload));
    root.append(card);
  }
  root.style.minHeight = "";
  // Nothing in a price from poe.ninja can be clicked.
  const clickable = priced && !!payload.search;
  if (priced) {
    // A listing's details cover the item's card, or go beside the prices. The window is made tall enough for the
    // longest one first, so nothing moves while the player points at them.
    const all = el("div", card ? "all-details" : "all-details beside");
    const panel = pricePanel(payload, league, {
      resized: () => {
        if (id !== undefined) void invoke("resize_popup", { id, ...size() });
      },
      allowTyping: (allowed) => void invoke("allow_typing", { allowed }),
      startTyping: () => invoke("start_typing"),
      stopTyping: () => void invoke("stop_typing"),
      details: (cards) => {
        all.replaceChildren(...cards);
        card?.classList.remove("covered");
        root.style.minHeight = cards.length ? `${all.offsetHeight}px` : "";
        return (shown) => {
          for (const each of cards) each.classList.toggle("shown", each === shown);
          card?.classList.toggle("covered", !!shown);
        };
      },
    });
    panel.classList.add("card");
    panel.style.maxHeight = `${screen.availHeight}px`; // scrolls if there is even more
    if (!card) {
      // The prices list what else there is to know about the item.
      panel.classList.add("item", payload.rarity);
      panel.prepend(itemTitle(payload.name));
      panel.append(...notes(payload));
    }
    root.append(panel);
    if (payload.search) root.append(all);
  }
  root.classList.remove("flipped");
  // Whether it is to the left of the pointer. Prices then go on the near side.
  const [placed, flipped] = await invoke<[number, boolean]>("place_popup", { ...size(), clickable });
  id = placed;
  root.classList.toggle("flipped", flipped);
});
// The empty part under a shorter card counts as somewhere else.
document.addEventListener("pointerdown", ({ target }) => {
  if (!(target as Element).closest(".card")) void invoke("close_popup");
});
void self.listen("settings-changed", loadSettings);
void loadSettings();
