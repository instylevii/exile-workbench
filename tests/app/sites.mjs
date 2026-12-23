// Stands in for the trade site, poe.ninja and pobb.in, so tests never reach the real ones.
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

const currency = {
  core: { primary: "divine", rates: { exalted: 200, chaos: 10 } },
  items: [
    { id: "divine", name: "Divine Orb" },
    { id: "exalted", name: "Exalted Orb" },
    { id: "chaos", name: "Chaos Orb" },
  ],
  lines: [
    { id: "divine", primaryValue: 1, maxVolumeCurrency: "exalted" },
    { id: "exalted", primaryValue: 0.005, maxVolumeCurrency: "divine" },
    { id: "chaos", primaryValue: 0.1, maxVolumeCurrency: "exalted" },
  ],
};

export async function startSites() {
  const requests = [];
  /** What each search asked for. */
  const queries = [];
  /** Tests change these to try other answers. */
  const answers = { build: null, busy: false, amounts: null };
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
    if (path.startsWith("/poe.ninja/poe2/api/economy/")) return currency;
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
    response.writeHead(busy ? 429 : found ? 200 : 404, busy ? { "Retry-After": "30" } : {});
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
