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
  await tab.page.locator('[data-node-id="start"]').click({ timeout: 3000 });
  assert.equal(await tab.page.locator("#title").textContent(), "end");
  await tab.page.locator("#back").click({ timeout: 3000 });
  assert.equal(await tab.page.locator("#title").textContent(), "start");
  console.log("Navegação do protótipo no Chromium OK");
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
