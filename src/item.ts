// How items look, wherever they are shown.

export type Rarity = "normal" | "magic" | "rare" | "unique";
export interface Modifier {
  text: string;
  /** With what each number could have rolled: "+43(40-59) to maximum Life". */
  ranged: string | null;
  kind: "rune" | "enchant" | "implicit" | "prefix" | "suffix" | "unique" | "other";
  fractured: boolean;
  /** Lines with the same number are one modifier. */
  part: number | null;
  /** 1 is the best. */
  tier: number | null;
  tiers: number | null;
}

/** What every view shows about an item. */
export interface ShownItem {
  /** Its own name if it has one, then its type. */
  name: string;
  rarity: Rarity;
  properties: [string, string][];
  mods: Modifier[];
  /** What was done to it, such as "Corrupted". */
  marks: string[];
}

/** Creates an element. Text is never parsed as HTML: it comes from the clipboard. */
export function el(tag: string, className = "", text = ""): HTMLElement {
  const node = document.createElement(tag);
  node.className = className;
  node.textContent = text;
  return node;
}

export const slotLabel = (slot: string) => slot.replaceAll("-", " ");
export const titleCase = (text: string) => text.replace(/\b[a-z]/g, (letter) => letter.toUpperCase());

/** An item's own name and its type. Types never have a comma. */
export const splitName = (name: string) => name.split(/, (?=[^,]*$)/);

/** The item's name, with its type on a second line. */
export function itemTitle(name: string, prefix = "") {
  const [title, type] = splitName(name);
  const heading = el("div", "title", prefix + title);
  if (type) heading.append(el("div", "type", type));
  return heading;
}

/** The heading of a section, with what its columns on the right are. */
export function sectionHeading(text: string | HTMLElement, ...columns: string[]) {
  const heading = el("div", "group");
  heading.append(text instanceof HTMLElement ? text : el("div", "", text));
  for (const column of columns) heading.append(el("div", "column", column));
  return heading;
}

/** Item level, quality, armour and so on, then what was done to it, on the first row of its modifiers. */
function propertyList(properties: [string, string][], marks: string[]) {
  const list = el("div", "rest properties");
  for (const [name, value] of properties) {
    const property = keyWordText(name);
    property.append(" ", el("b", "", value));
    list.append(property);
  }
  list.append(...marks.map((mark) => el("span", "badge bad", mark)));
  return list;
}

/** Key words that stand out in a modifier. The colours are in style.css. */
const topics: [string, RegExp][] = [
  ["fire", /^fire/i],
  ["cold", /^cold/i],
  ["lightning", /^lightning/i],
  ["chaos", /^chaos/i],
  ["life", /life$/i],
  ["mana", /mana$/i],
  // Each kind of armour takes the colour of the attribute it needs.
  ["strength", /^(strength|armour)/i],
  ["dexterity", /^(dexterity|evasion)/i],
  ["intelligence", /^(intelligence|(maximum )?energy)/i],
  ["block", /^block/i],
];
const keyWords =
  /\b((?:fire|cold|lightning|chaos)(?: damage| resistances?)?|(?:maximum )?(?:life|mana|energy shield)|strength|dexterity|intelligence|armour|evasion(?: rating)?|block)\b/i;

/** Text with its key words in their colours. */
export function keyWordText(text: string, className = "") {
  const line = el("div", className);
  // Every odd piece is a key word.
  for (const [i, piece] of text.split(new RegExp(keyWords, "gi")).entries()) {
    line.append(i % 2 ? el("span", topics.find(([, word]) => word.test(piece))![0], piece) : piece);
  }
  return line;
}

export const fracturedBadge = () => el("span", "badge fractured", "Fractured");

function modifierText({ text, fractured }: Modifier) {
  const line = keyWordText(text);
  if (fractured) line.append(" ", fracturedBadge());
  return line;
}

/** What each number could have rolled, in green if it rolled near the top. */
function modifierRange({ text, ranged }: Modifier) {
  const rolls = [...(ranged ?? "").matchAll(/([\d.]+)\(([\d.]+)-([\d.]+)\)/g)].map((m) => m.slice(1).map(Number));
  const cell = el("div", "range", rolls.map(([, min, max]) => `${min}-${max}`).join(", "));
  const spread = rolls.filter(([, min, max]) => max > min);
  const average = spread.reduce((sum, [roll, min, max]) => sum + (roll - min) / (max - min), 0) / spread.length;
  // More of these can be worse, so they aren't judged.
  const unclear = /\b(reduced|less|lose)\b/i.test(text);
  if (average >= 0.75 && !unclear) cell.classList.add("top");
  return cell;
}

const kindNames: Record<Modifier["kind"], string> = {
  rune: "Rune",
  enchant: "Enchant",
  implicit: "Implicit",
  prefix: "Prefix",
  suffix: "Suffix",
  unique: "Unique",
  other: "Other",
};

/** What kind a modifier is, to the left of the first one of each kind. */
export const kindCell = (kind: Modifier["kind"], last?: Modifier["kind"]) =>
  kind === last ? el("div", "kind") : el("div", "kind first", kindNames[kind]);

/** Modifiers by kind, with what they could have rolled and their tier on the right. */
function modifierTable({ mods, properties, marks }: ShownItem) {
  const table = el("div", "table by-kind");
  if (mods.length) table.append(sectionHeading("Modifiers", "Range", "Tier"));
  if (properties.length || marks.length) {
    table.append(el("div", "kind first", "Item"), propertyList(properties, marks));
  }
  for (const [i, mod] of mods.entries()) {
    const last = mods[i - 1];
    table.append(kindCell(mod.kind, last?.kind));
    const joined = mod.part !== null && last?.part === mod.part;
    const tier = el("div", mod.tier === 1 ? "tier top" : "tier");
    // The lines of one modifier share its tier.
    if (mod.tier && !joined) {
      tier.textContent = `T${mod.tier}`;
      tier.title = mod.tiers ? `Tier ${mod.tier} of ${mod.tiers}. Tier 1 is the best.` : "Tier 1 is the best.";
    }
    const line = modifierText(mod);
    const range = modifierRange(mod);
    if (range.textContent || tier.textContent) {
      table.append(line, range, tier);
    } else {
      line.className = "rest";
      table.append(line);
    }
    // Set in a little, under the first line of the same modifier.
    if (joined) line.classList.add("joined");
  }
  return table;
}

/** What an item is and its modifiers. */
export const itemDetails = (item: ShownItem) => {
  const table = modifierTable(item);
  return table.children.length ? [table] : [];
};

/** An item by itself. The Gear tab, History, the overlay and trade listings all use this. */
export function itemCard(item: ShownItem, prefix = "") {
  const card = el("article", `card item ${item.rarity}`);
  card.append(itemTitle(item.name, prefix), ...itemDetails(item));
  return card;
}
