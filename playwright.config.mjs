import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: "tests/app",
  outputDir: "node_modules/.test-results",
  // Only one copy of the app can run, and the clipboard is shared.
  workers: 1,
  timeout: 30_000,
  expect: { timeout: 8_000 },
  forbidOnly: !!process.env.CI,
  maxFailures: process.env.CI ? 5 : 0,
  reporter: process.env.CI ? [["list"], ["github"]] : "list",
  // Live tests count against the player's own search limit. Only `npm run test:live` runs them.
  projects: [
    { name: "offline", testIgnore: "live.spec.mjs" },
    { name: "live", testMatch: "live.spec.mjs" },
  ],
});
