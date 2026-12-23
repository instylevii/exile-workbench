import {
  el,
  itemCard,
  itemDetails,
  keyWordText,
  type Rarity,
  type ShownItem,
  sectionHeading,
  slotLabel,
  splitName,
  titleCase,
} from "./item";
import type { Market, Search } from "./prices";

// Mirrors the Rust types in src-tauri/core/src/compare.rs.
interface Comparison {
  slot: string;
  name: string;
  rarity: Rarity;
  verdict: string;
  /** Why it is risky. */
  reasons: string[];
  changes: { stat: string; amount: string; note: string; kind: string }[];
  /** Modifiers on the worn item only, that have no effect on the verdict. */
  lost: string[];
}
export interface Report extends ShownItem {
  verdict: string;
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

type Change = Comparison["changes"][number];
const isWorse = ({ kind }: Change) => kind === "warn" || kind === "bad";
const isBetter = ({ kind }: Change) => kind === "good";
const isCapped = ({ note }: Change) => note.endsWith("capped") && !note.endsWith("uncapped");

const reasonRows = (reasons: string[]) =>
  reasons.map((reason) => {
    const line = keyWordText(reason, "wide");
    line.prepend(el("span", "warn", "⚠ "));
    return line;
  });

/** What would change, worst first: the stat, then your total or a note, then by how much. */
function comparisonTable(comparison: Comparison, brief: boolean, slots: number, only: boolean) {
  const { slot, name, rarity, verdict, reasons, changes, lost } = comparison;
  const table = el("div", "table");
  const worn = el("div", "", `Compared With ${slots > 1 ? `${titleCase(slotLabel(slot))} - ` : ""}`);
  worn.append(el("span", `rarity ${rarity}`, splitName(name)[0]));
  // With two slots, says which one the item is better for.
  if (!only) worn.append(" ", el("b", `verdict-text ${verdict}`, verdictText(verdict)));
  table.append(sectionHeading(worn, "Total", "Change"));

  if (!only) table.append(...reasonRows(reasons));

  const rows = (label: string, group: Change[]) => {
    for (const [i, { stat, amount, note, kind }] of group.entries()) {
      // "79% → 29%, uncapped" is already clear from the numbers.
      const total = note.includes("→") ? note.split(", ")[0] : note;
      table.append(
        i ? el("div", "kind") : el("div", "kind first", label),
        keyWordText(stat),
        el("div", "range", total),
        el("div", `amount ${kind}`, amount),
      );
    }
  };
  // Resistances that stay capped change nothing, so they share a line.
  const capped = changes.filter((change) => change.kind === "muted" && isCapped(change));
  rows("Worse", [...changes.filter(({ kind }) => kind === "warn"), ...changes.filter(({ kind }) => kind === "bad")]);
  rows("Better", changes.filter(isBetter));
  rows(
    "Other",
    changes.filter((change) => change.kind === "muted" && !isCapped(change)),
  );
  if (capped.length) {
    const totals = capped.map(({ stat, note }) => {
      const total = note.match(/→ (\S+%)/)?.[1];
      return stat.replace(" Resistance", "") + (total ? ` ${total}` : "");
    });
    table.append(el("div", "kind first", "Capped"), el("div", "rest muted", totals.join(", ")));
  }
  if (!changes.length) table.append(el("div", "wide", "No scored stats change."));
  if (lost.length && brief) {
    const count = lost.length === 1 ? "1 unscored modifier" : `${lost.length} unscored modifiers`;
    table.append(el("div", "rest muted", `Also loses ${count}. See History.`));
  } else if (lost.length) {
    table.append(sectionHeading("Also Loses (Not Scored)"), ...lost.map((text) => keyWordText(text, "rest")));
  }
  return table;
}

/** The verdict and why, then the item's name. */
function answer({ verdict, name, rarity, comparisons }: Report) {
  const heading = el("div", "answer");
  const first = el("div");
  first.append(el("strong", "verdict", verdictText(verdict)));
  heading.append(first);
  // With two slots, each has its own.
  if (comparisons.length === 1) {
    const [{ changes, reasons }] = comparisons;
    const [better, worse] = [changes.filter(isBetter).length, changes.filter(isWorse).length];
    const count = [better && `${better} better`, worse && `${worse} worse`].filter(Boolean).join(", ");
    if (count) first.append(" ", el("span", "muted", count));
    heading.append(...reasonRows(reasons));
  }
  const [title, type] = splitName(name);
  const item = el("div");
  item.append(el("b", `rarity ${rarity}`, title));
  if (type) item.append(el("span", "muted", `, ${type}`));
  heading.append(item);
  return heading;
}

function noteRows(lines: Report["lines"]) {
  if (!lines.length) return [];
  const notes = el("div", "notes");
  for (const { text, kind } of lines) {
    const line = keyWordText(text, kind === "warn" ? "" : kind);
    if (kind === "warn") line.prepend(el("span", "warn", "⚠ "));
    notes.append(line);
  }
  return [notes];
}

/** Just the item, for when comparisons are off. */
export function plainCard(report: Report) {
  const card = itemCard(report);
  // What can't be worn, such as a waystone, has its modifiers here.
  if (!report.slots.length) card.append(...noteRows(report.lines));
  return card;
}

/** `brief` leaves out what can wait until you look at History. */
export function reportCard(report: Report, brief = false): HTMLElement {
  const { verdict, comparisons, slots, lines } = report;
  const card = el("article", `card report ${verdict}`);
  card.append(
    answer(report),
    ...comparisons.map((c) => comparisonTable(c, brief, slots.length, comparisons.length === 1)),
    ...noteRows(lines),
    ...itemDetails(report),
  );
  return card;
}
