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
            changed++;
            error += d;
            left = Math.min(left, x);
            right = Math.max(right, x);
            top = Math.min(top, y);
            bottom = Math.max(bottom, y);
          }
          const offsets = [];
          if (plan) {
            let budget = 4000000;
            for (const el of document.querySelectorAll<HTMLElement>(
              "[data-ih-text]",
            )) {
              const rect = el.getBoundingClientRect();
              const x0 = Math.max(0, Math.floor(rect.left)),
                x1 = Math.min(width, Math.ceil(rect.right));
              const y0 = Math.max(6, Math.floor(rect.top) - 3),
                y1 = Math.min(height - 6, Math.ceil(rect.bottom) + 3);
              budget -= Math.max(0, x1 - x0) * Math.max(0, y1 - y0);
              if (budget < 0) break;
              const costs = [];
              for (const dy of [0, -1, 1, -2, 2, -3, 3, -4, 4, -5, 5, -6, 6]) {
                let count = 0,
                  loss = 0;
                for (let y = y0; y < y1; y++)
                  for (let x = x0; x < x1; x++) {
                    const i = 4 * (y * width + x),
                      j = i - 4 * dy * width;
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
                costs.push({ dy, count, loss });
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
      const dy = shifts[i++]?.dy;
      return dy ? match + 'translate: "0 ' + dy + 'px", ' : match;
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
        (r, i) => r.changed <= after[i].changed && r.error <= after[i].error,
      ) &&
      report.some((r, i) => r.changed < after[i].changed)
    ) {
      after = report;
      output = candidate;
      correction = shifts.filter((s) => s.dy);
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
      return { id, dy: costs[best].dy };
    });
    if (!(await test(shifts)) && shifts.some((s) => s.dy))
      for (const dy of new Set(
        shifts
          .map((s) => s.dy)
          .filter(Boolean)
          .slice(0, 4),
      ))
        await test(shifts.map((s) => (s.dy === dy ? s : { id: s.id, dy: 0 })));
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
