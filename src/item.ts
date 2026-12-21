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
  const heading = el("strong", "title", prefix + title);
  if (type) heading.append(el("div", "", type));
  return heading;
}

/** One row of sections: item level, quality, then armour, DPS and so on. */
export function propertyRow(properties: [string, string][]) {
  const row = el("div", "properties");
  for (const [name, value] of properties) {
    const section = keyWordText(name);
    section.append(el("b", "", value));
    row.append(section);
  }
  return row;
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

function modifierText({ text, fractured }: Modifier) {
  const line = keyWordText(text);
  if (fractured) line.append(" ", el("span", "fractured", "Fractured"));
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

const groupNames: Record<Modifier["kind"], string> = {
  rune: "Runes",
  enchant: "Enchantments",
  implicit: "Implicits",
  prefix: "Prefixes",
  suffix: "Suffixes",
  unique: "Unique Modifiers",
  other: "Modifiers",
};

/** Modifiers in groups, with what they could have rolled and their tier on the right. */
export function modifierTable(mods: Modifier[]) {
  const table = el("div", "mods");
  for (const [i, mod] of mods.entries()) {
    const last = mods[i - 1];
    if (last?.kind !== mod.kind) table.append(el("div", "group", groupNames[mod.kind]));
    const tier = el("div", mod.tier === 1 ? "tier top" : "tier");
    // The lines of one modifier share its tier.
    if (mod.tier && (mod.part === null || last?.part !== mod.part)) {
      tier.textContent = `T${mod.tier}`;
      tier.title = mod.tiers ? `Tier ${mod.tier} of ${mod.tiers}. Tier 1 is the best.` : "Tier 1 is the best.";
    }
    const line = modifierText(mod);
    const range = modifierRange(mod);
    if (range.textContent || tier.textContent) {
      table.append(line, range, tier);
    } else {
      line.className = "wide";
      table.append(line);
    }
  }
  return table;
}
