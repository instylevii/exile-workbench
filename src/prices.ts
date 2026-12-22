// Searches the trade site for items like one you copied, and gets going prices from poe.ninja.
// Shown in the overlay and History.

import { invoke } from "@tauri-apps/api/core";
import { el, itemTitle, keyWordText, modifierTable, propertyRow, titleCase, type Modifier, type Rarity } from "./item";
import type { Report } from "./report";

// Mirrors the Rust types in src-tauri/core/src/trade.rs, listing.rs and src-tauri/src/prices.rs.
interface Filter {
  text: string;
  /** What the item has, if it has a number. */
  value: number | null;
  /** The lowest and highest to accept. Null accepts any. */
  min: number | null;
  max: number | null;
  /** The lowest and highest roll of the modifier's tier, if that is known. */
  tier: [number, number] | null;
  on: boolean;
  /** Counts towards `need`. The others are always needed while they are on. */
  counted: boolean;
  /** About the item itself, such as its item level. */
  option: boolean;
}
export interface Search {
  filters: Filter[];
  /** How many of the counted filters an item needs. */
  need: number;
}
export interface Market {
  unique: boolean;
  /** How many there are in the stack. */
  count: number;
}
interface Amount {
  amount: number;
  currency: string;
}
interface Listing extends Amount {
  itemLevel: number;
  listed: string;
  count: number;
  mine: boolean;
  tooCheap: boolean;
  item: {
    name: string;
    rarity: Rarity;
    properties: [string, string][];
    mods: Modifier[];
    marks: string[];
  };
}
interface Prices {
  total: number;
  listings: Listing[];
  estimate: { low: Amount; high: Amount; rough: boolean; ignored: number } | null;
}
/** Mirrors src-tauri/src/ninja.rs. */
interface Going {
  price: Amount;
  stack: Amount | null;
  /** Over a week, as a percentage. */
  change: number | null;
  listed: number | null;
}
/** What the overlay does differently. */
export interface Place {
  /** The panel's size may have changed. */
  resized(): void;
  /** Whether the pointer is on a box to type in. A click there takes the keyboard from the game. */
  allowTyping(allowed: boolean): void;
  /** Takes the keyboard, and gives it back. */
  startTyping(): Promise<unknown>;
  stopTyping(): void;
  /** Gets the details of every listing, to show the one pointed at. */
  details: Details;
}
type Details = (cards: HTMLElement[]) => (card: HTMLElement | null, row: HTMLElement) => void;

/** Copying several items quickly only searches for the last one. */
const SETTLE = 300;
/** The trade site stops counting here. */
const MOST_COUNTED = 10_000;
const SHOWN = 10;

function age(date: string) {
  const minutes = Math.max(0, (Date.now() - Date.parse(date)) / 60_000);
  if (minutes < 1) return "Just now";
  if (minutes < 60) return `${Math.floor(minutes)}m ago`;
  if (minutes < 24 * 60) return `${Math.floor(minutes / 60)}h ago`;
  return `${Math.floor(minutes / 60 / 24)}d ago`;
}

const currencyName = (currency: string) => titleCase(currency.replaceAll("-", " "));
const amountText = ({ amount, currency }: Amount) => `${amount.toLocaleString()} ${currencyName(currency)}`;

/** Next to the row in the main window, on whichever side has more room. */
const floating: Details = () => {
  let shown: HTMLElement | null = null;
  return (card, row) => {
    shown?.remove();
    shown = card;
    if (!card) return;
    card.classList.add("floating");
    document.body.append(card);
    const place = row.getBoundingClientRect();
    const below = innerHeight - place.bottom > place.top;
    const top = below ? place.bottom + 4 : place.top - card.offsetHeight - 4;
    card.style.top = `${Math.max(4, Math.min(top, innerHeight - card.offsetHeight - 4))}px`;
    card.style.left = `${Math.max(4, Math.min(place.left, innerWidth - card.offsetWidth - 4))}px`;
  };
};
const inWindow: Place = { resized() {}, allowTyping() {}, startTyping: async () => {}, stopTyping() {}, details: floating };

function detailsCard(listing: Listing) {
  const { name, rarity, properties, mods, marks } = listing.item;
  const card = el("article", `card item details ${rarity}`);
  card.append(itemTitle(name));
  if (properties.length) card.append(propertyRow(properties));
  if (mods.length) card.append(modifierTable(mods));
  if (marks.length) card.append(el("div", "bad notes", marks.join(", ")));
  card.append(el("div", "muted notes", `Listed for ${amountText(listing)}, ${age(listing.listed).toLowerCase()}`));
  return card;
}

function estimateRows(estimate: Prices["estimate"]) {
  if (!estimate) return [];
  const { low, high, rough, ignored } = estimate;
  const heading = el("div", "group");
  heading.append(el("span", "", "Estimated Price"));
  if (rough) heading.append(el("span", "warn", "Rough"));
  const same = low.currency === high.currency;
  const text =
    same && low.amount === high.amount
      ? amountText(low)
      : `${same ? low.amount.toLocaleString() : amountText(low)} - ${amountText(high)}`;
  const rows = [heading, el("b", "estimate", text)];
  const notes = [];
  if (rough) notes.push("There are few similar listings, or their prices are far apart.");
  if (ignored) notes.push(`Leaves out ${ignored} that ${ignored === 1 ? "looks" : "look"} too cheap to be real.`);
  if (notes.length) rows.push(el("div", "muted small", notes.join(" ")));
  return rows;
}

function listingRows({ total, listings, estimate }: Prices, details: Details) {
  if (!total) return [el("div", "muted", "Nothing like it is listed. Switch something off or lower a minimum.")];
  const table = el("div", "listings");
  const shown = listings.slice(0, SHOWN);
  const cards = shown.map(detailsCard);
  const point = details(cards);
  for (const [i, listing] of shown.entries()) {
    const row = el("div", listing.tooCheap ? "listing off" : "listing");
    row.tabIndex = 0;
    const price = el("div");
    price.append(el("b", "", amountText(listing)));
    if (listing.count > 1) price.append(el("span", "muted", ` ×${listing.count}`));
    if (listing.mine) price.append(" ", el("span", "badge good", "You"));
    if (listing.tooCheap) price.append(" ", el("span", "badge", "Too Cheap"));
    row.append(price, el("div", "range", `Item Level ${listing.itemLevel}`), el("div", "range", age(listing.listed)));
    for (const type of ["mouseenter", "focus"]) row.addEventListener(type, () => point(cards[i], row));
    for (const type of ["mouseleave", "blur"]) row.addEventListener(type, () => point(null, row));
    table.append(row);
  }
  const heading = el("div", "group");
  const found = `${total.toLocaleString()}${total >= MOST_COUNTED ? "+" : ""} found`;
  heading.append(el("span", "", "Cheapest Listings"), el("span", "", found));
  return [...estimateRows(estimate), heading, table];
}

/** The numbers for "Modifiers Needed", which has only a few choices. */
function stepper(name: string, show: () => string, change: (direction: number) => void) {
  const value = el("span", "", show());
  const button = (label: string, title: string, direction: number) => {
    const node = el("button", "", label) as HTMLButtonElement;
    node.type = "button";
    node.title = title;
    node.setAttribute("aria-label", `${title}: ${name}`);
    node.addEventListener("click", () => {
      change(direction);
      value.textContent = show();
    });
    return node;
  };
  const node = el("div", "stepper");
  node.append(button("−", "Less", -1), value, button("+", "More", 1));
  return node;
}

/** The going price on poe.ninja. Fills in when it arrives. */
function goingPrice(report: Report, market: Market, place: Place) {
  const section = el("div");
  const heading = el("div", "group");
  heading.append(el("span", "", "poe.ninja Price"));
  const answer = el("div", "muted", "Loading…");
  section.append(heading, answer);
  const show = async () => {
    try {
      const going = await invoke<Going | null>("going_price", { text: report.text });
      if (!going) {
        answer.textContent = `poe.ninja has no price for this ${market.unique ? "unique" : "item"}.`;
        return;
      }
      const { price, stack, change, listed } = going;
      const row = el("div");
      row.append(el("b", "estimate", amountText(price)));
      if (stack) row.append(el("span", "muted", " each"));
      const notes = [];
      if (change !== null && Math.abs(change) >= 1) {
        notes.push(`${change > 0 ? "Up" : "Down"} ${Math.round(Math.abs(change)).toLocaleString()}% this week`);
      }
      if (listed !== null) notes.push(`${listed.toLocaleString()} listed`);
      answer.replaceWith(row);
      if (stack) section.append(el("div", "", `Your stack of ${market.count.toLocaleString()}: ${amountText(stack)}`));
      if (notes.length) section.append(el("div", "muted small", `${notes.join(", ")}.`));
    } catch (error) {
      answer.textContent = String(error);
      answer.className = "bad";
    }
  };
  void show().then(() => place.resized());
  return section;
}

/** Whether there is any way to price it. */
export const hasPrice = ({ search, market }: Report) => !!(search || market);

/** What it is worth: from the trade site, poe.ninja or both. */
export function pricePanel(report: Report, league: string, place: Place = inWindow) {
  const panel = report.search ? searchPanel(report, league, place) : el("section", "prices");
  if (report.market) {
    const going = goingPrice(report, report.market, place);
    if (report.search) panel.querySelector(".results")!.before(going);
    else panel.append(priceHeading(league), going);
  }
  return panel;
}

function priceHeading(league: string) {
  const heading = el("div", "group");
  heading.append(el("span", "", "Price Check"), el("span", "", league));
  return heading;
}

/** What to search for, and what it found. Searches straight away, then when asked to. */
function searchPanel(report: Report, league: string, place: Place) {
  const search = structuredClone(report.search!);
  const { filters } = search;
  const unique = report.rarity === "unique";
  const counted = () => filters.filter((filter) => filter.on && filter.counted).length;

  const panel = el("section", "prices");
  const list = el("div", "filters");
  const results = el("div", "results");
  results.setAttribute("role", "status");
  const searchButton = el("button", "", "Search") as HTMLButtonElement;
  const browserButton = el("button", "", "Open in Browser");
  const actions = el("div", "actions");
  actions.append(searchButton, browserButton);

  /** A box to type a minimum or maximum in. Empty accepts any. */
  function limit(filter: Filter, end: "min" | "max") {
    const input = document.createElement("input");
    input.type = "text";
    input.inputMode = "decimal";
    input.placeholder = end === "min" ? "Min" : "Max";
    input.setAttribute("aria-label", `${end === "min" ? "Minimum" : "Maximum"}: ${filter.text}`);
    if (filter.tier) input.title = `Its tier rolls ${filter.tier[0]}-${filter.tier[1]}. Empty accepts any.`;
    const show = () => (input.value = filter[end] === null ? "" : String(filter[end]));
    show();
    input.addEventListener("pointerenter", () => place.allowTyping(true));
    input.addEventListener("pointerleave", () => place.allowTyping(false));
    input.addEventListener("pointerdown", async (event) => {
      if (document.activeElement === input && document.hasFocus()) return; // already typing
      event.preventDefault();
      await place.startTyping();
      // The top of the tier is the usual maximum, so it is there to keep or type over.
      if (end === "max" && !input.value && filter.tier) input.value = String(filter.tier[1]);
      input.focus();
      input.select();
    });
    input.addEventListener("keydown", (event) => {
      if (event.key !== "Enter") return;
      input.blur();
      void run();
    });
    input.addEventListener("blur", () => {
      const typed = input.value.trim().replace(",", ".");
      const number = Number(typed);
      if (!typed) filter[end] = null;
      else if (Number.isFinite(number)) filter[end] = number;
      const { min, max } = filter;
      // The one just typed wins.
      if (min !== null && max !== null && min > max) filter[end === "min" ? "max" : "min"] = filter[end];
      for (const other of input.parentElement!.querySelectorAll("input")) {
        const value = filter[other.dataset.end as "min" | "max"];
        other.value = value === null ? "" : String(value);
      }
    });
    input.dataset.end = end;
    return input;
  }
  // Moving to another box keeps the keyboard.
  panel.addEventListener("focusout", () =>
    setTimeout(() => {
      if (!(document.activeElement instanceof HTMLInputElement && document.activeElement.type === "text")) {
        place.stopTyping();
      }
    }),
  );

  function row(filter: Filter) {
    const box = document.createElement("input");
    box.type = "checkbox";
    box.checked = filter.on;
    const label = el("label", filter.on ? "" : "off");
    label.append(box, keyWordText(filter.text));
    box.addEventListener("change", () => {
      filter.on = box.checked;
      if (filter.counted) {
        // Whatever is switched on for a unique matters.
        search.need = unique ? counted() : Math.max(1, Math.min(search.need, counted()));
      }
      drawFilters();
      place.resized();
    });
    const limits = el("div", "limits");
    if (filter.value !== null && filter.on) limits.append(limit(filter, "min"), limit(filter, "max"));
    return [label, limits];
  }

  function drawFilters() {
    list.replaceChildren(...filters.filter((filter) => !filter.option).flatMap(row));
    if (!unique && counted() > 1) {
      const needed = stepper(
        "modifiers needed",
        () => `${search.need} of ${counted()}`,
        (direction) => (search.need = Math.max(1, Math.min(search.need + direction, counted()))),
      );
      list.append(el("div", "muted", "Modifiers Needed"), needed);
    }
    const options = el("div", "options");
    for (const filter of filters.filter((filter) => filter.option)) {
      const option = el("div");
      option.append(...row(filter));
      options.append(option);
    }
    list.append(el("div", "group", "Item"), options);
  }

  const request = () => ({
    text: report.text,
    choice: { filters: filters.map(({ on, min, max }) => [on, min, max]), need: search.need },
  });
  function show(...nodes: HTMLElement[]) {
    results.replaceChildren(...nodes);
    place.resized();
  }
  async function run(delay = 0) {
    if (searchButton.disabled) return;
    searchButton.disabled = true;
    place.details([]);
    show(el("div", "muted notes", "Searching…"));
    await new Promise((resolve) => setTimeout(resolve, delay));
    if (!panel.isConnected) return; // another item has replaced it
    try {
      show(...listingRows(await invoke<Prices>("check_price", request()), place.details));
    } catch (error) {
      show(el("div", "bad notes", String(error)));
    }
    searchButton.disabled = false;
  }
  searchButton.addEventListener("click", () => void run());
  browserButton.addEventListener("click", () =>
    invoke("open_trade_site", request()).catch((error) => show(el("div", "bad notes", String(error)))),
  );

  drawFilters();
  panel.append(priceHeading(league), list, actions, results);
  void run(SETTLE);
  return panel;
}
