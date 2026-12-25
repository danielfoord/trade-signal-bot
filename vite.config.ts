import { svelte } from "@sveltejs/vite-plugin-svelte";
import { svelteTesting } from "@testing-library/svelte/vite";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [svelte(), svelteTesting()],
  server: { host: "127.0.0.1", port: 1430, strictPort: true },
  // The code editor is one library, loaded from the disk when it is first shown.
  build: { chunkSizeWarningLimit: 600 },
  test: {
    environment: "jsdom",
    include: ["src/**/*.test.ts"],
    coverage: {
      include: ["src/**/*.{ts,svelte}"],
      // These only hand over to the window or the chart library, which jsdom doesn't have.
      exclude: ["src/main.ts", "src/lib/tauri.ts", "src/lib/types.ts", "src/lib/api.ts", "src/components/Chart.svelte"],
      thresholds: { lines: 80 },
    },
  },
});
