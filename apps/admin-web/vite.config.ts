import preact from "@preact/preset-vite";
import { defineConfig } from "vite";
import { woff2Only } from "./woff2-only";

export default defineConfig({
  plugins: [preact(), woff2Only()],
  // The operator page is served with a policy that allows no inline or data: resources.
  build: { assetsInlineLimit: 0 },
  server: { host: "127.0.0.1", port: 5174, strictPort: true },
});
