// Searches the trade site for items like one you copied, and gets going prices from poe.ninja.
// Shown in the overlay and History.

import { Channel, invoke } from "@tauri-apps/api/core";
import {
  el,
  fracturedBadge,
  itemCard,
  keyWordText,
  kindCell,
  type Modifier,
  type ShownItem,
  sectionHeading,
  titleCase,
} from "./item";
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
  /** The item's armour, evasion, energy shield or DPS. */
  total: boolean;
  /** What it would be without quality: the part quality improves, then the rest. Only for totals. */
  plain: [number, number] | null;
  /** Whether it has to be fractured, which is always needed. Null if the site can't search for that. */
  fractured: boolean | null;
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
/** Mirrors src-tauri/src/history.rs. */
export interface Checked {
  /** Milliseconds since 1970. */
  at: number;
  /** The lowest and highest in each currency, the main one first. */
  prices: [Amount, Amount][];
  /** Only for the trade site. The others are from poe.ninja. */
  search: {
    league: string;
    total: number;
    rough: boolean;
    listings: Listings;
    filters: [text: string, min: number | null, max: number | null, fractured: boolean][];
    need: [number, number];
  } | null;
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

/** The trade site stops counting here. */
const MOST_COUNTED = 10_000;
const SHOWN = 10;
const LISTINGS: [Listings, string][] = [
  ["instant", "Instant Buyout"],
  ["inPerson", "In Person"],
  ["both", "Instant Buyout and In Person"],
];

export function age(date: string | number) {
  const minutes = Math.max(0, (Date.now() - new Date(date).getTime()) / 60_000);
  if (minutes < 1) return "Just now";
  if (minutes < 60) return `${Math.floor(minutes)}m ago`;
  if (minutes < 24 * 60) return `${Math.floor(minutes / 60)}h ago`;
  return `${Math.floor(minutes / 60 / 24)}d ago`;
}

/** Without the "ago", for a column that says what it is. */
const shortAge = (date: string) => age(date).replace(" ago", "").replace("Just now", "Now");

const currencyName = (currency: string) => titleCase(currency.replaceAll("-", " "));
const amountOnly = ({ amount }: Amount) => amount.toLocaleString(undefined, { maximumSignificantDigits: 6 });
const amountText = (amount: Amount) => `${amountOnly(amount)} ${currencyName(amount.currency)}`;
/** The same price in the other currencies. */
const otherCurrencies = (prices: string[]) => el("div", "", prices.join("  ·  "));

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

const priceRange = ([low, high]: [Amount, Amount]) =>
  low.amount === high.amount ? amountText(low) : `${amountOnly(low)} - ${amountText(high)}`;
const found = (total: number, league: string) =>
  `${total.toLocaleString()}${total >= MOST_COUNTED ? "+" : ""} found in ${league}`;

/** An item's price checks for History: each price, where and when it is from, then what was searched for. */
export function checkedList(checks: Checked[]) {
  const list = el("div", "checked");
  if (checks.length) list.append(sectionHeading("Price Checks"));
  for (const { at, prices, search } of checks) {
    const row = el("div");
    const price = prices.length ? priceRange(prices[0]) : search?.total ? "No Estimate" : "No Results";
    row.append(el("strong", "", price), " ");
    if (search?.rough) row.append(el("span", "badge warn", "Rough"), " ");
    const time = el("time", "", age(at).toLowerCase()) as HTMLTimeElement;
    time.dateTime = new Date(at).toISOString();
    const source = el("span", "muted", search ? "Trade Site, " : "poe.ninja, ");
    source.append(time);
    if (search) source.append(`, ${found(search.total, search.league)}`);
    row.append(source);
    list.append(row);
    if (search) list.append(el("div", "muted", searchedFor(search)));
  }
  return list;
}

/** Such as "Rare, Item Level (75+), Instant Buyout". */
function searchedFor({ filters, listings, need: [need, counted] }: NonNullable<Checked["search"]>) {
  const texts = filters.map(([text, min, max, fractured]) => {
    // The buttons don't say these either.
    const name = min === null ? text.replace(/^(Rarity|Base): /, "") : text.replace(/^(Sockets|Quality) [\d.]+$/, "$1");
    const limits = max === null ? (min === null ? "" : ` (${min}+)`) : ` (${min ?? 0}-${max})`;
    return `${name}${limits}${fractured ? " Fractured" : ""}`;
  });
  if (need < counted) texts.push(`${need} of ${counted} modifiers`);
  texts.push(LISTINGS.find(([id]) => id === listings)![1]);
  return texts.join(", ");
}

/** The estimated price, then what it is based on. */
function estimateRows({ total, estimate }: Prices, league: string) {
  const answer = el("div");
  const rows = [answer];
  const notes = [found(total, league)];
  if (estimate) {
    const { prices, rough, ignored } = estimate;
    const [main, ...others] = prices.map(priceRange);
    answer.append(el("strong", "estimate", main));
    if (rough) answer.append(" ", el("span", "badge warn", "Rough"));
    if (others.length) rows.push(otherCurrencies(others));
    if (ignored) notes.push(`${ignored} ${ignored === 1 ? "outlier" : "outliers"} excluded`);
  } else {
    answer.append(el("strong", "", total ? "No Estimate" : "No Results"));
    if (!total) rows.push(el("div", "", "Try fewer filters."));
  }
  rows.push(el("div", "muted", notes.join(", ")));
  return rows;
}

/** The lowest and highest, such as "81-82", or just one if they are the same. */
const range = (low: string, high: string) => (low === high ? low : `${low}-${high}`);

/** The cheapest listings. Those at the same price share a row, which opens when it is clicked. */
function listingRows({ total, listings }: Prices, { details, resized }: Place) {
  if (!total) return [];
  const table = el("div", "table listings");
  table.append(sectionHeading("Cheapest Listings", "Item Level", "Listed"));
  const shown = listings.slice(0, SHOWN);
  const cards = shown.map(detailsCard);
  const point = details(cards);
  const label = (listing: Listing) =>
    JSON.stringify([amountText(listing), listing.count, listing.mine, listing.tooCheap]);
  const groups: { listing: Listing; card: HTMLElement }[][] = [];
  for (const [i, listing] of shown.entries()) {
    const last = groups.at(-1);
    if (last && label(last[0].listing) === label(listing)) last.push({ listing, card: cards[i] });
    else groups.push([{ listing, card: cards[i] }]);
  }

  const row = (group: Listing[], card: HTMLElement) => {
    const [listing] = group;
    const node = el("div", listing.tooCheap ? "listing off" : "listing");
    node.tabIndex = 0;
    const price = el("div");
    price.append(el("b", "", amountText(listing)));
    if (listing.count > 1) price.append(el("span", "muted", ` ×${listing.count}`));
    if (group.length > 1) price.append(el("span", "muted", ` ${group.length} listings`));
    if (listing.mine) price.append(" ", el("span", "badge good", "You"));
    if (listing.tooCheap) price.append(" ", el("span", "badge", "Outlier"));
    const levels = group.map(({ itemLevel }) => itemLevel);
    const dates = group.map(({ listed }) => listed).sort();
    node.append(
      el("div", "kind"),
      price,
      el("div", "range", range(String(Math.min(...levels)), String(Math.max(...levels)))),
      el("div", "range", range(shortAge(dates[dates.length - 1]), shortAge(dates[0]))),
    );
    for (const type of ["mouseenter", "focus"]) node.addEventListener(type, () => point(card, node));
    for (const type of ["mouseleave", "blur"]) node.addEventListener(type, () => point(null, node));
    return node;
  };
  for (const group of groups) {
    const first = row(
      group.map(({ listing }) => listing),
      group[0].card,
    );
    table.append(first);
    if (group.length === 1) continue;
    const each = group.map(({ listing, card }) => row([listing], card));
    for (const node of each) node.hidden = true;
    first.setAttribute("role", "button");
    first.ariaExpanded = "false";
    const toggle = () => {
      const open = first.ariaExpanded === "false";
      first.ariaExpanded = String(open);
      for (const node of each) node.hidden = !open;
      resized();
    };
    first.addEventListener("click", toggle);
    first.addEventListener("keydown", (event) => {
      if (event.key !== "Enter" && event.key !== " ") return;
      event.preventDefault();
      toggle();
    });
    table.append(...each);
  }
  return [table];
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
function goingPrice(report: Report, market: Market, league: string, place: Place) {
  const section = el("div", "answer");
  const heading = sectionHeading("poe.ninja Price");
  // The trade site's part says it too.
  const where = report.search ? [] : [el("div", "muted", league)];
  section.append(heading, el("div", "", "Loading…"), ...where);
  let latest = 0;
  const answer = async (currency?: string) => {
    try {
      const going = await invoke<Going | null>("going_price", { text: report.text, currency });
      if (!going) return [el("div", "muted", `poe.ninja has no price for this ${market.unique ? "unique" : "item"}.`)];
      const { price, stack, change, listed } = going;
      const row = el("div");
      const [main, ...others] = price.map(amountText);
      row.append(el("strong", "estimate", main));
      if (stack) row.append(el("span", "muted", " each"));
      const notes = [];
      if (change !== null && Math.abs(change) >= 1) {
        notes.push(`${change > 0 ? "Up" : "Down"} ${Math.round(Math.abs(change)).toLocaleString()}% this week`);
      }
      if (listed !== null) notes.push(`${listed.toLocaleString()} listed`);
      const rows = [row, ...(others.length ? [otherCurrencies(others)] : [])];
      if (stack) {
        const [total, ...rest] = stack.map(amountText);
        rows.push(
          el("div", "", `Your stack of ${market.count.toLocaleString()}: ${total}`),
          ...(rest.length ? [otherCurrencies(rest)] : []),
        );
      }
      if (notes.length) rows.push(el("div", "muted", notes.join(", ")));
      return rows;
    } catch (error) {
      return [el("div", "bad", String(error))];
    }
  };
  const showIn = async (currency?: string) => {
    const mine = ++latest;
    const rows = await answer(currency);
    if (mine !== latest) return; // asked again since
    section.replaceChildren(heading, ...rows, ...where);
    place.resized();
  };
  void showIn();
  return { section, showIn };
}

/** Whether there is any way to price it. */
export const hasPrice = ({ search, market }: Report) => !!(search || market);

/** What it is worth: from poe.ninja, the trade site or both. */
export function pricePanel(report: Report, league: string, place: Place = inWindow) {
  if (!report.search) {
    const panel = el("section", "prices");
    if (report.market) panel.append(goingPrice(report, report.market, league, place).section);
    return panel;
  }
  const going = report.market && goingPrice(report, report.market, league, place);
  const panel = searchPanel(report, league, place, ({ estimate }) => {
    if (estimate) void going?.showIn(estimate.prices[0][0].currency);
  });
  if (going) panel.prepend(going.section);
  return panel;
}

/** What to search for, and what it found. Only searches when asked to, because the trade site limits how often. */
function searchPanel(report: Report, league: string, place: Place, onFound: (prices: Prices) => void) {
  const search = structuredClone(report.search!);
  const { filters } = search;
  const unique = report.rarity === "unique";
  const usual = report.search!;
  const quality = filters.find((filter) => filter.option && filter.text === "Quality");
  /** The quality the armour and so on in the boxes are for. */
  let shownQuality = quality?.value ?? 0;
  const counted = () => filters.filter((filter) => filter.on && filter.counted && !filter.fractured).length;

  const panel = el("section", "prices");
  const answer = el("div", "answer");
  answer.setAttribute("role", "status");
  const list = el("div", "table filters");
  const results = el("div");
  const searchButton = el("button", "end", "Search") as HTMLButtonElement;
  const browserButton = el("button", "", "Open in Browser");
  const actions = el("div", "actions");
  actions.append(browserButton, searchButton);

  /** A box to type a minimum or maximum in. Empty accepts any. */
  function limit(filter: Filter, end: "min" | "max") {
    const input = document.createElement("input");
    input.type = "text";
    input.inputMode = "decimal";
    input.placeholder = "Any";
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
    input.addEventListener("blur", ({ relatedTarget: next }) => {
      const before = [filter.min, filter.max].join();
      const typed = input.value.trim().replace(",", ".");
      const number = Number(typed);
      if (!typed) filter[end] = null;
      else if (Number.isFinite(number)) filter[end] = number;
      const { min, max } = filter;
      // The one just typed wins.
      if (min !== null && max !== null && min > max) filter[end === "min" ? "max" : "min"] = filter[end];
      for (const other of list.querySelectorAll<HTMLInputElement>(`[data-filter="${input.dataset.filter}"]`)) {
        const value = filter[other.dataset.end as "min" | "max"];
        other.value = value === null ? "" : String(value);
      }
      if (filter === quality) changeQuality();
      // Typing in the box of one that is off means it is wanted.
      if (!filter.on && [filter.min, filter.max].join() !== before) {
        switchTo(filter, true);
        // The boxes are new, so the one typed in next is too.
        if (next instanceof HTMLInputElement && next.dataset.end) {
          const { filter: at, end } = next.dataset;
          setTimeout(() => {
            const box = list.querySelector<HTMLInputElement>(`[data-filter="${at}"][data-end="${end}"]`);
            box?.focus();
            box?.select();
          });
        }
      }
      showChanged();
    });
    input.dataset.end = end;
    input.dataset.filter = String(filters.indexOf(filter));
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

  /** Works out the armour and so on again, except for a minimum the player typed. While Quality is
   * off, they are for the usual one. */
  function changeQuality() {
    const before = shownQuality;
    shownQuality = (quality?.on ? quality.min : null) ?? quality?.value ?? 0;
    const at = (i: number, percent: number) => {
      const { value, min, plain } = usual.filters[i];
      if (!plain || min === null || percent === quality?.value) return min;
      const total = plain[0] * (1 + percent / 100) + plain[1];
      return Math.floor((min * total) / value! + 1e-6);
    };
    for (const [i, filter] of filters.entries()) {
      if (!filter.total || filter.min !== at(i, before)) continue;
      filter.min = at(i, shownQuality);
      const box = list.querySelector<HTMLInputElement>(`[data-filter="${i}"]`);
      if (box) box.value = filter.min === null ? "" : String(filter.min);
    }
  }

  /** The boxes to type in, each in its own column. One that is off still shows its minimum. */
  const limits = (filter: Filter) => {
    if (filter.value === null) return [el("div"), el("div")];
    const min = limit(filter, "min");
    if (!filter.on) min.classList.add("off");
    return [min, filter.on ? limit(filter, "max") : el("div")];
  };

  function switchTo(filter: Filter, on: boolean, fractured = filter.fractured) {
    // Whatever is switched on for a unique matters. For others, needing all of them stays that way.
    const all = unique || search.need >= counted();
    filter.on = on;
    filter.fractured = fractured;
    if (filter.counted) search.need = all ? counted() : Math.max(1, Math.min(search.need, counted()));
    if (filter === quality) changeQuality();
    drawFilters();
    showChanged();
    place.resized();
  }

  function row(filter: Filter) {
    const box = document.createElement("input");
    box.type = "checkbox";
    box.checked = filter.on;
    box.addEventListener("change", () => switchTo(filter, box.checked));
    const label = el("label", filter.on ? "" : "off");
    const text = keyWordText(filter.text);
    if (filter.fractured) {
      if (filter.on) text.className = "fractured";
      text.append(" ", fracturedBadge());
    }
    label.append(box, text);
    return [label, ...limits(filter), filter.fractured === null ? tierCell(filter) : fractureButton(filter)];
  }

  /** The tier, which can be clicked to only find items with the modifier fractured. */
  function fractureButton(filter: Filter) {
    const cell = tierCell(filter);
    const button = el("button", "", cell.textContent || "–") as HTMLButtonElement;
    button.type = "button";
    button.title = "Fracture";
    button.setAttribute("aria-label", `Fracture: ${filter.text}`);
    button.ariaPressed = String(filter.fractured);
    button.addEventListener("click", () => {
      switchTo(filter, true, !filter.fractured);
      // Drawing them again replaced the button.
      const place = filters.filter((other) => other.fractured !== null).indexOf(filter);
      list.querySelectorAll<HTMLElement>(".tier button")[place]?.focus({ preventScroll: true });
    });
    cell.replaceChildren(button);
    cell.removeAttribute("title");
    if (filter.fractured) cell.className = "tier fractured";
    return cell;
  }

  /** A button for a number about the item itself, with its minimum inside. */
  function valueButton(filter: Filter) {
    const node = el("div", filter.on ? "value on" : "value");
    // "Sockets 2" has its number in the box.
    const button = el("button", "", filter.text.replace(/ [\d.]+$/, "")) as HTMLButtonElement;
    button.type = "button";
    button.ariaPressed = String(filter.on);
    button.addEventListener("click", () => switchTo(filter, !filter.on));
    const min = limit(filter, "min");
    if (filter.total) min.title = `This item: ${filter.value}`;
    node.append(button, min);
    return node;
  }

  /** Which listings to look at, for this search only. A click changes to the next. */
  function listingsButton() {
    const button = el("button", "on") as HTMLButtonElement;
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
      showChanged();
      place.resized();
    });
    return button;
  }

  /** The item's rarity or base, such as "Rare". It has to be the same while it is pressed. */
  function sameButton(filter: Filter) {
    const button = el("button", "", filter.text.replace(/^(Rarity|Base): /, "")) as HTMLButtonElement;
    button.type = "button";
    button.setAttribute("aria-label", filter.text);
    button.ariaPressed = String(filter.on);
    button.addEventListener("click", () => {
      filter.on = !filter.on;
      button.ariaPressed = String(filter.on);
      showChanged();
    });
    return button;
  }

  function drawFilters() {
    const options = el("div", "options");
    const about = filters.filter((filter) => filter.option);
    for (const start of ["Rarity: ", "Base: "]) {
      options.append(...about.filter((filter) => filter.text.startsWith(start)).map(sameButton));
    }
    options.append(listingsButton());
    const numbers = about.filter((filter) => filter.value !== null);
    // Such as Corrupted.
    const marks = about.filter((filter) => filter.value === null && !/^(Rarity|Base): /.test(filter.text));
    options.append(...marks.map((filter) => el("span", "badge bad", filter.text)));
    // About the item, then its modifiers by kind, in the same order as the item's own card.
    const totals = filters.filter((filter) => filter.total);
    const values = el("div", "options");
    // Armour and evasion stay together when they don't all fit on one line.
    for (const group of [numbers, totals].filter((each) => each.length)) {
      const together = el("div", "options");
      together.append(...group.map(valueButton));
      values.append(together);
    }
    list.replaceChildren(
      sectionHeading("Search For"),
      el("div", "kind first", "Item"),
      options,
      ...(values.firstChild ? [el("div", "kind"), values] : []),
    );
    const mods = filters.filter((filter) => !filter.option && !filter.total);
    if (mods.length) list.append(sectionHeading("Modifiers", "Min", "Max", "Tier"));
    for (const [i, filter] of mods.entries()) list.append(kindCell(filter.kind, mods[i - 1]?.kind), ...row(filter));
    if (!unique && counted() > 1) {
      const needed = stepper(
        "modifiers needed",
        () => `${search.need} of ${counted()}`,
        (direction) => {
          search.need = Math.max(1, Math.min(search.need + direction, counted()));
          showChanged();
        },
      );
      list.append(el("div", "kind first", "Needed"), el("div", "muted", "Modifiers an item must have"), needed);
    }
  }

  const request = () => ({
    text: report.text,
    choice: {
      filters: filters.map(({ on, min, max, fractured }) => [on, min, max, fractured === true]),
      need: search.need,
      listings: search.listings,
    },
  });
  /** The search the results are for. */
  let searched = "";
  /** Makes Search stand out while the results are for something else. */
  function showChanged() {
    searchButton.classList.toggle("primary", JSON.stringify(request()) !== searched);
  }
  function show(...nodes: HTMLElement[]) {
    answer.replaceChildren(sectionHeading("Trade Site Price"), ...nodes);
    results.replaceChildren();
    place.resized();
  }
  const say = (text: string, kind = "") => show(el("div", kind, text), el("div", "muted", league));
  async function run() {
    if (searchButton.disabled) return;
    searchButton.disabled = true;
    place.details([]);
    say("Searching…");
    try {
      const choice = request();
      searched = JSON.stringify(choice);
      showChanged();
      const waiting = new Channel(() => say("Waiting for the trade site…"));
      const prices = await invoke<Prices>("check_price", { ...choice, waiting });
      show(...estimateRows(prices, league));
      results.replaceChildren(...listingRows(prices, place));
      place.resized();
      onFound(prices);
    } catch (error) {
      say(String(error), "bad");
    }
    searchButton.disabled = false;
  }
  searchButton.addEventListener("click", () => void run());
  browserButton.addEventListener("click", () =>
    invoke("open_trade_site", request()).catch((error) => say(String(error), "bad")),
  );

  drawFilters();
  panel.append(answer, list, actions, results);
  say(report.market ? "Select Search for current listings." : "Select Search to check the price.");
  showChanged();
  return panel;
}
