// Run with: node --test scripts/notices.test.mjs
import assert from "node:assert/strict";
import { test } from "node:test";
import { chooseTexts, render } from "./notices.mjs";

test("where MIT is a choice only its text is kept, with notices", () => {
  const files = ["/a/LICENSE-APACHE", "/a/LICENSE-MIT", "/a/NOTICE"];
  assert.deepEqual(chooseTexts("MIT OR Apache-2.0", files), ["/a/LICENSE-MIT", "/a/NOTICE"]);
  assert.deepEqual(chooseTexts("MIT/Apache-2.0", files), ["/a/LICENSE-MIT", "/a/NOTICE"]);
});

test("everything is kept when there is no choice", () => {
  const files = ["/a/LICENSE-APACHE", "/a/LICENSE-MIT"];
  assert.deepEqual(chooseTexts("Apache-2.0 AND MIT", files), files);
  assert.deepEqual(chooseTexts("(MIT OR Apache-2.0) AND Unicode-3.0", files), files);
  assert.deepEqual(chooseTexts("MIT OR Apache-2.0", ["/a/LICENSE"]), ["/a/LICENSE"]);
});

test("same text is printed once, a different copyright line is not merged", () => {
  const c = (name, text) => ({ name, version: "1.0.0", license: "MIT", url: `https://x/${name}`, texts: [text] });
  const out = render([c("b", "Copyright A\nMIT words"), c("a", "Copyright A\r\nMIT  words\n"), c("z", "Copyright Z\nMIT words")]);
  assert.match(out, /Applies to: a 1\.0\.0, b 1\.0\.0\n/);
  assert.match(out, /Applies to: z 1\.0\.0\n/);
  assert.equal(out.match(/Applies to:/g).length, 2);
});
