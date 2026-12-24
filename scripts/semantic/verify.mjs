import { chromium } from "playwright-core";
import {
  readFileSync as read,
  writeFileSync as write,
  mkdirSync,
  mkdtempSync,
  rmSync,
  copyFileSync,
} from "node:fs";
import { execFileSync } from "node:child_process";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import assert from "node:assert/strict";
import sharp from "sharp";
const project = "examples/fiscal",
  file = project + "/notas.imhotep",
  out = resolve("artifacts/fiscal");
mkdirSync(out, { recursive: true });
const tmp = mkdtempSync(join(tmpdir(), "fiscal-"));
const cli = (...args) =>
  execFileSync(
    process.env.IMHOTEP_BIN || "imhotep",
    ["--data-dir", tmp, "cli", ...args],
    { encoding: "utf8" },
  );
const contract = JSON.parse(cli("semantic", file));
const html =
  '<!DOCTYPE html><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><style>body{margin:0;background:#f1f4f0}@font-face{font-family:Inter;src:url(Inter.ttf);font-weight:100 900}@font-face{font-family:Newsreader;src:url(Newsreader.ttf);font-weight:100 900}</style><link rel="stylesheet" href="main.css"><div id="root"></div><script src="main.js" defer></script>';
write(out + "/index.html", html);
for (const font of ["Inter", "Newsreader"])
  copyFileSync("public/fonts/" + font + ".ttf", out + "/" + font + ".ttf");
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM || "/usr/bin/chromium",
  headless: true,
});
const report = [];
try {
  const page = await browser.newPage({ offline: true });
  await page.route("**/*", (route) => {
    const key = new URL(route.request().url()).pathname.slice(1);
    return [
      "index.html",
      "main.js",
      "main.css",
      "Inter.ttf",
      "Newsreader.ttf",
    ].includes(key)
      ? route.fulfill({ path: join(out, key) })
      : route.abort();
  });
  page.setDefaultTimeout(3500);
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("console", (m) => {
    if (m.type() === "error") errors.push(m.text());
  });
  const emit = (event, job = "A") =>
    page.evaluate(
      (detail) => window.dispatchEvent(new CustomEvent("imhotep", { detail })),
      { event, job },
    );
  const state = async (value) =>
    page.locator('img[data-state="' + value + '"]').waitFor();
  for (const width of [1080, 768, 390]) {
    await page.setViewportSize({ width, height: 740 });
    await page.goto("http://localhost/index.html");
    await state("idle");
    await page.evaluate(() => document.fonts.ready);
    assert.equal(await page.locator("button[data-product=primary]").count(), 1);
    assert.equal(await page.locator("tr").count(), 5);
    assert(await page.evaluate(() => document.body.scrollWidth <= innerWidth));
    for (const ms of [0, 240, 480]) {
      if (ms === 240) {
        await emit("task.started");
        await state("thinking");
        await emit("tool.started");
        await state("working");
      }
      if (ms)
        await page.evaluate((ms) => {
          const anim = document.querySelector("img").getAnimations()[0];
          if (anim.effect.getTiming().duration !== 480) throw Error("duration");
          anim.pause();
          anim.currentTime = 60 + ms;
        }, ms);
      const dy = ms
        ? contract.tracks[0].frames[
            (ms / 480) * (contract.tracks[0].frames.length - 1)
          ]?.y
        : 0;
      const offset = ms
        ? await page
            .locator("img")
            .evaluate((el) =>
              parseFloat(getComputedStyle(el).translate.split(" ")[1] || "0"),
            )
        : 0;
      assert(Math.abs(offset - (dy ?? -9)) < 1);
      const key = width + "-" + ms;
      const png = await page
        .locator("main")
        .screenshot({ path: out + "/" + key + ".png" });
      const { height } = await sharp(png).metadata();
      // Independent viewport fixture for the native renderer (no browser geometry as input).
      const env = JSON.parse(read(file, "utf8")),
        nodes = env.document.nodes;
      const lookup = (id) => nodes.find((n) => n.id === id);
      const mobile = width <= 600,
        inside = width - (mobile ? 32 : 80),
        cell = (inside - (mobile ? 24 : 48)) / 4;
      Object.assign(lookup("fiscal"), {
        width,
        height: 688,
        padding: mobile ? 16 : 40,
        gap: mobile ? 16 : 24,
      });
      for (const n of nodes) {
        if (n.parentId === "fiscal") n.width = inside;
        if (
          n.id === "table" ||
          n.id === "rows" ||
          n.semanticTag === "tr" ||
          n.id === "subtitle"
        )
          n.width = cell * 4;
        if (["td", "th"].includes(n.semanticTag)) {
          n.width = cell;
          if (mobile) n.fontSize = 12;
        }
      }
      lookup("card").padding = mobile ? 12 : 24;
      lookup("title").width = inside - 116;
      lookup("title").fontSize = Math.min(36, Math.max(20, width * 0.04));
      lookup("query").width = mobile ? inside : inside - 232;
      if (mobile) {
        Object.assign(lookup("form"), { layout: "vertical", height: 116 });
        lookup("submit").width = inside;
      }
      if (ms) lookup("kendrick").avatar.state = "working";
      // Use a free layer for the animated offset inside its fixed layout cell.
      const bot = lookup("kendrick");
      nodes.splice(nodes.indexOf(bot), 0, {
        id: "cell",
        type: "frame",
        name: "cell",
        parentId: "header",
        width: 72,
        height: 72,
        x: 0,
        y: 0,
        pageId: "page-1",
      });
      bot.parentId = "cell";
      bot.y = dy ?? -9;
      const path = tmp + "/source.imhotep";
      write(path, JSON.stringify(env));
      const { id } = JSON.parse(cli("import", path, "--name", key));
      const ref = out + "/" + key + "-native.png";
      cli("render", id, "--frame-id", "fiscal", "--out", ref);
      const raw = async (src) =>
        sharp(src)
          .flatten({ background: "#fff" })
          .removeAlpha()
          .raw()
          .toBuffer();
      const a = await raw(ref),
        b = await raw(png);
      assert.equal(a.length, b.length);
      const diff = Buffer.alloc(a.length);
      let count = 0;
      for (let i = 0; i < a.length; i += 3) {
        const mismatch = [0, 1, 2].some(
          (j) => Math.abs(a[i + j] - b[i + j]) > 32,
        );
        if (mismatch) {
          count++;
          diff[i] = 255;
        }
      }
      await sharp(diff, { raw: { width, height, channels: 3 } })
        .png()
        .toFile(out + "/" + key + "-diff.png");
      report.push({
        width,
        height,
        ms,
        offset,
        changedPercent: +((300 * count) / a.length).toFixed(2),
      });
    }
    await emit("task.started", "B");
    await emit("approval.required", "B");
    await state("waiting");
    await emit("task.completed");
    await state("waiting");
    await emit("task.failed", "B");
    await state("blocked");
    await emit("task.cancelled", "B");
    await state("done");
    await emit("animation.completed");
    await state("idle");
    await emit("motion.cancel");
    assert.equal(await page.evaluate(() => document.getAnimations().length), 0);
    await page.emulateMedia({ reducedMotion: "reduce" });
    await emit("task.started");
    await emit("tool.started");
    await state("working");
    assert.equal(await page.evaluate(() => document.getAnimations().length), 0);
    await emit("connection.lost");
    await emit("task.completed");
    await state("idle");
    await page.emulateMedia({ reducedMotion: "no-preference" });
    await page.locator("button").click();
    await state("thinking");
  }
  assert.deepEqual(errors, []);
  console.table(report);
  write(out + "/report.json", JSON.stringify(report, null, 2));
} finally {
  await browser.close();
  rmSync(tmp, { recursive: true, force: true });
}

// A self-contained review copy. Only the local, synthetic demo is bundled.
const inline = html
  .replace(
    '<link rel="stylesheet" href="main.css">',
    () => "<style>" + read(out + "/main.css", "utf8") + "</style>",
  )
  .replace(
    '<script src="main.js" defer></script>',
    () =>
      "<script>" +
      read(out + "/main.js", "utf8").replace(/<\/script/gi, "<\\/script") +
      "</script>",
  )
  .replace(
    /url\((Inter|Newsreader)\.ttf\)/g,
    (_, name) =>
      "url(data:font/ttf;base64," +
      read(out + "/" + name + ".ttf").toString("base64") +
      ")",
  );
const licenses = [
  "node_modules/react/LICENSE",
  "node_modules/react-dom/LICENSE",
  "node_modules/scheduler/LICENSE",
  "public/fonts/Inter-LICENSE.txt",
  "public/fonts/Newsreader-LICENSE.txt",
]
  .map((path) => path + "\n" + read(path, "utf8"))
  .join("\n");
write(
  out + "/Conferencia.html",
  inline + "\n<!-- " + licenses.replaceAll("--", "- -") + " -->",
);
