import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

// Every Tauri command needs an allow-<name> entry in the main window's capability, or the packaged
// app refuses it at runtime (dev pages with mocks never notice). Phase 11d shipped two commands
// without one; this keeps the three lists in step.
const root = join(__dirname, "..");
const read = (p: string) => readFileSync(join(root, p), "utf8");

const names = (text: string, re: RegExp): string[] => [...text.matchAll(re)].map((m) => m[1] ?? "");
const commands = names(read("src-tauri/build.rs"), /^\s+"([a-z0-9_]+)",/gm);
const permissions: string[] = JSON.parse(read("src-tauri/capabilities/main.json")).permissions;
const called = names(read("src/ipc.ts"), /call<[^>]*>\(\s*"([a-z0-9_]+)"/g);

describe("Tauri command permissions", () => {
  it("allows every built command in the main window", () => {
    expect(commands.length).toBeGreaterThan(50);
    const missing = commands.filter((c) => !permissions.includes(`allow-${c.replace(/_/g, "-")}`));
    expect(missing).toEqual([]);
  });

  it("calls only built commands from the frontend", () => {
    expect(called.length).toBeGreaterThan(50);
    expect(called.filter((c) => !commands.includes(c))).toEqual([]);
  });
});
