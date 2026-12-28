import { X509Certificate } from "node:crypto";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { defineConfig, mergeConfig, normalizePath } from "vite";
import webConfig from "../../apps/web/vite.config.ts";

export default defineConfig((env) => {
  const origin = new URL(process.env.LIAR_PLAYTEST_ORIGIN!);
  const cert = readFileSync(process.env.LIAR_PLAYTEST_CERT!);
  if (!new X509Certificate(cert).checkHost(origin.hostname))
    throw new Error("The certificate does not match the game hostname.");
  return mergeConfig(webConfig(env), {
    plugins: [
      {
        name: "playtest-login",
        enforce: "pre",
        configurePreviewServer(server) {
          server.middlewares.use("/__fixture", (_req, res) => {
            res.statusCode = 404;
            res.end();
          });
        },
        resolveId(source, importer) {
          if (
            source === "./services/auth/browser" &&
            importer &&
            normalizePath(importer).endsWith("/apps/web/src/main.tsx")
          )
            return resolve(import.meta.dirname, "browser.ts");
        },
      },
    ],
    build: {
      outDir: resolve(import.meta.dirname, "../../.tmp/playtest/dist"),
      emptyOutDir: true,
    },
    preview: {
      host: process.env.LIAR_PLAYTEST_BIND,
      port: Number(origin.port),
      strictPort: true,
      allowedHosts: [origin.hostname],
      https: {
        cert,
        key: readFileSync(process.env.LIAR_PLAYTEST_KEY!),
      },
      proxy: { "/api/": { target: "http://127.0.0.1:3001", ws: true } },
    },
  });
});
