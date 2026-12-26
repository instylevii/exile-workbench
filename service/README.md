# Price Service

A small [Cloudflare Worker](https://developers.cloudflare.com/workers/) that starts the price collection on GitHub about every hour, and when someone selects **Refresh** in the app. The free plan is enough.

It needs one secret, `GITHUB_KEY`: a GitHub fine-grained token for this repository only, with **Actions: Read and write** and **Contents: Read-only**. The token expires, so replace it with the last command below before then. Never put it in a file.

Run these in this folder:

```sh
npx wrangler login
npx wrangler deploy
npx wrangler secret put GITHUB_KEY
```
