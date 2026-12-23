import { execFileSync } from "node:child_process";
import { readFile, mkdtemp, rm, writeFile, rename } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { randomUUID } from "node:crypto";
import { request } from "../src/cli/client.js";
import { bundle } from "../src/cli/bundle.js";
import { lintDesign } from "../src/core/ai.js";
import { chromium } from "playwright-core";
const [id, frame, repo] = process.argv.slice(2);
if (!repo) throw Error("Informe projeto, tela e repositório");
const project = await request("/api/projects/" + encodeURIComponent(id));
if (
  !project.document.nodes.some(
    (n) => n.id === frame && n.type === "frame" && !n.parentId,
  )
)
  throw Error("Selecione uma tela raiz");
const git = (dir, ...args) =>
  execFileSync("git", ["-C", resolve(dir), ...args], {
    encoding: "utf8",
  }).trim();
const key = "imhotep-r" + project.revision + "-" + randomUUID().slice(0, 8);
const tmp = await mkdtemp(join(tmpdir(), "imhotep-")),
  tree = join(tmp, "tree");
let added = false,
  done = false;
try {
  const { dir } = await bundle(project, frame, tmp);
  const checks = [];
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH,
    chromiumSandbox: true,
  });
  try {
    for (const width of [390, 1440]) {
      const page = await browser.newPage({ viewport: { width, height: 900 } });
      await page.route(/^https?:/, (r) => r.abort());
      page.on("pageerror", (err) => checks.push({ width, error: err.message }));
      await page.setContent(await readFile(join(dir, "index.html"), "utf8"));
      await page.evaluate(() => document.fonts.ready);
      checks.push({
        width,
        overflow: await page.evaluate(() =>
          Math.max(0, document.documentElement.scrollWidth - innerWidth),
        ),
      });
      await page.screenshot({ path: join(dir, width + ".png") });
      await page.close();
    }
  } finally {
    await browser.close();
  }
  await writeFile(
    join(dir, "review.json"),
    JSON.stringify({ checks, lint: lintDesign(project.document) }, null, 2),
  );
  git(repo, "worktree", "add", "-b", key, tree, "HEAD");
  added = true;
  await rename(dir, join(tree, key));
  git(tree, "add", "--", key);
  git(
    tree,
    "commit",
    "-m",
    "Design " + frame + " • revisão " + project.revision,
    "--",
    key,
  );
  done = true;
  console.log(
    JSON.stringify(
      {
        branch: key,
        commit: git(tree, "rev-parse", "HEAD"),
        checks,
        folder: key,
      },
      null,
      2,
    ),
  );
} finally {
  if (added) {
    git(repo, "worktree", "remove", tree);
    if (!done) git(repo, "branch", "-d", key);
  }
  await rm(tmp, { recursive: true, force: true });
}
