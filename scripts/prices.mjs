// Collects poe.ninja's prices into small files, which the app puts in the player's data folder.
//   node scripts/prices.mjs <folder>
// GitHub runs it about every hour (.github/workflows/prices.yml), as often as poe.ninja has new prices, so
// it is asked once for everyone: https://poe.ninja/docs/api asks apps not to call it from each
// player's PC. The folder can have the files from last time.
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const folder = process.argv[2];
if (!folder) throw new Error("Which folder?");

const kinds = {
  "exchange/current":
    "Currency Fragments Abyss UncutGems LineageSupportGems Essences SoulCores Idols Runes Ritual Expedition Delirium Breach Verisium Forgemarks",
  "stash/current/item":
    "UniqueWeapons UniqueArmours UniqueAccessories UniqueFlasks UniqueCharms UniqueJewels UniqueSanctumRelics UniqueTablets PrecursorTablets",
};
// Names that say more than poe.ninja's own.
const named = { Ritual: "Omens", Delirium: "Liquid Emotions", Breach: "Catalysts", Abyss: "Abyssal Bones" };

const headers = { "User-Agent": "ExileWorkbench-prices (+https://github.com/instylevii/exile-workbench)" };
async function get(path) {
  // One at a time, and not too fast.
  await new Promise((later) => setTimeout(later, 1000));
  const url = `https://poe.ninja/poe2/api/economy/${path}`;
  const answer = await fetch(url, { headers, signal: AbortSignal.timeout(30_000) });
  // The files from last time stay published.
  if (!answer.ok) throw new Error(`${url}: ${answer.status}`);
  return answer.json();
}

const round = (value) => (value ? String(Number(value.toPrecision(3))) : "");
/** One cell. The site writes key words as "[Armour]" or "[Armour|shown like this]". */
const cell = (text) =>
  String(text ?? "")
    .replace(/\[(?:[^\]|]*\|)?([^\]]*)\]/g, "$1")
    .replace(/\s+/g, " ")
    .trim();
const table = (first, columns, rows) =>
  `${[first, columns.join("\t"), ...rows.map((row) => row.map(cell).join("\t"))].join("\n")}\n`;

/** The current league, and its hardcore version. poe.ninja lists the newest first. */
const current = (await get("leagues")).slice(0, 2).map((league) => league.id);
/** Prices here change slowly, so they are only collected every few hours. Hardcore has none. */
const permanent = ["Standard"].filter((league) => !current.includes(league));
const SLOW = 5.5 * 60 * 60 * 1000;
const isRecent = (league) => {
  const file = join(folder, league, "uniques.tsv"); // the last one to be written
  const updated = existsSync(file) && /Updated: (\S+) (\S+) UTC/.exec(readFileSync(file, "utf8"));
  return updated && Date.now() - Date.parse(`${updated[1]}T${updated[2]}Z`) < SLOW;
};
mkdirSync(folder, { recursive: true });
for (const { name } of readdirSync(folder, { withFileTypes: true }).filter((entry) => entry.isDirectory())) {
  // Leagues that have ended.
  if (name !== ".git" && ![...current, ...permanent].includes(name)) rmSync(join(folder, name), { recursive: true });
}
for (const league of [...current, ...permanent.filter((each) => !isRecent(each))]) {
  const currency = [];
  const uniques = [];
  let rates;
  for (const [kind, types] of Object.entries(kinds)) {
    for (const type of types.split(" ")) {
      const {
        core,
        items = [],
        lines = [],
      } = await get(`${kind}/overview?league=${encodeURIComponent(league)}&type=${type}`);
      if (!core?.primary) {
        // Such as a kind of item that a league has none of.
        console.log(`::warning::No ${type} prices for ${league}`);
        continue;
      }
      const inDivine = core.primary === "divine" ? 1 : core.rates.divine;
      const perDivine = (id) => (core.primary === id ? 1 : core.rates[id]) / inDivine;
      rates ??= { exalted: perDivine("exalted"), chaos: perDivine("chaos") };
      const category = named[type] ?? type.replace(/(?<=[a-z])(?=[A-Z])/g, " ");
      const names = new Map(items.map((item) => [item.id, item.name]));
      for (const line of lines.filter((each) => each.primaryValue > 0)) {
        const divine = line.primaryValue * inDivine;
        const price = [round(divine), round(divine * rates.exalted)];
        const change = Math.round((line.sparkline ?? line.sparkLine)?.totalChange ?? 0);
        if (kind.startsWith("exchange")) {
          const traded = round((line.volumePrimaryValue ?? 0) * inDivine);
          const used = line.maxVolumeCurrency;
          currency.push([names.get(line.id) ?? line.id, category, ...price, change, traded, line.id, used]);
          continue;
        }
        const all = ["implicitModifiers", "explicitModifiers", "grantedSkillModifiers", "utilityModifiers"];
        const modifiers = all.flatMap((group) => line[group] ?? []);
        const level = (line.requirementModifiers ?? []).map((each) => /^Level: (\d+)/.exec(cell(each.text))?.[1]);
        uniques.push([
          line.name,
          [line.baseType, line.variant && `(${line.variant})`].filter(Boolean).join(" "),
          category,
          level.find(Boolean),
          line.corrupted ? "yes" : "",
          ...price,
          change,
          line.listingCount,
          modifiers.map((each) => cell(each.text) + (each.optional ? " (not always)" : "")).join("; "),
        ]);
      }
    }
  }
  // Standard only ever has a few.
  if (!rates || currency.length < (permanent.includes(league) ? 5 : 50)) {
    // Such as in the first hours of a league. The files from last time stay.
    console.log(`::warning::Only ${currency.length} prices for ${league}`);
    continue;
  }
  const updated = new Date().toISOString().slice(0, 16).replace("T", " ");
  // The app checks the league in this line.
  const first = `# League: ${league}. Updated: ${updated} UTC. 1 Divine = ${round(rates.exalted)} Exalted = ${round(rates.chaos)} Chaos. Source: poe.ninja`;
  const place = join(folder, league);
  mkdirSync(place, { recursive: true });
  const prices = ["divine", "exalted", "change in 7 days (%)"];
  writeFileSync(
    join(place, "currency.tsv"),
    table(first, ["name", "category", ...prices, "traded (divine)", "id", "traded for"], currency),
  );
  const about = ["name", "base", "category", "level", "corrupted"];
  writeFileSync(join(place, "uniques.tsv"), table(first, [...about, ...prices, "listed", "modifiers"], uniques));
  console.log(`${league}: ${currency.length} currencies, ${uniques.length} uniques`);
}
writeFileSync(
  join(folder, "README.md"),
  `# Path of Exile 2 Prices

Prices from [poe.ninja](https://poe.ninja/poe2/economy), collected every hour for the data folder of [Exile Workbench](https://github.com/instylevii/exile-workbench). For your own project, use [poe.ninja's API](https://poe.ninja/docs/api) instead.

Item data (c) Grinding Gear Games. Not affiliated with Grinding Gear Games or poe.ninja.
`,
);
