import preact from "@preact/preset-vite";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [preact()],
  // The operator page is served with a policy that allows no inline or data: resources.
  build: { assetsInlineLimit: 0 },
  server: { host: "127.0.0.1", port: 5174, strictPort: true },
});
