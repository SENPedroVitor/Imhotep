import sharp from "sharp";
import { BrowserTab } from "./browser.mjs";
import {
  mkdtemp,
  rm,
  writeFile,
  mkdir,
  chmod,
  copyFile,
} from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import assert from "node:assert/strict";
import { check } from "./update.mjs";
const bin = resolve(process.env.IMHOTEP_BIN);
const dir = await mkdtemp(join(tmpdir(), "delivery-"));
const run = (args, input) =>
  execFileSync(bin, ["--data-dir", dir, ...args], {
    input,
    encoding: "utf8",
    maxBuffer: 8000000,
  });
function call(name, args) {
  const result = JSON.parse(
    run(
      ["mcp"],
      JSON.stringify({
        jsonrpc: "2.0",
        id: 1,
        method: "tools/call",
        params: { name, arguments: args },
      }) + "\n",
    ),
  ).result;
  assert(!result.isError, result.content[0].text);
  return JSON.parse(result.content[0].text);
}
const tab = new BrowserTab();
let server;
try {
  const project = call("create_project", { name: "Test" });
  const create = (id, x) => ({
    type: "create_node",
    node: {
      type: "frame",
      id,
      name: id,
      width: 360,
      height: 500,
      x,
      y: 0,
      pageId: project.document.pages[0].id,
      fill: "#FFFFFF",
    },
  });
  call("apply_patch", {
    baseRevision: project.revision,
    projectId: project.id,
    author: "Test",
    operationId: "flow",
    operations: [
      create("start", 0),
      create("end", 440),
      {
        type: "create_node",
        node: {
          ...create("customer", 20).node,
          semanticTag: "input",
          parentId: "start",
          y: 20,
          width: 160,
          height: 48,
        },
      },
      {
        type: "create_node",
        node: {
          ...create("masked", 24).node,
          parentId: "end",
          y: 300,
          width: 150,
          height: 100,
        },
      },
      ...[
        ["maskA", 10, 20, true, "#000000"],
        ["backgroundA", 0, 145, false, "#cc6600"],
        ["maskB", 80, 40, true, "#000000"],
        ["backgroundB", 0, 145, false, "#444488"],
      ].map(([id, x, width, isMask, fill]) => ({
        type: "create_node",
        node: {
          ...create(id, x).node,
          parentId: "masked",
          type: "rectangle",
          height: 80,
          width,
          isMask,
          fill,
        },
      })),
      {
        type: "create_node",
        node: {
          ...create("title", 24).node,
          type: "text",
          parentId: "end",
          width: 250,
          height: 40,
          y: 190,
          fontFamily: "Inter",
          fontWeight: 700,
          fontSize: 20,
          text: "Conferência fiscal",
          fill: "#223344",
        },
      },
      {
        type: "create_node",
        node: {
          ...create("icon", 24).node,
          type: "path",
          parentId: "end",
          width: 24,
          height: 24,
          y: 244,
          pathWidth: 24,
          pathHeight: 24,
          pathData: "M 0 0 L 24 0 L 24 24 L 0 24 Z",
          fill: "#223344",
        },
      },
      ...[
        ["tile", "end", 24, 18, 200, 140, "#006688"],
        ["badge", "tile", 12, 14, 80, 38, "#EECC00"],
        ["fraction", "tile", 10.25, 80.5, 94.25, 10.5, "#006688"],
      ].map(([id, parentId, x, y, width, height, fill]) => ({
        type: "create_node",
        node: { ...create(id, x).node, parentId, y, width, height, fill },
      })),
      {
        type: "set_project_data",
        field: "interactions",
        value: [
          {
            id: "nav",
            trigger: "click",
            action: "navigate",
            transition: "smartAnimate",
            sourceId: "start",
            targetId: "end",
          },
        ],
      },
    ],
  });
  const review = call("studio_review", {
    projectId: project.id,
    frameId: "end",
    widths: [320],
    target: 85,
  });
  assert.equal(review.after.length, 2);
  assert.equal(review.applied, false);
  assert.equal(
    review.targetMet,
    review.react.after.every((r) => r.exactPercent >= 85),
  );
  const fork = call("design_branch", { action: "fork", projectId: project.id });
  const grid = {
    nodeIds: ["start", "end"],
    columns: 2,
    gap: 80,
    projectId: fork.branchId,
  };
  assert.equal(call("layout_grid", grid).operations[1].changes.x, 440);
  const edit = (projectId, baseRevision, id, y) =>
    call("apply_patch", {
      projectId,
      baseRevision,
      author: "QA",
      operationId: "test" + baseRevision,
      operations: [{ type: "update_node", id, changes: { y } }],
    });
  edit(fork.branchId, 0, "end", 25);
  const diff = call("design_branch", { ...fork, action: "preview" });
  assert.deepEqual(diff.changes, ["end"]);
  const merged = call("design_branch", { ...fork, ...diff, action: "merge" });
  assert.notEqual(merged.projectId, project.id);
  edit(project.id, fork.revision, "end", 30);
  assert.deepEqual(
    call("design_branch", { ...fork, action: "preview" }).conflicts,
    ["end"],
  );
  assert.throws(() =>
    call("design_branch", { ...fork, ...diff, action: "merge" }),
  );
  const swift = run([
    "cli",
    "export",
    project.id,
    "--format",
    "swiftui",
    "--frame-id",
    "end",
  ]);
  assert(swift.includes("DesignReference") && swift.includes("iVBOR"));
  const measured = call("verify_react", {
    projectId: project.id,
    frameId: "end",
  });
  assert(measured.after[0].bounds?.top >= 190 || !measured.after[0].changed);
  assert(measured.after[0].changed <= measured.before[0].changed);
  const html = run([
    "cli",
    "export",
    project.id,
    "--format",
    "prototype",
    "--frame-id",
    "start",
  ]);
  server = Bun.serve({
    hostname: "127.0.0.1",
    port: 0,
    fetch: () =>
      new Response(html, { headers: { "content-type": "text/html" } }),
  });
  await tab.handle({ cmd: "go", url: server.url.href, w: 800, h: 720 });
  await tab.page.locator("input").fill("Cont Santos", { timeout: 3000 });
  await tab.page.locator('[data-node-id="start"]').click({ timeout: 3000 });
  assert.equal(await tab.page.locator("#title").textContent(), "end");
  await tab.page.locator("#back").click({ timeout: 3000 });
  assert.equal(await tab.page.locator("#title").textContent(), "start");
  assert.equal(await tab.page.locator("input").inputValue(), "Cont Santos");
  console.log("Navegação do protótipo no Chromium OK");
  const jsx = run([
    "cli",
    "export",
    project.id,
    "--format",
    "react",
    "--frame-id",
    "end",
  ]);
  const temp = await mkdtemp(resolve(".react-test-"));
  try {
    const src = join(temp, "design.tsx");
    await writeFile(
      src,
      jsx +
        '\nimport { createRoot } from "react-dom/client"; createRoot(document.body).render(<Design/>);',
    );
    const build = await Bun.build({
      entrypoints: [src],
      target: "browser",
      minify: true,
    });
    assert(build.success, String(build.logs));
    await tab.page.setContent("<body style='margin:0'></body>");
    await tab.page.addScriptTag({
      content: await build.outputs[0].text(),
      type: "module",
    });
    await tab.page
      .locator('[data-node-id="fraction"]')
      .waitFor({ timeout: 4000 });
    assert.deepEqual(
      await tab.page.locator('[data-node-id="fraction"]').boundingBox(),
      { x: 34.25, y: 98.5, width: 94.25, height: 10.5 },
    );
    const png = join(dir, "native.png");
    run(["cli", "render", project.id, "--frame-id", "end", "--out", png]);
    const rgb = (src) => sharp(src).removeAlpha().raw().toBuffer();
    const a = await rgb(png),
      b = await rgb(
        await tab.page.locator('[data-node-id="end"]').screenshot(),
      );
    assert(
      await tab.page.evaluate(
        async () => (await document.fonts.load("700 20px Inter")).length > 0,
      ),
    );
    assert(
      await tab.page
        .locator('[data-node-id="icon"]')
        .evaluate((el) => el.naturalWidth > 0),
    );
    let diff = 0;
    assert.equal(a.length, b.length);
    for (let i = 0; i < a.length; i += 3) {
      if (a[i] === b[i] && a[i + 1] === b[i + 1] && a[i + 2] === b[i + 2])
        continue;
      const y = Math.floor(i / 1080);
      assert(y >= 190 && y < 230, "Divergência fora do texto em y=" + y);
      diff++;
    }
    console.log("Pixels diferentes na área de texto", diff);
    console.log(
      "React no Chromium e PNG nativo idênticos fora da área de texto",
    );
  } finally {
    await rm(temp, { recursive: true, force: true });
  }
  if (process.platform === "linux") {
    const base = join(dir, "portable"),
      fixture = join(dir, "imhotep-linux-x64");
    await mkdir(join(fixture, "engine/scripts"), { recursive: true });
    await mkdir(base);
    await copyFile(bin, join(base, "imhotep"));
    await chmod(join(base, "imhotep"), 0o755);
    await writeFile(join(fixture, "engine/scripts/studio-http.mjs"), "");
    await writeFile(join(fixture, "engine/bun"), "");
    await writeFile(
      join(fixture, "imhotep"),
      "#!/bin/sh\necho imhotep 8.8.8\n",
      { mode: 0o755 },
    );
    const bytes = execFileSync("tar", [
      "-C",
      dir,
      "-czf",
      "-",
      "imhotep-linux-x64",
    ]);
    const asset = {
      name: "imhotep-linux-x64.tar.gz",
      digest: "sha256:" + createHash("sha256").update(bytes).digest("hex"),
      size: bytes.length,
    };
    const mock = async (url) =>
      url.includes("api.github")
        ? Response.json({ tag_name: "v8.8.8", assets: [asset] })
        : new Response(bytes);
    await check(dir, "0.9.0", mock, base);
    const launch = (...args) =>
      execFileSync(join(base, "imhotep"), ["--data-dir", dir, ...args], {
        encoding: "utf8",
      });
    assert.match(launch("cli", "projects"), /8\.8\.8/);
    await rm(join(base, "versions/v8.8.8/engine/bun"));
    assert.match(launch("cli", "projects"), /Test/);
    await writeFile(join(base, "versions/current"), "bad");
    assert.match(launch("cli", "projects"), /Test/);
    launch("rollback");
    assert.match(launch("cli", "projects"), /Test/);
    console.log(
      "Instalação simulada e retorno à versão base com projetos preservados OK",
    );
  }
} finally {
  server?.stop(true);
  await tab.close();
  await rm(dir, { recursive: true, force: true });
}
