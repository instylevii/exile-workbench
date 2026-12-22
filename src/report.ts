import {
  el,
  itemTitle,
  keyWordText,
  modifierTable,
  propertyRow,
  slotLabel,
  splitName,
  titleCase,
  type Modifier,
  type Rarity,
} from "./item";
import type { Market, Search } from "./prices";

// Mirrors the Rust types in src-tauri/core/src/compare.rs.
interface Comparison {
  slot: string;
  name: string;
  rarity: Rarity;
  verdict: string;
  changes: { stat: string; amount: string; note: string; kind: string }[];
  /** Modifiers on the worn item only, that have no effect on the verdict. */
  lost: string[];
}
export interface Report {
  verdict: string;
  name: string;
  rarity: Rarity;
  properties: [string, string][];
  mods: Modifier[];
  slots: string[];
  comparisons: Comparison[];
  lines: { text: string; kind: string }[];
  /** How to look for its price, if it can be searched for. */
  search: Search | null;
  /** Currency and uniques have a going price on poe.ninja. */
  market: Market | null;
  text: string;
}

const verdictText = (verdict: string) => titleCase(verdict.replaceAll("-", " "));

/** What would change: the stat, then your total or a note, then by how much. */
function comparisonTable({ slot, name, rarity, verdict, changes, lost }: Comparison, brief: boolean, only: boolean) {
  const table = el("div", "mods");
  const heading = el("div", "group versus");
  const worn = el("span", "", `Compared With ${titleCase(slotLabel(slot))} - `);
  worn.append(el("span", `rarity ${rarity}`, splitName(name)[0]));
  heading.append(worn);
  // With two slots, says which one the item is better for.
  if (!only) heading.append(el("b", `verdict-text ${verdict}`, verdictText(verdict)));
  table.append(heading);
  for (const { stat, amount, note, kind } of changes) {
    const change = el("div", `amount ${kind}`, kind === "warn" ? `⚠ ${amount}` : amount);
    table.append(keyWordText(stat), el("div", "range", note), change);
  }
  if (!changes.length) table.append(el("div", "wide", "No scored stats change."));
  if (lost.length && brief) {
    const count = lost.length === 1 ? "1 modifier that isn't" : `${lost.length} modifiers that aren't`;
    table.append(el("div", "wide muted", `Also loses ${count} scored. See History.`));
  } else if (lost.length) {
    table.append(el("div", "group", "Also Loses (Not Scored)"), ...lost.map((text) => keyWordText(text, "wide")));
  }
  return table;
}

/** `brief` leaves out what can wait until you look at History. */
export function reportCard(report: Report, brief = false): HTMLElement {
  const { verdict, name, rarity, properties, mods, comparisons, lines } = report;
  const card = el("article", `card report ${verdict}`);
  const title = itemTitle(name);
  title.classList.add("rarity", rarity);
  card.append(el("strong", "verdict", verdictText(verdict)), title);
  if (properties.length) card.append(propertyRow(properties));
  card.append(...comparisons.map((c) => comparisonTable(c, brief, comparisons.length === 1)));
  if (lines.length) {
    const notes = el("div", "notes");
    for (const { text, kind } of lines) {
      const line = keyWordText(text, kind === "warn" ? "" : kind);
      if (kind === "warn") line.prepend(el("span", "warn", "⚠ "));
      notes.append(line);
    }
    card.append(notes);
  }
  if (mods.length) card.append(modifierTable(mods));
  return card;
}
