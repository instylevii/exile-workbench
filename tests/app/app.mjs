// Runs the real app for a test, with its own settings and stand-ins for every website.

import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test as base, chromium } from "@playwright/test";
import { startSites } from "./sites.mjs";

export { expect } from "@playwright/test";

const target = process.env.CARGO_TARGET_DIR ?? "src-tauri/target";
const program = join(target, "debug", "exile-workbench.exe");

/** Another program may have the clipboard open, so it tries a few times. */
function powershell(command) {
  const script = `$ErrorActionPreference='Stop'; Add-Type -A System.Windows.Forms; for($i=0;;$i++){try{${command};break}catch{if($i -gt 8){throw};Start-Sleep -m 200}}`;
  return execFileSync("powershell", ["-NoProfile", "-STA", "-Command", script], { encoding: "utf8" }).trim();
}
const readClipboard = () =>
  powershell("[Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes([Windows.Forms.Clipboard]::GetText()))");
const writeClipboard = (base64) =>
  powershell(
    `$t=[Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('${base64}')); if($t){[Windows.Forms.Clipboard]::SetText($t)}else{[Windows.Forms.Clipboard]::Clear()}`,
  );
/** Copies text the way the game does. */
export const copy = (text) => writeClipboard(Buffer.from(text.replaceAll("\n", "\r\n")).toString("base64"));

const freePort = () =>
  new Promise((resolve) => {
    const server = createServer().listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      server.close(() => resolve(port));
    });
  });

/** For when the app can't be reached: what its web view was started with. */
const webViews = () =>
  execFileSync(
    "powershell",
    [
      "-NoProfile",
      "-Command",
      "$p=@(Get-CimInstance Win32_Process -Filter \"Name='msedgewebview2.exe'\"); \"Web view processes: $($p.Count)\"; $p | ? CommandLine -like '*exile-workbench.test*' | select -First 1 -Expand CommandLine",
    ],
    { encoding: "utf8" },
  ).trim();

async function connect(port) {
  for (let tries = 0; ; tries++) {
    try {
      const browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`);
      const pages = browser.contexts().flatMap((context) => context.pages());
      const named = {};
      for (const page of pages) named[await page.title()] = page;
      if (named["Exile Workbench"] && named["Exile Workbench Overlay"]) {
        return { browser, main: named["Exile Workbench"], overlay: named["Exile Workbench Overlay"] };
      }
      await browser.close();
    } catch (error) {
      if (tries > 60) throw error;
    }
    if (tries > 60) throw new Error("The app's windows didn't open");
    await new Promise((later) => setTimeout(later, 250));
  }
}

export const test = base.extend({
  /** Settings to start with. Price checks are off unless a test chooses a league. */
  settings: [{}, { option: true }],
  /** Uses the real websites. Only for live tests. */
  live: [false, { option: true }],

  sites: async ({}, use) => {
    const sites = await startSites();
    await use(sites);
    await sites.stop();
  },

  // The user's own clipboard comes back after the tests.
  clipboard: [
    async ({}, use) => {
      const before = readClipboard();
      await use();
      writeClipboard(before);
    },
    { scope: "worker", auto: true },
  ],

  app: async ({ settings, live, sites }, use) => {
    if (!existsSync(program)) throw new Error(`Build the app first: npm run build:test (no ${program})`);
    const folder = mkdtempSync(join(tmpdir(), "exile-workbench-test-"));
    const file = join(folder, "settings.json");
    writeFileSync(file, JSON.stringify({ mode: "popup", checkUpdates: false, ...settings }));
    const port = await freePort();
    const env = {
      ...process.env,
      EXILE_WORKBENCH_CONFIG: folder,
      EXILE_WORKBENCH_ANY_WINDOW: "1",
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}`,
    };
    if (!live) env.EXILE_WORKBENCH_SITES = sites.address;
    // Starts in the tray, so it stays out of the way.
    const running = spawn(program, ["--minimized"], { env, stdio: ["ignore", "ignore", "pipe"] });
    let output = "";
    running.stderr.on("data", (text) => (output += text));
    const closed = new Promise((resolve) => running.once("exit", resolve));
    try {
      const { browser, main, overlay } = await connect(port).catch((error) => {
        const state = running.exitCode === null ? "is still running" : `exited with code ${running.exitCode}`;
        throw new Error(
          `The app ${state}, but its windows can't be reached. ${webViews()}\n${output}\n${error.message}`,
        );
      });
      const errors = [];
      for (const page of [main, overlay]) page.on("pageerror", (error) => errors.push(error));
      const tab = (name) => main.locator(`[data-tab=${name}]`).click();
      await use({ main, overlay, tab, saved: () => JSON.parse(readFileSync(file, "utf8")) });
      await browser.close();
      if (errors.length) throw errors[0];
    } finally {
      running.kill();
      await closed;
      // Its web view can hold on to a file for a moment longer.
      rmSync(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
    }
  },
});
