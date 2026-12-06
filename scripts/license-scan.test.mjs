// Run with: node --test scripts/license-scan.test.mjs
import assert from "node:assert/strict";
import { test } from "node:test";
import { isAllowed } from "./license-scan.mjs";

test("permissive licenses pass", () => {
  for (const l of ["MIT", "Apache-2.0", "ISC", "BSD-3-Clause", "Apache-2.0 OR MIT", "(MIT AND Zlib)"]) {
    assert.equal(isAllowed(l), true, l);
  }
});

test("copyleft, non-commercial and unknown licenses fail", () => {
  for (const l of ["GPL-3.0", "AGPL-3.0-only", "LGPL-2.1", "SSPL-1.0", "CC-BY-NC-4.0", "UNKNOWN", "MIT AND GPL-2.0", ""]) {
    assert.equal(isAllowed(l), false, l);
  }
});

test("an OR with one permissive side passes", () => {
  assert.equal(isAllowed("GPL-2.0 OR MIT"), true);
  assert.equal(isAllowed("(GPL-2.0 OR AGPL-3.0) AND MIT"), false);
});
