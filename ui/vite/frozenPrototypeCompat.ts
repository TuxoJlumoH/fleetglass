import type { Plugin } from "vite";

// The app runs with Tauri's `freezePrototype`, so `Object.prototype` is frozen and a plain
// assignment to an inherited read-only property such as `toString` throws in strict mode.
// @xterm/xterm 6.0.0 does `ns.toString = fn` on a plain object at module load, which throws
// and leaves the whole UI blank. Rewrite that one assignment to `Object.defineProperty`.
const XTERM_MODULE = /[\\/]@xterm[\\/]xterm[\\/]lib[\\/]xterm\.mjs$/;
const TO_STRING_ASSIGNMENT =
  /\b([A-Za-z_$][\w$]*)\.toString=([A-Za-z_$][\w$]*);/g;

/** Rewrites xterm's `x.toString=y;` so it works with a frozen `Object.prototype`. */
export function rewriteXtermToString(code: string): string {
  const matches = code.match(TO_STRING_ASSIGNMENT) ?? [];
  if (matches.length !== 1) {
    throw new Error(
      `frozen-prototype-compat: expected exactly one \`x.toString=y;\` in @xterm/xterm, found ${String(matches.length)}. ` +
        "Check whether the new xterm version still needs this rewrite.",
    );
  }
  return code.replace(
    TO_STRING_ASSIGNMENT,
    'Object.defineProperty($1,"toString",{value:$2,writable:!0,configurable:!0});',
  );
}

export function frozenPrototypeCompat(): Plugin {
  return {
    name: "fleetglass-frozen-prototype-compat",
    enforce: "pre",
    transform(code, id) {
      if (!XTERM_MODULE.test(id.split("?")[0] ?? id)) return null;
      return { code: rewriteXtermToString(code), map: null };
    },
  };
}
