import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";
import { describe, expect, it } from "vitest";
import { rewriteXtermToString } from "./frozenPrototypeCompat";

const require = createRequire(import.meta.url);
const xtermPath = join(
  dirname(require.resolve("@xterm/xterm/package.json")),
  "lib",
  "xterm.mjs",
);

/** Imports `modulePath` in a fresh Node process with `Object.prototype` frozen, as in the app. */
function importWithFrozenPrototype(modulePath: string): string {
  const script = `
    Object.freeze(Object.prototype);
    globalThis.window ??= globalThis;
    globalThis.navigator ??= { userAgent: "node", platform: "Linux" };
    globalThis.document ??= {};
    try { await import(${JSON.stringify(pathToFileURL(modulePath).href)}); console.log("OK"); }
    catch (e) { console.log("FAIL " + e.message); }
  `;
  return execFileSync(process.execPath, ["--input-type=module", "-e", script], {
    encoding: "utf8",
  }).trim();
}

describe("frozenPrototypeCompat", () => {
  it("rewrites the single toString assignment", () => {
    expect(
      rewriteXtermToString("var a;(o=>{function s(){}o.toString=s;})(a||={});"),
    ).toBe(
      'var a;(o=>{function s(){}Object.defineProperty(o,"toString",{value:s,writable:!0,configurable:!0});})(a||={});',
    );
  });

  it("fails loudly when the pattern count changes", () => {
    expect(() => rewriteXtermToString("var x=1;")).toThrow(/found 0/);
    expect(() => rewriteXtermToString("a.toString=b;c.toString=d;")).toThrow(
      /found 2/,
    );
  });

  it("makes @xterm/xterm load with a frozen Object.prototype", () => {
    const original = readFileSync(xtermPath, "utf8");
    const dir = mkdtempSync(join(tmpdir(), "fg-xterm-"));
    try {
      const unpatched = join(dir, "unpatched.mjs");
      const patched = join(dir, "patched.mjs");
      writeFileSync(unpatched, original);
      writeFileSync(patched, rewriteXtermToString(original));
      // Guards the premise: if xterm stops throwing, this rewrite can be removed.
      expect(importWithFrozenPrototype(unpatched)).toMatch(/^FAIL /);
      expect(importWithFrozenPrototype(patched)).toBe("OK");
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  }, 30_000);
});
