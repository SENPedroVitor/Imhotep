import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { BrowserTab } from "./browser.mjs";
const dir = mkdtempSync(join(tmpdir(), "motion-"));
const buildDir = mkdtempSync(resolve(".motion-test-"));
const tab = new BrowserTab();
const run = (...args) =>
  execFileSync(process.env.IMHOTEP_BIN, ["--data-dir", dir, "cli", ...args], {
    encoding: "utf8",
    maxBuffer: 8e6,
  });
try {
  const { id } = JSON.parse(run("import", "examples/fiscal/notas.imhotep"));
  for (const [target, primitive] of [
    ["vue", "<span"],
    ["svelte", "<span"],
    ["flutter", "Text("],
    ["react-native", "<Text"],
    ["swiftui", "Text(verbatim:"],
  ]) {
    const src = run(
      "export",
      id,
      "--format",
      target + "-layers",
      "--frame-id",
      "fiscal",
    );
    assert(
      src.includes("ContSantos") && src.includes(primitive),
      target + " sem texto editável",
    );
    if (target === "react-native")
      assert(
        new Bun.Transpiler({ loader: "tsx" }).transformSync(src).length > 0,
      );
  }
  const fiscal = JSON.parse(
    execFileSync(process.env.IMHOTEP_BIN, ["--data-dir", dir, "mcp"], {
      input:
        JSON.stringify({
          jsonrpc: "2.0",
          id: 1,
          method: "tools/call",
          params: {
            name: "verify_react",
            arguments: { projectId: id, frameId: "fiscal", widths: [390, 768] },
          },
        }) + "\n",
      encoding: "utf8",
    }),
  ).result;
  assert(!fiscal.isError, fiscal.content[0].text);
  const report = JSON.parse(fiscal.content[0].text);
  for (const [i, view] of report.after.entries()) {
    console.log(
      "Fiscal",
      view.width,
      report.before[i].changed,
      "→",
      view.changed,
      view.exactPercent,
    );
    assert(!view.sizeMismatch);
    assert(view.changed <= report.before[i].changed);
    assert(view.exactPercent > 90);
  }
  const code = run("export", id, "--format", "react", "--frame-id", "fiscal");
  const entry = join(buildDir, "screen.tsx");
  writeFileSync(
    entry,
    code +
      `
import {createRoot} from "react-dom/client";
const bus=new EventTarget();
Object.assign(window,{bus});
createRoot(document.body).render(<Design events={bus}/>);
`,
  );
  execFileSync(
    process.execPath,
    [
      "run",
      "tsc",
      "--noEmit",
      "--strict",
      "--jsx",
      "react-jsx",
      "--moduleResolution",
      "bundler",
      "--module",
      "esnext",
      "--target",
      "es2022",
      "--skipLibCheck",
      entry,
    ],
    { stdio: "inherit" },
  );
  const build = await Bun.build({ entrypoints: [entry], target: "browser" });
  assert(build.success, build.logs.join("\n"));
  await tab.handle({ cmd: "init", w: 1080, h: 688 });
  const page = tab.page;
  await page.setContent('<body style="margin:0"></body>');
  await page.addScriptTag({
    content: await build.outputs[0].text(),
    type: "module",
  });
  const img = page.locator('img[data-node-id="kendrick"]');
  await img.waitFor({ timeout: 5000 });
  await page.evaluate(async () => {
    await document.fonts.ready;
    await document.images[0].decode();
  });
  assert.equal(await img.evaluate((el) => el.getAnimations().length), 0);
  const initial = await img.getAttribute("src");
  const emit = (name) =>
    page.evaluate((name) => window.bus.dispatchEvent(new Event(name)), name);
  await emit("tool.started");
  await page.waitForFunction(
    () => document.images[0].getAnimations().length === 1,
  );
  const y = await img.evaluate((el) => {
    const a = el.getAnimations()[0];
    a.pause();
    a.currentTime = 300;
    return parseFloat(getComputedStyle(el).translate.split(" ")[1]);
  });
  assert.equal(y, -9);
  const working = await img.getAttribute("src");
  assert.notEqual(initial, working);
  await emit("task.completed");
  await page.waitForFunction(
    (src) => document.images[0].getAttribute("src") !== src,
    working,
  );
  await emit("motion.cancel");
  assert.equal(await img.evaluate((el) => el.getAnimations().length), 0);
  console.log(
    "React TSX, evento do agente, curva a 300 ms, mascote e cancelamento OK",
  );
} finally {
  await tab.close();
  for (const path of [dir, buildDir])
    rmSync(path, { recursive: true, force: true });
}
