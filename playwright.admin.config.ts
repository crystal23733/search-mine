import { defineConfig, devices } from "@playwright/test";
import { X509Certificate, createHash } from "node:crypto";
import { readFileSync } from "node:fs";

const certificate = new X509Certificate(
  readFileSync("tests/fixtures/https/localhost-test-only.pem"),
);
const pin = createHash("sha256")
  .update(certificate.publicKey.export({ type: "spki", format: "der" }))
  .digest("base64");

/** The operator console: `yarn build:admin`, then DATABASE_URL must name a test server. */
export default defineConfig({
  testDir: "./tests/e2e/admin",
  outputDir: "./test-results/admin",
  // One database and one clock, so accounts are created in order.
  workers: 1,
  fullyParallel: false,
  forbidOnly: Boolean(process.env.CI),
  // A repeated run would meet the operators its first attempt created.
  retries: 0,
  use: {
    ...devices["Desktop Chrome"],
    viewport: { width: 1440, height: 1000 },
    baseURL: "https://localhost:8444",
    locale: "ko-KR",
    timezoneId: "Asia/Seoul",
    trace: "retain-on-failure",
    ignoreHTTPSErrors: true,
    launchOptions: { args: [`--ignore-certificate-errors-spki-list=${pin}`] },
  },
  webServer: {
    command: "node scripts/start-admin-fixture.mjs",
    url: "https://localhost:8444/__fixture/ready",
    ignoreHTTPSErrors: true,
    reuseExistingServer: false,
    timeout: 300_000,
    gracefulShutdown: { signal: "SIGTERM", timeout: 8_000 },
  },
});
