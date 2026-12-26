import { send } from "./worker-output";
// Only receives native-generated TSX. Project source is never evaluated by Bun.
import { BrowserTab } from "./browser.mjs";
import { join } from "node:path";
const { code, cases, repair, includeCode } = await Bun.stdin.json();
const boot = Bun.file(join(import.meta.dir, "react-boot.js"));
async function runtime() {
  if (await boot.exists()) return boot.text();
  const build = await Bun.build({
    entrypoints: [join(import.meta.dir, "react-boot.ts")],
    target: "browser",
    format: "iife",
    minify: true,
    define: { "process.env.NODE_ENV": '"production"' },
  });
  if (!build.success) throw Error(String(build.logs));
  return build.outputs[0].text();
}
const transpiler = new Bun.Transpiler({
  loader: "tsx",
  tsconfig: { compilerOptions: { jsx: "react" } },
});
const tab = new BrowserTab();
const controller = setTimeout(() => {
  console.error("Tempo de avaliação excedido");
  process.exit(1);
}, 90000);
try {
  await tab.handle({ cmd: "init", w: 800, h: 600 });
  const page = tab.page!;
  await page.route("**/*", (route) => route.abort());
  const react = await runtime();
  async function mount(tsx: string) {
    await page.goto("about:blank");
    await page.setContent(
      "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:; font-src data:\"><body style=\"margin:0\"><main></main></body>",
    );
    await page.addScriptTag({ content: react });
    const source = tsx
      .replace("import * as React from 'react';", "")
      .replace("export default function Design", "function Design");
    await page.addScriptTag({
      content: transpiler.transformSync(
        source +
          '\ncreateRoot(document.querySelector("main")).render(<Design play={false}/>);',
      ),
    });
    await page.waitForSelector("[data-node-id]", { timeout: 6000 });
    await page.evaluate(async () => {
      await document.fonts.ready;
      await Promise.all(Array.from(document.images, (i) => i.decode()));
    });
  }
  async function measure(plan = false) {
    const result = [];
    for (const c of cases) {
      await page.setViewportSize({ width: c.width, height: c.height });
      await page.evaluate(
        () =>
          new Promise((resolve) =>
            requestAnimationFrame(() => requestAnimationFrame(resolve)),
          ),
      );
      const actual = await page.screenshot({
        omitBackground: true,
        animations: "disabled",
        timeout: 6000,
      });
      const report = await page.evaluate(
        async ({ native, shot, width, height, plan }) => {
          async function pixels(data: string) {
            const img = new Image();
            img.src = "data:image/png;base64," + data;
            await img.decode();
            if (img.width !== width || img.height !== height)
              throw Error("Dimensões incompatíveis");
            const canvas = document.createElement("canvas");
            canvas.width = width;
            canvas.height = height;
            const ctx = canvas.getContext("2d")!;
            ctx.drawImage(img, 0, 0);
            return ctx.getImageData(0, 0, width, height).data;
          }
          const a = await pixels(native),
            b = await pixels(shot);
          const grid = new Uint32Array(32 * 20);
          let changed = 0,
            error = 0,
            left = width,
            right = -1,
            top = height,
            bottom = -1;
          for (let i = 0; i < a.length; i += 4) {
            const d =
              Math.abs(a[i] - b[i]) +
              Math.abs(a[i + 1] - b[i + 1]) +
              Math.abs(a[i + 2] - b[i + 2]) +
              Math.abs(a[i + 3] - b[i + 3]);
            if (!d) continue;
            const x = (i / 4) % width,
              y = Math.floor(i / 4 / width);
            grid[
              Math.floor((y * 20) / height) * 32 + Math.floor((x * 32) / width)
            ] += d;
            changed++;
            error += d;
            left = Math.min(left, x);
            right = Math.max(right, x);
            top = Math.min(top, y);
            bottom = Math.max(bottom, y);
          }
          const peak = Math.max(1, ...grid);
          const heat = document.createElement("canvas");
          heat.width = 32;
          heat.height = 20;
          const pen = heat.getContext("2d")!;
          grid.forEach((v, i) => {
            if (v) {
              const k = Math.sqrt(v / peak);
              pen.fillStyle =
                "rgba(255," +
                Math.round(210 * (1 - k)) +
                ",30," +
                Math.max(0.2, k) +
                ")";
              pen.fillRect(i % 32, Math.floor(i / 32), 1, 1);
            }
          });
          const heatmap = heat.toDataURL();
          const issues = [];
          let allowance = 5000000;
          for (const el of document.querySelectorAll<HTMLElement>(
            "[data-node-id]",
          )) {
            const box = el.getBoundingClientRect(),
              style = getComputedStyle(el);
            const x0 = Math.max(0, Math.floor(box.left)),
              y0 = Math.max(0, Math.floor(box.top)),
              x1 = Math.min(width, Math.ceil(box.right)),
              y1 = Math.min(height, Math.ceil(box.bottom));
            if (x1 <= x0 || y1 <= y0 || el.querySelector("[data-node-id]"))
              continue;
            allowance -= (x1 - x0) * (y1 - y0);
            if (allowance < 0) break;
            let pixels = 0,
              maxDelta = 0;
            for (let y = y0; y < y1; y++)
              for (let x = x0; x < x1; x++) {
                const i = 4 * (y * width + x),
                  d = Math.max(
                    ...[0, 1, 2, 3].map((k) => Math.abs(a[i + k] - b[i + k])),
                  );
                if (d) {
                  pixels++;
                  maxDelta = Math.max(maxDelta, d);
                }
              }
            if (pixels)
              issues.push({
                id: el.dataset.nodeId,
                pixels,
                maxDelta,
                kind: el.hasAttribute("data-ih-text")
                  ? "text"
                  : style.backgroundImage !== "none"
                    ? "image/gradient"
                    : style.boxShadow !== "none"
                      ? "shadow/stroke"
                      : "fill/geometry",
                font: el.hasAttribute("data-ih-text")
                  ? style.fontFamily
                  : undefined,
                box: [box.x, box.y, box.width, box.height],
              });
          }
          issues.sort((a, b) => b.pixels - a.pixels);
          const offsets = [];
          if (plan) {
            let budget = 4000000;
            for (const el of document.querySelectorAll<HTMLElement>(
              "[data-ih-text]",
            )) {
              const rect = el.getBoundingClientRect();
              const x0 = Math.max(3, Math.floor(rect.left)),
                x1 = Math.min(width - 3, Math.ceil(rect.right));
              const y0 = Math.max(6, Math.floor(rect.top) - 3),
                y1 = Math.min(height - 6, Math.ceil(rect.bottom) + 3);
              budget -= Math.max(0, x1 - x0) * Math.max(0, y1 - y0);
              if (budget < 0) break;
              const costs = [];
              for (const dx of [0, -1, 1, -2, 2, -3, 3])
                for (const dy of dx === 0
                  ? [0, -1, 1, -2, 2, -3, 3, -4, 4, -5, 5, -6, 6]
                  : [0, -1, 1]) {
                  let count = 0,
                    loss = 0;
                  for (let y = y0; y < y1; y++)
                    for (let x = x0; x < x1; x++) {
                      const i = 4 * (y * width + x),
                        j = i - 4 * (dy * width + dx);
                      const d =
                        Math.abs(a[i] - b[j]) +
                        Math.abs(a[i + 1] - b[j + 1]) +
                        Math.abs(a[i + 2] - b[j + 2]) +
                        Math.abs(a[i + 3] - b[j + 3]);
                      if (d) {
                        count++;
                        loss += d;
                      }
                    }
                  costs.push({ dx, dy, count, loss });
                }
              offsets.push({ id: el.dataset.nodeId, costs });
            }
          }
          const r = document
            .querySelector("[data-node-id]")!
            .getBoundingClientRect();
          const sizeMismatch =
            Math.abs(width - r.width) >= 1 || Math.abs(height - r.height) >= 1;
          return {
            heatmap,
            issues: issues.slice(0, 24),
            offsets,
            width,
            height,
            changed,
            error,
            sizeMismatch,
            exactPercent: sizeMismatch
              ? null
              : 100 * (1 - changed / (width * height)),
            bounds: changed ? { left, top, right, bottom } : null,
            renderedWidth: r.width,
            renderedHeight: r.height,
          };
        },
        { ...c, plan, shot: actual.toString("base64") },
      );
      result.push(report);
    }
    return result;
  }
  await mount(code);
  const before = await measure(repair);
  const plans = before.map((r) => {
    const list = r.offsets;
    delete r.offsets;
    return list;
  });
  let after = before,
    output = code,
    correction = null;
  const trials = [];
  async function test(shifts) {
    let i = 0;
    const candidate = code.replace(/data-ih-text="" style=\{\{/g, (match) => {
      const { dx = 0, dy = 0 } = shifts[i++] ?? {};
      return dx || dy
        ? match + 'translate: "' + dx + "px " + dy + 'px", '
        : match;
    });
    if (candidate === code) return false;
    await mount(candidate);
    const report = await measure();
    report.forEach((r) => delete r.offsets);
    trials.push({
      changed: report.map((r) => r.changed),
      error: report.map((r) => r.error),
    });
    if (
      report.every(
        (r, i) =>
          !r.sizeMismatch &&
          r.changed <= after[i].changed &&
          r.error <= after[i].error,
      ) &&
      report.some((r, i) => r.changed < after[i].changed)
    ) {
      after = report;
      output = candidate;
      correction = shifts.filter((s) => s.dx || s.dy);
      return true;
    }
    return false;
  }
  if (
    repair &&
    !before.some((r) => r.sizeMismatch) &&
    before.some((r) => r.changed) &&
    plans[0].length
  ) {
    const shifts = plans[0].map(({ id, costs }, i) => {
      let best = 0;
      for (let j = 1; j < costs.length; j++) {
        if (
          plans.every(
            (p) =>
              p[i]?.id === id &&
              p[i].costs[j].count <= p[i].costs[best].count &&
              p[i].costs[j].loss <= p[i].costs[best].loss,
          ) &&
          plans.some((p) => p[i].costs[j].loss < p[i].costs[best].loss)
        )
          best = j;
      }
      return { id, dx: costs[best].dx, dy: costs[best].dy };
    });
    if (!(await test(shifts)) && shifts.some((s) => s.dx || s.dy))
      for (const dy of new Set(
        shifts
          .map((s) => s.dy)
          .filter(Boolean)
          .slice(0, 4),
      ))
        await test(shifts.map((s) => (s.dy === dy ? s : { id: s.id, dy: 0 })));
  }
  // Try subpixel typography only on layers where a previous render still differs.
  if (
    repair &&
    !before.some((r) => r.sizeMismatch) &&
    after.some((r) => r.issues.some((i) => i.kind === "text"))
  ) {
    for (const css of [
      'letterSpacing:"-0.05px"',
      'letterSpacing:"0.05px"',
      'fontKerning:"none"',
    ]) {
      const base = output;
      if (css.startsWith("letterSpacing") && base.includes("letterSpacing:"))
        continue;
      const candidate = base.replaceAll(
        'data-ih-text="" style={{',
        'data-ih-text="" style={{' + css + ", ",
      );
      if (candidate === base) continue;
      await mount(candidate);
      const report = await measure();
      report.forEach((r) => delete r.offsets);
      const accepted =
        report.every(
          (r, i) =>
            !r.sizeMismatch &&
            r.changed <= after[i].changed &&
            r.error <= after[i].error,
        ) && report.some((r, i) => r.changed < after[i].changed);
      trials.push({
        css,
        accepted,
        changed: report.map((r) => r.changed),
        error: report.map((r) => r.error),
      });
      if (accepted) {
        after = report;
        output = candidate;
        correction = [...(correction ?? []), { css }];
      }
    }
  }
  await send({
    before,
    after,
    correction,
    trials,
    code: includeCode ? output : undefined,
  });
} finally {
  clearTimeout(controller);
  await tab.close();
}
