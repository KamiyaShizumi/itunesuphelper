// SPDX-License-Identifier: GPL-3.0-or-later

import { fileURLToPath, URL } from "node:url";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [
    react(),
    {
      name: "woff2-only-desktop-fonts",
      enforce: "pre",
      transform(source, id) {
        if (!/[/\\]@fontsource[/\\]ibm-plex-(?:mono|sans)[/\\][^/\\]+\.css$/.test(id)) return;
        // WebView2 and the current browser preview support WOFF2 throughout.
        return source.replace(/,\s*url\([^)]*\.woff\)\s+format\(['"]woff['"]\)/g, "");
      },
    },
  ],
  resolve: {
    alias: {
      "@": fileURLToPath(new URL("./src", import.meta.url)),
      "@ipc": fileURLToPath(new URL("./ipc/v1", import.meta.url)),
    },
  },
  build: {
    outDir: "dist",
    emptyOutDir: true,
  },
  test: {
    environment: "jsdom",
    setupFiles: ["./src/tests/setup.ts"],
    include: ["src/tests/**/*.test.{ts,tsx}"],
  },
});
