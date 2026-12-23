// Searches the trade site for items like one you copied, and gets going prices from poe.ninja.
// Shown in the overlay and History.

import { invoke } from "@tauri-apps/api/core";
import { el, itemCard, keyWordText, kindCell, type Modifier, type ShownItem, titleCase } from "./item";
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
  /** The tier of each modifier it adds up, if known. 1 is the best. */
  levels: { tier: number; tiers: number | null }[];
  kind: Modifier["kind"];
  on: boolean;
  /** Counts towards `need`. The others are always needed while they are on. */
  counted: boolean;
  /** About the item itself, such as its item level. */
  option: boolean;
}
/** How sellers trade. */
export type Listings = "instant" | "inPerson" | "both";
export interface Search {
  filters: Filter[];
  /** How many of the counted filters an item needs. */
  need: number;
  listings: Listings;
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
  item: ShownItem;
}
interface Prices {
  total: number;
  listings: Listing[];
  /** The lowest and highest in each currency. The first is the one most listings ask for. */
  estimate: { prices: [Amount, Amount][]; rough: boolean; ignored: number } | null;
}
/** Mirrors src-tauri/src/ninja.rs. */
interface Going {
  /** In each currency, the main one first. */
  price: Amount[];
  stack: Amount[] | null;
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
const LISTINGS: [Listings, string][] = [
  ["instant", "Instant Buyout"],
  ["inPerson", "In Person"],
  ["both", "Instant Buyout and In Person"],
];

function age(date: string) {
  const minutes = Math.max(0, (Date.now() - Date.parse(date)) / 60_000);
  if (minutes < 1) return "Just now";
  if (minutes < 60) return `${Math.floor(minutes)}m ago`;
  if (minutes < 24 * 60) return `${Math.floor(minutes / 60)}h ago`;
  return `${Math.floor(minutes / 60 / 24)}d ago`;
}

const currencyName = (currency: string) => titleCase(currency.replaceAll("-", " "));
const amountOnly = ({ amount }: Amount) => amount.toLocaleString(undefined, { maximumSignificantDigits: 6 });
const amountText = (amount: Amount) => `${amountOnly(amount)} ${currencyName(amount.currency)}`;
/** The same price in the other currencies. */
const otherCurrencies = (prices: string[]) => el("div", "muted", prices.join("  ·  "));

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
const inWindow: Place = {
  resized() {},
  allowTyping() {},
  startTyping: async () => {},
  stopTyping() {},
  details: floating,
};

function detailsCard(listing: Listing) {
  const card = itemCard(listing.item);
  card.classList.add("details");
  card.append(el("div", "muted notes", `Listed for ${amountText(listing)}, ${age(listing.listed).toLowerCase()}`));
  return card;
}

function estimateRows(estimate: Prices["estimate"]) {
  if (!estimate) return [];
  const { prices, rough, ignored } = estimate;
  const heading = el("div", "group");
  heading.append(el("span", "", "Estimated Price"));
  if (rough) heading.append(el("span", "warn", "Rough"));
  const [main, ...others] = prices.map(([low, high]) =>
    low.amount === high.amount ? amountText(low) : `${amountOnly(low)} - ${amountText(high)}`,
  );
  const rows = [heading, el("b", "estimate", main), otherCurrencies(others)];
  const notes = [];
  if (rough) notes.push("Low confidence");
  if (ignored) notes.push(`${ignored} ${ignored === 1 ? "outlier" : "outliers"} excluded`);
  if (notes.length) rows.push(el("div", "muted small", notes.join(", ")));
  return rows;
}

function listingRows({ total, listings, estimate }: Prices, details: Details) {
  if (!total) return [el("div", "muted", "No results. Try fewer filters.")];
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
    if (listing.tooCheap) price.append(" ", el("span", "badge", "Outlier"));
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

/** The tier of a filter's modifier, or of each one it adds up. */
function tierCell({ levels }: Filter) {
  const all = levels.map(({ tier }) => tier);
  const cell = el("div", all.length && all.every((tier) => tier === 1) ? "tier top" : "tier");
  cell.textContent = all.map((tier) => `T${tier}`).join(", ");
  if (all.length > 1) cell.title = `Adds up modifiers of tiers ${all.join(", ")}. Tier 1 is the best.`;
  else if (all.length) {
    const of = levels[0].tiers ? ` of ${levels[0].tiers}` : "";
    cell.title = `Tier ${all[0]}${of}. Tier 1 is the best.`;
  }
  return cell;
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

/**
 * The going price on poe.ninja. Fills in when it arrives.
 * `showIn` shows it in the currency the listings use, so the two are easy to compare.
 */
function goingPrice(report: Report, market: Market, place: Place) {
  const section = el("div");
  const heading = el("div", "group");
  heading.append(el("span", "", "poe.ninja Price"));
  section.append(heading, el("div", "muted", "Loading…"));
  let latest = 0;
  const answer = async (currency?: string) => {
    try {
      const going = await invoke<Going | null>("going_price", { text: report.text, currency });
      if (!going) return [el("div", "muted", `poe.ninja has no price for this ${market.unique ? "unique" : "item"}.`)];
      const { price, stack, change, listed } = going;
      const row = el("div");
      const [main, ...others] = price.map(amountText);
      row.append(el("b", "estimate", main));
      if (stack) row.append(el("span", "muted", " each"));
      const notes = [];
      if (change !== null && Math.abs(change) >= 1) {
        notes.push(`${change > 0 ? "Up" : "Down"} ${Math.round(Math.abs(change)).toLocaleString()}% this week`);
      }
      if (listed !== null) notes.push(`${listed.toLocaleString()} listed`);
      const rows = [row, otherCurrencies(others)];
      if (stack) {
        const [total, ...rest] = stack.map(amountText);
        rows.push(el("div", "", `Your stack of ${market.count.toLocaleString()}: ${total}`), otherCurrencies(rest));
      }
      if (notes.length) rows.push(el("div", "muted small", `${notes.join(", ")}.`));
      return rows;
    } catch (error) {
      return [el("div", "bad", String(error))];
    }
  };
  const showIn = async (currency?: string) => {
    const mine = ++latest;
    const rows = await answer(currency);
    if (mine !== latest) return; // asked again since
    section.replaceChildren(heading, ...rows);
    place.resized();
  };
  void showIn();
  return { section, showIn };
}

/** Whether there is any way to price it. */
export const hasPrice = ({ search, market }: Report) => !!(search || market);

/** What it is worth: from the trade site, poe.ninja or both. */
export function pricePanel(report: Report, league: string, place: Place = inWindow) {
  const going = report.market && goingPrice(report, report.market, place);
  if (!report.search) {
    const panel = el("section", "prices");
    panel.append(priceHeading(league), ...(going ? [going.section] : []));
    return panel;
  }
  const panel = searchPanel(report, league, place, ({ estimate }) => {
    if (estimate) void going?.showIn(estimate.prices[0][0].currency);
  });
  if (going) panel.querySelector(".results")!.before(going.section);
  return panel;
}

function priceHeading(league: string) {
  const heading = el("div", "group");
  heading.append(el("span", "", "Price Check"), el("span", "", league));
  return heading;
}

/** What to search for, and what it found. Searches straight away, then when asked to. */
function searchPanel(report: Report, league: string, place: Place, found: (prices: Prices) => void) {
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
  function limit(filter: Filter, end: "min" | "max", only = false) {
    const input = document.createElement("input");
    input.type = "text";
    input.inputMode = "decimal";
    input.placeholder = only ? "Any" : end === "min" ? "Min" : "Max";
    input.setAttribute("aria-label", `${end === "min" ? "Minimum" : "Maximum"}: ${filter.text}`);
    if (only) input.title = "Minimum";
    else if (filter.tier) input.title = `Its tier rolls ${filter.tier[0]}-${filter.tier[1]}. Empty accepts any.`;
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
      if (only && !input.value) input.value = String(filter.value);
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
    return [label, limits, tierCell(filter)];
  }

  /** Which listings to look at, for this search only. A click changes to the next. */
  function listingsOption() {
    const option = el("div");
    const button = el("button", "") as HTMLButtonElement;
    button.type = "button";
    const at = () => LISTINGS.findIndex(([id]) => id === search.listings);
    const show = () => {
      button.textContent = LISTINGS[at()][1];
      button.setAttribute("aria-label", `Listings: ${button.textContent}`);
    };
    show();
    button.addEventListener("click", () => {
      search.listings = LISTINGS[(at() + 1) % LISTINGS.length][0];
      show();
      place.resized();
    });
    option.append(button);
    return option;
  }

  /** Only finds items of the same rarity while it is pressed. Shows just the rarity, such as "Rare". */
  function rarityButton(filter: Filter) {
    const button = el("button", "", filter.text.replace("Rarity: ", "")) as HTMLButtonElement;
    button.type = "button";
    button.setAttribute("aria-label", filter.text);
    const show = () => {
      button.ariaPressed = String(filter.on);
      button.classList.toggle("off", !filter.on);
    };
    show();
    button.addEventListener("click", () => {
      filter.on = !filter.on;
      show();
    });
    return button;
  }

  function drawFilters() {
    const options = el("div", "options");
    options.append(listingsOption());
    for (const filter of filters.filter((filter) => filter.option)) {
      const option = el("div");
      if (filter.value !== null) option.append(el("span", "", filter.text), limit(filter, "min", true));
      else if (filter.text.startsWith("Base: ")) option.append(row(filter)[0]);
      else if (filter.text.startsWith("Rarity: ")) option.append(rarityButton(filter));
      else option.append(el("span", "bad", filter.text)); // such as Corrupted
      options.append(option);
    }
    const total = (filter: Filter) => {
      const limits = el("div", "limits");
      limits.append(limit(filter, "min", true));
      return [keyWordText(filter.text), limits, tierCell(filter)];
    };
    // About the item, then its modifiers by kind, in the same order as the item's own card.
    const totals = filters.filter((filter) => !filter.option && !filter.counted);
    list.replaceChildren(...[[options], ...totals.map(total)].flatMap((cells) => [el("div", "kind"), ...cells]));
    list.firstElementChild!.textContent = "Item";
    const mods = filters.filter((filter) => filter.counted);
    for (const [i, filter] of mods.entries()) list.append(kindCell(filter.kind, mods[i - 1]?.kind), ...row(filter));
    if (!unique && counted() > 1) {
      const needed = stepper(
        "modifiers needed",
        () => `${search.need} of ${counted()}`,
        (direction) => (search.need = Math.max(1, Math.min(search.need + direction, counted()))),
      );
      list.append(el("div", "muted needed", "Modifiers Needed"), needed);
    }
  }

  const request = () => ({
    text: report.text,
    choice: {
      filters: filters.map(({ on, min, max }) => [on, min, max]),
      need: search.need,
      listings: search.listings,
    },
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
      const prices = await invoke<Prices>("check_price", request());
      show(...listingRows(prices, place.details));
      found(prices);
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
