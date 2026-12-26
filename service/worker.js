// Starts the price collection on GitHub (.github/workflows/prices.yml) every hour, on the hour, because
// GitHub's own schedule skips most runs. It has no address, so only its timer can run it. Setup is in README.md.

const REPO = "https://api.github.com/repos/instylevii/exile-workbench";
/** The timer also runs 10 and 20 minutes past, in case the first try failed. This skips those otherwise. */
const OLD = 35 * 60_000;

async function github(env, path, options = {}) {
  const headers = {
    Accept: "application/vnd.github+json",
    Authorization: `Bearer ${env.GITHUB_KEY}`,
    "User-Agent": "exile-workbench-prices",
    "X-GitHub-Api-Version": "2022-11-28",
  };
  const answer = await fetch(REPO + path, { ...options, headers });
  if (!answer.ok) throw new Error(`GitHub: ${answer.status} for ${path}`);
  return answer;
}

export default {
  async scheduled(_event, env) {
    const newest = await (await github(env, "/commits/prices")).json();
    const age = Date.now() - Date.parse(newest.commit.committer.date);
    if (age < OLD) return;
    await github(env, "/actions/workflows/prices.yml/dispatches", {
      method: "POST",
      body: JSON.stringify({ ref: "main" }),
    });
    console.log(`Started a collection. The prices were ${Math.round(age / 60_000)} minutes old.`);
  },
};
