import { comparison } from "./report.mjs";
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
    const { document: viewport, bounds } = JSON.parse(
      cli("semantic", file, "--width", String(width)),
    );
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
      assert(Number.isFinite(dy));
      assert(Math.abs(offset - dy) < 1e-6);
      const key = width + "-" + ms;
      const boxes = await page.locator("[data-layer]").evaluateAll((els) =>
        els.map((el) => {
          const { x, y, width, height } = el.getBoundingClientRect();
          return [el.dataset.layer, [x, y, width, height]];
        }),
      );
      const deltas = boxes.flatMap(([id, rect]) => {
        const expected = [...bounds[id]];
        if (id === "kendrick") expected[1] += dy;
        if (rect.some((v, i) => Math.abs(v - expected[i]) > 1e-6))
          return [{ id, rect, expected }];
        return [];
      });
      assert.deepEqual(
        deltas,
        [],
        "Geometria divergente em " + key + ": " + JSON.stringify(deltas),
      );
      const png = await page
        .locator("main")
        .screenshot({ path: out + "/" + key + ".png" });
      const { height } = await sharp(png).metadata();
      // Resolve native dimensions from the design alone, independently of Chromium.
      const env = {
        format: "imhotep",
        version: 1,
        document: structuredClone(viewport),
      };
      const nodes = env.document.nodes;
      const lookup = (id) => nodes.find((n) => n.id === id);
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
      bot.y = dy;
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
      const diff = Buffer.alloc(a.length),
        strict = Buffer.alloc(a.length);
      let count = 0,
        exactDifferences = 0;
      for (let i = 0; i < a.length; i += 3) {
        if (a[i] !== b[i] || a[i + 1] !== b[i + 1] || a[i + 2] !== b[i + 2]) {
          exactDifferences++;
          strict[i] = 255;
        }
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
      await sharp(strict, { raw: { width, height, channels: 3 } })
        .png()
        .toFile(out + "/" + key + "-exact.png");
      const { strict: pixelReport, antialias } = JSON.parse(
        cli("diff", ref, join(out, key + ".png")),
      );
      assert.equal(
        pixelReport.mismatched,
        exactDifferences,
        "Desigma e o comparador RGB divergiram",
      );
      report.push({
        ssim: pixelReport.ssim,
        antialiasPixels: antialias.aa_pixels,
        width,
        height,
        ms,
        offset,
        boxes: boxes.length,
        geometryMismatches: deltas.length,
        exactDifferences,
        exactMatchPercent: +(100 - (300 * exactDifferences) / a.length).toFixed(
          4,
        ),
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
  write(out + "/Paridade.html", comparison(out, report));
  assert(
    report.every((r) => r.changedPercent < 1),
    "Regressão visual acima do limite de 1%",
  );
  if (process.env.IMHOTEP_EXACT === "1")
    assert(
      report.every((r) => r.exactDifferences === 0),
      "Ainda há diferenças RGB. Consulte Paridade.html",
    );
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
