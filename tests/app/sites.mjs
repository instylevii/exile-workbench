// Stands in for the trade site, the collected prices and pobb.in, so tests never reach the real ones.
import { createServer } from "node:http";

const listing = (seller, amount, currency = "exalted") => ({
  listing: {
    indexed: new Date(Date.now() - 3_600_000).toISOString(),
    price: { amount, currency },
    account: { name: seller },
  },
  item: {
    name: "Listed Loop",
    typeLine: "Sapphire Ring",
    rarity: "Rare",
    ilvl: 78,
    corrupted: true,
    sockets: [{}],
    explicitMods: [
      { description: "+90 to maximum [Life]", mods: [{ tier: "P2", magnitudes: [{ min: "85", max: "99" }] }] },
    ],
  },
});

/** One far below the rest, one of the player's own, and enough others for an estimate. */
export const listings = [
  listing("Bait#1", 1),
  listing("Me#1234", 20),
  ...[20, 21, 22, 23, 24, 25, 26, 28].map((amount, i) => listing(`Seller${i}#1`, amount)),
];

export async function startSites() {
  const requests = [];
  /** What each search asked for. */
  const queries = [];
  /** Tests change these to try other answers. */
  const answers = { build: null, busy: false, amounts: null, limit: null };
  const answer = (path) => {
    if (path.endsWith("/data/leagues")) return { result: [{ id: "Test League", realm: "poe2" }] };
    if (path.includes("/api/trade2/search/")) {
      return { id: "test", total: listings.length, result: listings.map((_, i) => String(i)) };
    }
    if (path.includes("/api/trade2/fetch/")) {
      const ids = path.split("/fetch/")[1].split("?")[0].split(",");
      const priced = (id) => {
        const { listing, item } = listings[id];
        const amount = answers.amounts?.[id] ?? listing.price.amount;
        return { listing: { ...listing, price: { ...listing.price, amount } }, item };
      };
      return { result: ids.map(priced) };
    }
    if (path.startsWith("/raw.githubusercontent.com/instylevii/exile-workbench/prices/Test%20League/")) {
      const about = "# League: Test League. Updated: 2026-12-24 20:00 UTC.";
      if (path.endsWith("/uniques.tsv")) return `${about}\nname\tbase\tdivine\nTest Bow\tWarden Bow\t2\n`;
      return [
        about,
        "name\tdivine\tid\ttraded for",
        "Divine Orb\t1\tdivine\texalted",
        "Exalted Orb\t0.005\texalted\tdivine",
        "Chaos Orb\t0.1\tchaos\texalted",
      ].join("\n");
    }
    if (path.startsWith("/pobb.in/")) return answers.build;
    return null;
  };
  const server = createServer((request, response) => {
    requests.push(request.url);
    let sent = "";
    request.on("data", (part) => (sent += part));
    request.on("end", () => {
      if (request.url.includes("/api/trade2/search/")) queries.push(JSON.parse(sent).query);
    });
    const busy = answers.busy && request.url.includes("/search/");
    const found = busy ? { error: { message: "Too many" } } : answer(request.url);
    const limit = answers.limit && request.url.includes("/search/") && !busy;
    const [rule, state] = answers.limit ?? [];
    const limits = { "X-Rate-Limit-Rules": "Ip", "X-Rate-Limit-Ip": rule, "X-Rate-Limit-Ip-State": state };
    response.writeHead(busy ? 429 : found ? 200 : 404, busy ? { "Retry-After": "30" } : limit ? limits : {});
    response.end(typeof found === "string" ? found : JSON.stringify(found));
  });
  await new Promise((ready) => server.listen(0, "127.0.0.1", ready));
  return {
    address: `http://127.0.0.1:${server.address().port}`,
    requests,
    queries,
    answers,
    searches: () => requests.filter((path) => path.includes("/api/trade2/search/")).length,
    stop: () =>
      new Promise((stopped) => {
        server.closeAllConnections();
        server.close(stopped);
      }),
  };
}
