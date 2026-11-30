import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  DEFAULT_SPLIT_RATIO,
  MAX_SPLIT_RATIO,
  MIN_SPLIT_RATIO,
  SPLIT_RATIO_STORAGE_KEY,
  clampSplitRatio,
  initialLayoutState,
  parseSplitRatio,
  reloadLayoutStore,
  useLayoutStore,
} from "./layout";

describe("layout store: split ratio and persistence", () => {
  beforeEach(() => {
    localStorage.clear();
    useLayoutStore.setState(initialLayoutState);
  });

  afterEach(() => {
    localStorage.clear();
    useLayoutStore.setState(initialLayoutState);
    vi.restoreAllMocks();
  });

  describe("parseSplitRatio (fallback on invalid, NaN, out-of-range)", () => {
    it("falls back to 50 for null or empty strings", () => {
      expect(parseSplitRatio(null)).toBe(50);
      expect(parseSplitRatio("")).toBe(50);
      expect(parseSplitRatio("   ")).toBe(50);
    });

    it("falls back to 50 for non-numeric or malformed values", () => {
      expect(parseSplitRatio("abc")).toBe(50);
      expect(parseSplitRatio("NaN")).toBe(50);
      expect(parseSplitRatio("Infinity")).toBe(50);
      expect(parseSplitRatio("-Infinity")).toBe(50);
      expect(parseSplitRatio("true")).toBe(50);
      expect(parseSplitRatio("{}")).toBe(50);
      expect(parseSplitRatio("[]")).toBe(50);
      expect(parseSplitRatio("[50]")).toBe(50);
    });

    it("falls back to 50 for out-of-range values (< 10 or > 90)", () => {
      expect(parseSplitRatio("0")).toBe(50);
      expect(parseSplitRatio("-10")).toBe(50);
      expect(parseSplitRatio("5")).toBe(50);
      expect(parseSplitRatio("9")).toBe(50);
      expect(parseSplitRatio("9.9")).toBe(50);
      expect(parseSplitRatio("90.1")).toBe(50);
      expect(parseSplitRatio("95")).toBe(50);
      expect(parseSplitRatio("100")).toBe(50);
    });

    it("parses valid stored ratios between 10 and 90", () => {
      expect(parseSplitRatio("10")).toBe(10);
      expect(parseSplitRatio("90")).toBe(90);
      expect(parseSplitRatio("50")).toBe(50);
      expect(parseSplitRatio("65")).toBe(65);
      expect(parseSplitRatio("  72  ")).toBe(72);
      expect(parseSplitRatio("33.4")).toBe(33);
      expect(parseSplitRatio("33.6")).toBe(34);
    });
  });

  describe("clampSplitRatio", () => {
    it("clamps values to 10-90 range", () => {
      expect(clampSplitRatio(5)).toBe(MIN_SPLIT_RATIO);
      expect(clampSplitRatio(-20)).toBe(MIN_SPLIT_RATIO);
      expect(clampSplitRatio(95)).toBe(MAX_SPLIT_RATIO);
      expect(clampSplitRatio(150)).toBe(MAX_SPLIT_RATIO);
      expect(clampSplitRatio(50)).toBe(50);
      expect(clampSplitRatio(60)).toBe(60);
    });

    it("falls back to default 50 for NaN or infinite numbers", () => {
      expect(clampSplitRatio(NaN)).toBe(DEFAULT_SPLIT_RATIO);
      expect(clampSplitRatio(Infinity)).toBe(DEFAULT_SPLIT_RATIO);
      expect(clampSplitRatio(-Infinity)).toBe(DEFAULT_SPLIT_RATIO);
    });
  });

  describe("useLayoutStore splitRatio actions and persistence", () => {
    it("defaults to 50% split ratio", () => {
      expect(useLayoutStore.getState().splitRatio).toBe(50);
    });

    it("persists splitRatio to localStorage by default and clamps input", () => {
      useLayoutStore.getState().setSplitRatio(65);
      expect(useLayoutStore.getState().splitRatio).toBe(65);
      expect(localStorage.getItem(SPLIT_RATIO_STORAGE_KEY)).toBe("65");

      // Clamps above 90 to 90
      useLayoutStore.getState().setSplitRatio(99);
      expect(useLayoutStore.getState().splitRatio).toBe(90);
      expect(localStorage.getItem(SPLIT_RATIO_STORAGE_KEY)).toBe("90");

      // Clamps below 10 to 10
      useLayoutStore.getState().setSplitRatio(3);
      expect(useLayoutStore.getState().splitRatio).toBe(10);
      expect(localStorage.getItem(SPLIT_RATIO_STORAGE_KEY)).toBe("10");
    });

    it("skips writing to localStorage when persist is false", () => {
      localStorage.setItem(SPLIT_RATIO_STORAGE_KEY, "50");
      useLayoutStore.getState().setSplitRatio(75, false);

      expect(useLayoutStore.getState().splitRatio).toBe(75);
      expect(localStorage.getItem(SPLIT_RATIO_STORAGE_KEY)).toBe("50");

      useLayoutStore.getState().setSplitRatio(80, { persist: false });
      expect(useLayoutStore.getState().splitRatio).toBe(80);
      expect(localStorage.getItem(SPLIT_RATIO_STORAGE_KEY)).toBe("50");
    });

    it("reloadLayoutStore re-reads valid stored ratio and falls back on corrupted data", () => {
      localStorage.setItem(SPLIT_RATIO_STORAGE_KEY, "72");
      reloadLayoutStore();
      expect(useLayoutStore.getState().splitRatio).toBe(72);

      // Corrupted value falls back to 50
      localStorage.setItem(SPLIT_RATIO_STORAGE_KEY, "invalid-ratio");
      reloadLayoutStore();
      expect(useLayoutStore.getState().splitRatio).toBe(50);

      // Out-of-range value falls back to 50
      localStorage.setItem(SPLIT_RATIO_STORAGE_KEY, "5");
      reloadLayoutStore();
      expect(useLayoutStore.getState().splitRatio).toBe(50);
    });

    it("handles storage throwing gracefully (e.g. disabled storage or quota exceeded)", () => {
      vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
        throw new Error("QuotaExceededError");
      });
      // Should not throw, updates in-memory value
      expect(() => {
        useLayoutStore.getState().setSplitRatio(60);
      }).not.toThrow();
      expect(useLayoutStore.getState().splitRatio).toBe(60);

      vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
        throw new Error("SecurityError");
      });
      expect(() => {
        reloadLayoutStore();
      }).not.toThrow();
      expect(useLayoutStore.getState().splitRatio).toBe(50);
    });
  });
});
