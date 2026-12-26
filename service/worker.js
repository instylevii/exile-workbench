// Starts the price collection on GitHub (.github/workflows/prices.yml): about every hour, and when a player
// clicks Refresh in the app. It runs on Cloudflare, because GitHub's own schedule skips most runs and
// the app can't hold a GitHub key. Setup is in service/README.md.
//   GET   how old the prices are, and whether a collection is running
//   POST  the same, but starts a collection first if the prices are old enough
// Anyone can call it. The most they can do is what the timer does anyway: one collection an hour.

const REPO = "https://api.github.com/repos/instylevii/exile-workbench";
const RUNS = `${REPO}/actions/workflows/prices.yml`;
const MINUTE = 60_000;
/** poe.ninja has new prices about once an hour. */
const OLD = 55 * MINUTE;
/** How long to leave it after a collection that failed. */
const RETRY = 10 * MINUTE;
/** A new run takes a moment to be listed. */
const STARTING = MINUTE;
/** So that many players at once don't use up GitHub's limit. */
const KEEP = 10_000;

let kept = { time: 0, status: null };
let started = 0;

async function github(env, address, options = {}) {
  const headers = {
    Accept: "application/vnd.github+json",
    Authorization: `Bearer ${env.GITHUB_KEY}`,
    "User-Agent": "exile-workbench-prices",
    "X-GitHub-Api-Version": "2022-11-28",
  };
  const answer = await fetch(address, { ...options, headers });
  if (!answer.ok) throw new Error(`GitHub: ${answer.status}`);
  return answer;
}

/** `state` is "recent", "old", "running" or "failed". `commit` is where the newest prices are. */
async function check(env) {
  const now = Date.now();
  if (kept.status && now - kept.time < KEEP) return kept.status;
  const [branch, runs] = await Promise.all([
    github(env, `${REPO}/commits/prices`).then((answer) => answer.json()),
    github(env, `${RUNS}/runs?per_page=1`).then((answer) => answer.json()),
  ]);
  const updated = branch.commit.committer.date;
  const last = runs.workflow_runs[0];
  let state = now - Date.parse(updated) < OLD ? "recent" : "old";
  if ((last && last.status !== "completed") || now - started < STARTING) state = "running";
  // A run that ended just now would have made them recent.
  else if (state === "old" && last && now - Date.parse(last.updated_at) < RETRY) state = "failed";
  kept = { time: now, status: { state, updated, commit: branch.sha } };
  return kept.status;
}

async function refresh(env) {
  const status = await check(env);
  if (status.state !== "old" || Date.now() - started < STARTING) return status;
  started = Date.now(); // before waiting, so two calls at once start only one
  try {
    await github(env, `${RUNS}/dispatches`, { method: "POST", body: JSON.stringify({ ref: "main" }) });
  } catch (error) {
    started = 0;
    throw error;
  }
  kept = { time: Date.now(), status: { ...status, state: "running" } };
  return kept.status;
}

export default {
  async fetch(request, env) {
    if (!["GET", "POST"].includes(request.method)) return new Response(null, { status: 405 });
    try {
      return Response.json(await (request.method === "POST" ? refresh(env) : check(env)));
    } catch (error) {
      console.error(error.message);
      return Response.json({ state: "unavailable" }, { status: 502 });
    }
  },
  async scheduled(_event, env) {
    await refresh(env);
  },
};
