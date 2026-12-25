#!/usr/bin/env node
// License gate for JS dependencies that ship in the app bundle (production deps only).
// Fails on any license that is not on the permissive allowlist, including GPL/AGPL/LGPL,
// SSPL, non-commercial and unknown licenses. See docs/licensing/LICENSE_COMPLIANCE.md.
import { execFileSync } from "node:child_process";

const ALLOW = new Set([
  "MIT",
  "MIT-0",
  "Apache-2.0",
  "BSD-2-Clause",
  "BSD-3-Clause",
  "ISC",
  "0BSD",
  "Zlib",
  "Unlicense",
  "CC0-1.0",
  "BlueOak-1.0.0",
  "MPL-2.0",
]);

/** Evaluate an SPDX expression: OR needs one allowed side, AND needs both. */
export function isAllowed(expression) {
  const tokens = expression.replace(/[()]/g, (p) => ` ${p} `).trim().split(/\s+/);
  let i = 0;
  const parseOr = () => {
    let ok = parseAnd();
    while (tokens[i] === "OR") {
      i += 1;
      ok = parseAnd() || ok;
    }
    return ok;
  };
  const parseAnd = () => {
    let ok = parseAtom();
    while (tokens[i] === "AND") {
      i += 1;
      ok = parseAtom() && ok;
    }
    return ok;
  };
  const parseAtom = () => {
    const t = tokens[i++];
    if (t === "(") {
      const ok = parseOr();
      i += 1; // ")"
      return ok;
    }
    if (tokens[i] === "WITH") i += 2; // exceptions only narrow obligations
    return t !== undefined && ALLOW.has(t);
  };
  const ok = parseOr();
  return ok && i >= tokens.length;
}

function main() {
  const raw = execFileSync("pnpm", ["licenses", "list", "--prod", "--json", "--recursive"], {
    encoding: "utf8",
  });
  const byLicense = JSON.parse(raw);
  const failures = [];
  let count = 0;
  for (const [license, packages] of Object.entries(byLicense)) {
    for (const pkg of packages) {
      count += 1;
      if (!isAllowed(license)) failures.push(`${pkg.name}@${pkg.versions.join(",")}: ${license}`);
    }
  }
  if (failures.length > 0) {
    console.error(`License gate FAILED (${failures.length} of ${count} production packages):`);
    for (const f of failures) console.error(`  - ${f}`);
    process.exit(1);
  }
  console.log(`License gate passed: ${count} production packages, all on the allowlist.`);
}

if (import.meta.url === `file://${process.argv[1]}`) main();
