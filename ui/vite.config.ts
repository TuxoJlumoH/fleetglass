/// <reference types="vitest/config" />
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";
import { frozenPrototypeCompat } from "./vite/frozenPrototypeCompat";

// Tauri convention: fixed dev port, fail instead of picking another one.
export default defineConfig({
  base: "./",
  plugins: [frozenPrototypeCompat(), react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
  },
  build: {
    outDir: "dist",
    emptyOutDir: true,
    target: "es2022",
  },
  test: {
    environment: "jsdom",
    globals: false,
    setupFiles: ["./src/test/setup.ts"],
    include: ["src/**/*.test.{ts,tsx}", "vite/**/*.test.ts"],
    css: false,
  },
});
