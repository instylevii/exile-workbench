// Collects the licences of everything the app ships into dist/licenses.txt, shown in Settings.
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

const read = (file) => readFileSync(file, "utf8").replaceAll("\r\n", "\n").trim();
const licenceFiles = (folder) =>
  readdirSync(folder, { withFileTypes: true })
    .filter((f) => f.isFile() && /^(licen[cs]e|copying|copyright|notice|unlicense)/i.test(f.name))
    .map((f) => read(join(folder, f.name)));

const metadata = JSON.parse(
  execFileSync(
    "cargo",
    [
      "metadata",
      "--format-version=1",
      "--locked",
      "--filter-platform=x86_64-pc-windows-msvc",
      "--manifest-path=src-tauri/Cargo.toml",
    ],
    { encoding: "utf8", maxBuffer: 1 << 28 },
  ),
);
const packages = metadata.packages
  .filter((p) => p.source)
  .map((p) => ({
    name: `${p.name} ${p.version}`,
    licence: p.license,
    url: p.repository,
    folder: dirname(p.manifest_path),
  }));

for (const name of Object.keys(JSON.parse(read("package.json")).dependencies)) {
  const folder = join("node_modules", name);
  const p = JSON.parse(read(join(folder, "package.json")));
  packages.push({ name: `${name} ${p.version}`, licence: p.license, url: p.repository?.url, folder });
}
packages.sort((a, b) => a.name.localeCompare(b.name));

// Many libraries share the same text, so each text appears once with everything that uses it.
const byText = new Map();
for (const p of packages) {
  const texts = existsSync(p.folder) ? licenceFiles(p.folder) : [];
  for (const text of texts.length ? texts : [`No licence file included. Declared licence: ${p.licence}`]) {
    byText.set(text, [...(byText.get(text) ?? []), p]);
  }
}
const line = "=".repeat(80);
const sections = [...byText].map(
  ([text, users]) =>
    `${line}\n${users.map((p) => `${p.name} (${p.licence}) ${p.url ?? ""}`.trim()).join("\n")}\n\n${text}`,
);
writeFileSync(
  "dist/licenses.txt",
  `${[`Exile Workbench\n\n${read("LICENSE")}`, `${line}\n${read("THIRD-PARTY.md")}`, ...sections].join("\n\n")}\n`,
);
console.log(`dist/licenses.txt: ${packages.length} libraries, ${byText.size} texts`);
