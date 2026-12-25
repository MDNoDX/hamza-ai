#!/usr/bin/env node
// Writes THIRD_PARTY_NOTICES.txt: every library linked into or bundled with the app, and the
// license texts they ask us to pass on (LICENSE_COMPLIANCE.md rule 5).
//   node scripts/notices.mjs          write the file
//   node scripts/notices.mjs --check  fail when the file is out of date (CI)
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const OUT = path.join(ROOT, "THIRD_PARTY_NOTICES.txt");
const LICENSE_FILE = /^(licen[cs]e|copying|notice|unlicense|copyright)/i;
const NOT_SHIPPED = new Set(["tests", "test", "examples", "benches", "fuzz", "node_modules", "target"]);

/** Packages published without their license file: the text comes from their own repository. */
const UPSTREAM = [
  [/^(objc2(-.*)?|block2|dispatch2)$/, "objc2.txt"],
  [/^alloc-stdlib$/, "alloc-stdlib.txt"],
  [/^ts-rs(-macros)?$/, "ts-rs.txt"],
  [/^nom-language$/, "nom.txt"],
  [/^tract-extra$/, "tract.txt"],
  [/^dasp_sample$/, "dasp.txt"],
  [/^selectors$/, "mpl-2.0.txt"],
  [/^webview2-com(-.*)?$/, "webview2-com.txt"],
  [/^@react-three\/fiber$/, "react-three-fiber.txt"],
];

const upstream = (file) => readFileSync(path.join(ROOT, "licenses/upstream", file), "utf8");

/** License files of a package, vendored parts included. */
export function findLicenseFiles(dir, depth = 3) {
  const found = [];
  for (const e of readdirSync(dir, { withFileTypes: true }).sort((a, b) => (a.name < b.name ? -1 : 1))) {
    const full = path.join(dir, e.name);
    if (e.isFile() && LICENSE_FILE.test(e.name) && !/\.(rs|js|ts|py|toml|json|html)$/i.test(e.name)) found.push(full);
    else if (e.isDirectory() && LICENSE_FILE.test(e.name)) found.push(...allFiles(full));
    else if (e.isDirectory() && depth > 0 && !NOT_SHIPPED.has(e.name)) found.push(...findLicenseFiles(full, depth - 1));
  }
  return found;
}

const allFiles = (dir) =>
  readdirSync(dir, { withFileTypes: true })
    .filter((e) => e.isFile())
    .map((e) => path.join(dir, e.name))
    .sort();

/** Where MIT is offered as a choice we take it, so the other choices' texts are left out. */
export function chooseTexts(expression, files) {
  const choices = expression.replaceAll("/", " OR ").split(/\s+OR\s+/);
  if (choices.length < 2 || /\bAND\b/.test(expression) || !choices.some((c) => c.trim() === "MIT")) return files;
  const isMit = (f) => /mit/i.test(path.basename(f)) && !/mit-0/i.test(path.basename(f));
  if (!files.some(isMit)) return files;
  return files.filter((f) => isMit(f) || !/apache|zlib|unlicense|bsd|isc|0bsd|mit-0|cc0|blueoak/i.test(path.basename(f)));
}

const run = (cmd, args) => execFileSync(cmd, args, { cwd: ROOT, encoding: "utf8", maxBuffer: 1 << 30 });

/** Both apps carry the same file, so it lists the crates of both systems. */
const PLATFORMS = ["aarch64-apple-darwin", "x86_64-pc-windows-msvc"];

function rustPackages(platform) {
  const meta = JSON.parse(
    run("cargo", ["metadata", "--format-version", "1", "--locked", "--filter-platform", platform]),
  );
  const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
  const packages = new Map(meta.packages.map((p) => [p.id, p]));
  const root = meta.packages.find((p) => p.name === "hamza-desktop").id;
  const seen = new Set([root]);
  const queue = [root];
  while (queue.length > 0) {
    for (const dep of nodes.get(queue.pop()).deps) {
      if (seen.has(dep.pkg) || !dep.dep_kinds.some((k) => k.kind === null)) continue;
      seen.add(dep.pkg);
      queue.push(dep.pkg);
    }
  }
  return [...seen]
    .map((id) => packages.get(id))
    .filter((p) => p.source !== null)
    .map((p) => ({
      name: p.name,
      version: p.version,
      license: p.license ?? "see text",
      url: `https://crates.io/crates/${p.name}/${p.version}`,
      dir: path.dirname(p.manifest_path),
    }));
}

function jsPackages() {
  const byLicense = JSON.parse(run("pnpm", ["licenses", "list", "--prod", "--json", "--recursive"]));
  return Object.entries(byLicense).flatMap(([license, list]) =>
    list
      .filter((p) => !p.name.startsWith("@types/")) // types only, nothing of them is in the bundle
      .flatMap((p) =>
        p.versions.map((version, i) => ({
          name: p.name,
          version,
          license,
          url: `https://www.npmjs.com/package/${p.name}/v/${version}`,
          dir: p.paths[i] ?? p.paths[0],
        })),
      ),
  );
}

const normalize = (text) =>
  text
    .replace(/^\uFEFF/, "")
    .replaceAll("\r\n", "\n")
    .split("\n")
    .map((l) => l.trimEnd())
    .join("\n")
    .trim();

function textsOf(pkg) {
  const files = existsSync(pkg.dir) ? chooseTexts(pkg.license, findLicenseFiles(pkg.dir)) : [];
  if (files.length > 0) return files.map((f) => readFileSync(f, "utf8"));
  const known = UPSTREAM.find(([name]) => name.test(pkg.name));
  if (!known) throw new Error(`${pkg.name} ${pkg.version} (${pkg.license}) has no license file: add its text to licenses/upstream`);
  return [upstream(known[1])];
}

export function render(components) {
  const order = (a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : a.version < b.version ? -1 : a.version > b.version ? 1 : 0);
  const sorted = [...components].sort(order);
  const groups = new Map();
  for (const c of sorted) {
    for (const text of new Set(c.texts.map(normalize))) {
      if (text === "") continue;
      // Same words with other line breaks are the same license.
      const key = text.replace(/\s+/g, " ");
      if (!groups.has(key)) groups.set(key, { text, names: new Set() });
      groups.get(key).names.add(`${c.name} ${c.version}`);
    }
  }
  const line = "=".repeat(80);
  return [
    "HAMZA: third-party notices",
    "",
    "HAMZA itself is under the MIT License (see LICENSE). It contains the open-source software",
    "listed here. The license texts follow the list. The source code of every component,",
    "including those under the Mozilla Public License 2.0, is available at the address next to it.",
    "HAMZA does not modify any of them. Generated by scripts/notices.mjs: do not edit by hand.",
    "",
    ...sorted.map((c) => `- ${c.name} ${c.version} | ${c.license} | ${c.url}`),
    "",
    ...[...groups.values()].flatMap((g) => [line, `Applies to: ${[...g.names].join(", ")}`, line, "", g.text, "", ""]),
  ].join("\n");
}

function build() {
  const rust = new Map(PLATFORMS.flatMap(rustPackages).map((p) => [`${p.name} ${p.version}`, p]));
  const packages = [...rust.values(), ...jsPackages()].map((p) => ({ ...p, texts: textsOf(p) }));
  return render([
    ...packages,
    {
      name: "Rust standard library",
      version: "(stable)",
      license: "MIT OR Apache-2.0",
      url: "https://github.com/rust-lang/rust",
      texts: [upstream("rust-std.txt")],
    },
    {
      name: "Silero VAD",
      version: "(16 kHz model)",
      license: "MIT",
      url: "https://github.com/snakers4/silero-vad",
      texts: [readFileSync(path.join(ROOT, "crates/hamza-voice/models/SILERO_LICENSE"), "utf8")],
    },
  ]);
}

function main() {
  const text = build();
  const count = text.split("\n").filter((l) => /^- .+ \| .+ \| https:/.test(l)).length;
  if (process.argv.includes("--check")) {
    if (!existsSync(OUT) || readFileSync(OUT, "utf8") !== text) {
      console.error("THIRD_PARTY_NOTICES.txt is out of date. Run: node scripts/notices.mjs");
      process.exit(1);
    }
    console.log(`Third-party notices are up to date (${count} components).`);
    return;
  }
  writeFileSync(OUT, text);
  console.log(`Wrote THIRD_PARTY_NOTICES.txt: ${count} components, ${Math.round(text.length / 1024)} KB.`);
}

if (process.argv[1] && fileURLToPath(import.meta.url) === path.resolve(process.argv[1])) main();
