import { svelte } from "@sveltejs/vite-plugin-svelte";
import { svelteTesting } from "@testing-library/svelte/vite";
import { defineConfig } from "vitest/config";

// TAURI_DEV_HOST is set by `tauri android dev` so a phone can reach the server.
const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
  plugins: [svelte(), svelteTesting()],
  test: { environment: "jsdom" },
  clearScreen: false,
  // scripts/pc-dev.sh runs a second server, which must not share the first's cache.
  cacheDir: process.env.HOMEROOM_VITE_CACHE || "node_modules/.vite",
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host, port: 1421 } : undefined,
  },
});
