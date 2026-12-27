// The public game and the operator console must not contain each other's code.
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join, resolve } from "node:path";

const root = resolve(import.meta.dirname, "..");
const problems = [];
const files = (folder) =>
  readdirSync(folder, { recursive: true, withFileTypes: true })
    .filter(
      (entry) => entry.isFile() && !entry.parentPath.includes("node_modules"),
    )
    .map((entry) => join(entry.parentPath, entry.name));
const forbid = (paths, words, reason) => {
  for (const path of paths) {
    const text = readFileSync(path, "utf8");
    for (const word of words)
      if (text.includes(word))
        problems.push(`${path.slice(root.length + 1)}: "${word}" ${reason}`);
  }
};

const OPERATOR = ["admin-protocol", "admin-web", "operator.css"];
const GAME = ["@liar/protocol", "@liar/core-bridge", "@liar/web"];
forbid(
  [join(root, "apps/web/package.json"), ...files(join(root, "apps/web/src"))],
  OPERATOR,
  "is operator-only",
);
forbid(
  [
    join(root, "apps/admin-web/package.json"),
    ...files(join(root, "apps/admin-web/src")),
  ],
  GAME,
  "is game-only",
);

const code = (folder) =>
  files(folder).filter((path) =>
    /\.(html|js|css|json|webmanifest)$/.test(path),
  );
const builds = [
  [
    "apps/web/dist",
    [
      "x-liar-admin",
      "liar-admin",
      "OPERATOR CONSOLE",
      "/auth/passkey",
      "/operators/invitations",
    ],
    "must not reach players",
  ],
  [
    "apps/admin-web/dist",
    [
      "googlesyndication",
      "adsbygoogle",
      "serviceWorker",
      "/api/v1/",
      "/api/v2/",
    ],
    "does not belong in the operator console",
  ],
];
for (const [folder, words, reason] of builds) {
  const path = join(root, folder);
  if (existsSync(join(path, "index.html"))) forbid(code(path), words, reason);
  else if (process.argv.includes("--require-builds"))
    problems.push(`${folder} is not built`);
}
// The operator page is served with a policy that blocks inline code and data: resources.
const page = join(root, "apps/admin-web/dist/index.html");
if (
  existsSync(page) &&
  /<script(?![^>]*\ssrc=)|<style|\sstyle=|\son\w+=/i.test(
    readFileSync(page, "utf8"),
  )
)
  problems.push("apps/admin-web/dist/index.html contains inline code");

// Every browser that can use passkeys reads woff2, so the console ships no woff copies (#339).
const assets = join(root, "apps/admin-web/dist/assets");
if (existsSync(assets)) {
  for (const path of files(assets)) {
    if (path.endsWith(".woff"))
      problems.push(`${path.slice(root.length + 1)} is a woff copy`);
    if (
      path.endsWith(".css") &&
      /format\(["']?woff["']?\)/.test(readFileSync(path, "utf8"))
    )
      problems.push(`${path.slice(root.length + 1)} still lists woff fonts`);
  }
}

if (problems.length > 0) {
  console.error(problems.join("\n"));
  process.exit(1);
}
console.log("Operator console and public game are separate.");
