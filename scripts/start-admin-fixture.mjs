// Test-only operator site on loopback: the built page behind HTTPS, the fixture API behind it.
// Open https://localhost:8444 to use it by hand; `POST /__fixture/bootstrap` prints a code.
import { spawn } from "node:child_process";
import { once } from "node:events";
import { existsSync, readFileSync } from "node:fs";
import { readFile } from "node:fs/promises";
import http from "node:http";
import https from "node:https";
import { extname, join, normalize, resolve, sep } from "node:path";
import { setTimeout as pause } from "node:timers/promises";

const root = resolve(import.meta.dirname, "..");
const site = join(root, "apps/admin-web/dist");
const api = { hostname: "127.0.0.1", port: 3003 };
const TYPES = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".svg": "image/svg+xml",
  ".woff2": "font/woff2",
  ".woff": "font/woff",
};
// The policies that are deployed, so a page that needs more fails here first. HSTS is left out:
// it would make this browser use https on every port of localhost for a year.
const deployed = readFileSync(
  join(root, "deploy/admin/admin-nginx.conf"),
  "utf8",
);
const header = (name) => {
  const found = deployed.match(
    new RegExp(`add_header ${name} "([^"]+)" always;`),
  );
  if (!found) throw new Error(`deploy/admin/admin-nginx.conf has no ${name}`);
  return found[1];
};
const HEADERS = {
  "cache-control": "no-store",
  "content-security-policy": header("Content-Security-Policy"),
  "cross-origin-opener-policy": header("Cross-Origin-Opener-Policy"),
  "permissions-policy": header("Permissions-Policy"),
  "referrer-policy": "no-referrer",
  "x-content-type-options": "nosniff",
};

function forward(request, response) {
  const headers = { ...request.headers };
  // The proxy decides the address, whatever the client sent. Tests name theirs separately.
  headers["x-real-ip"] = headers["x-fixture-source"] ?? "127.0.0.1";
  delete headers["x-fixture-source"];
  const upstream = http.request(
    { ...api, path: request.url, method: request.method, headers },
    (reply) => {
      response.writeHead(reply.statusCode, reply.headers);
      reply.pipe(response);
    },
  );
  upstream.setTimeout(12_000, () => upstream.destroy());
  upstream.on("error", () => {
    if (!response.headersSent)
      response.writeHead(503, { "cache-control": "no-store" });
    response.end();
  });
  request.pipe(upstream);
}

async function page(pathname, response) {
  const file = normalize(join(site, pathname));
  const asset = extname(pathname) !== "";
  if (asset && !file.startsWith(site + sep))
    return response.writeHead(404).end();
  try {
    const body = await readFile(asset ? file : join(site, "index.html"));
    const type = asset
      ? (TYPES[extname(file)] ?? "application/octet-stream")
      : TYPES[".html"];
    response.writeHead(200, { ...HEADERS, "content-type": type }).end(body);
  } catch {
    response.writeHead(404).end();
  }
}

if (!process.env.DATABASE_URL)
  throw Error("The operator fixture requires DATABASE_URL");
if (!existsSync(join(site, "index.html")))
  throw Error("Run `yarn build:admin` first");
const build = spawn(
  "cargo",
  [
    "build",
    "--locked",
    "-p",
    "liar-admin-server",
    "--example",
    "admin_fixture",
  ],
  { cwd: root, stdio: "inherit" },
);
if ((await once(build, "exit"))[0] !== 0) throw Error("Fixture build failed");
const target = resolve(root, process.env.CARGO_TARGET_DIR || "target");
const binary =
  process.platform === "win32" ? "admin_fixture.exe" : "admin_fixture";
const worker = spawn(join(target, "debug/examples", binary), [], {
  cwd: root,
  stdio: "inherit",
});
let stopping = false;
async function stop(code) {
  if (stopping) return;
  stopping = true;
  server.close();
  server.closeAllConnections();
  // Lets the worker drop its throwaway database.
  if (worker.exitCode === null && worker.signalCode === null) {
    worker.kill("SIGTERM");
    await Promise.race([once(worker, "exit"), pause(5_000)]);
    worker.kill("SIGKILL");
  }
  process.exit(code);
}
worker.on("exit", () => void stop(1));

const certificates = join(root, "tests/fixtures/https");
const server = https.createServer(
  {
    key: readFileSync(join(certificates, "localhost-test-only.key")),
    cert: readFileSync(join(certificates, "localhost-test-only.pem")),
  },
  (request, response) => {
    const { pathname } = new URL(request.url, "https://localhost:8444");
    if (/^\/(api|__fixture)\//.test(pathname)) forward(request, response);
    else void page(pathname, response);
  },
);
for (const signal of ["SIGTERM", "SIGINT"])
  process.on(signal, () => void stop(0));
server.listen(8444, "127.0.0.1");
