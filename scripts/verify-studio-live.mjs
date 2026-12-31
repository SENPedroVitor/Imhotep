import { check } from "./update.mjs";
import assert from "node:assert/strict";
import { createHash, randomUUID } from "node:crypto";
import { mkdtemp, rm, writeFile, readdir, rename } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { execFileSync } from "node:child_process";
const dir = await mkdtemp(join(tmpdir(), "studio-"));
const bin = process.env.IMHOTEP_BIN;
const processes = [];
function worker(name, env = {}) {
  const child = Bun.spawn([process.execPath, "scripts/" + name + ".mjs", bin], {
    env: { ...process.env, ...env },
    stdin: "pipe",
    stdout: "pipe",
    stderr: "inherit",
  });
  processes.push(child);
  const lines = createInterface({
    input: require("node:stream").Readable.fromWeb(child.stdout),
  })[Symbol.asyncIterator]();
  return async (msg) => {
    if (msg) {
      child.stdin.write(JSON.stringify(msg) + "\n");
      await child.stdin.flush();
    }
    return (await lines.next()).value;
  };
}
const web = Bun.serve({
  hostname: "127.0.0.1",
  port: 0,
  fetch: () =>
    new Response(
      '<body><input value="private"><script>document.body.append("Dinâmico")</script><img style="position:absolute;left:180px;top:180px;width:30px;height:30px" src="data:image/svg+xml,%3Csvg xmlns=%22http://www.w3.org/2000/svg%22%3E%3C/svg%3E"><div style="margin-top:1200px">Rodapé</div>',
      { headers: { "content-type": "text/html;charset=utf-8" } },
    ),
});
try {
  const browser = worker("native-browser");
  assert(JSON.parse(await browser({ cmd: "go", url: web.url.href })).png);
  const { html } = JSON.parse(await browser({ cmd: "capture" }));
  assert(html.includes("Dinâmico") && !html.includes("private"));
  assert(!html.includes("Rodapé"));
  assert(JSON.parse(await browser({ cmd: "styles" })).results.colors.length);
  assert(
    JSON.parse(await browser({ cmd: "inspect", shared: true })).results.preview,
  );
  assert(JSON.parse(await browser({ cmd: "pick", x: 190, y: 190 })).html);
  await browser({ cmd: "switch", slot: 1 });
  await browser({ cmd: "switch", slot: 0 });
  assert(
    JSON.parse(
      await browser({ cmd: "dragImage", x: 190, y: 190 }),
    ).reference.startsWith("data:image/png"),
  );
  const full = await browser({ cmd: "full" });
  assert(JSON.parse(full).html.includes("Rodapé"));
  const board = JSON.parse(await browser({ cmd: "reference" }));
  assert(board.reference.startsWith("data:image/jpeg;base64,"));
  assert.equal(board.host, "127.0.0.1");
  const dock = JSON.parse(
    await browser({ cmd: "go", docked: true, url: web.url.href }),
  );
  const png = Buffer.from(dock.png, "base64");
  assert.equal(png.readUInt32BE(16), 400);
  assert.equal(png.readUInt32BE(20), 640);
  const file = join(dir, "test.html");
  await writeFile(file, html);
  const project = JSON.parse(
    execFileSync(bin, ["--data-dir", dir, "cli", "import", file]),
  );
  assert(project.document.nodes.some((n) => n.text === "Dinâmico"));
  // Real masked Chromium capture and native persistence, with a disposable
  // editor mailbox standing in for an explicitly shared tab.
  const boardProject = JSON.parse(
    execFileSync(bin, ["--data-dir", dir, "cli", "import", file]),
  ).id;
  const mailbox = join(dir, "bridge");
  const active = {
    projectId: boardProject,
    pageId: project.document.pages[0].id,
    sessionId: "fixture",
    editorOpen: true,
    baseRevision: project.revision,
  };
  const rpc = Bun.spawn([bin, "--data-dir", dir, "mcp"], {
    stdin: "pipe",
    stdout: "pipe",
    stderr: "inherit",
  });
  processes.push(rpc);
  const output = new Response(rpc.stdout).text();
  rpc.stdin.write(
    JSON.stringify({
      jsonrpc: "2.0",
      id: 91,
      method: "tools/call",
      params: {
        name: "capture_moodboard",
        arguments: { ...active, author: "test", operationId: "mood" },
      },
    }) + "\n",
  );
  rpc.stdin.end();
  for (const kind of ["probe", "view", "probe"]) {
    let request;
    for (let i = 0; i < 100; i++) {
      request = (await readdir(mailbox).catch(() => [])).find(
        (f) => f.startsWith(kind + "-") && f.endsWith(".json"),
      );
      if (request) break;
      await Bun.sleep(25);
    }
    assert(request, "missing " + kind);
    const msg = await Bun.file(join(mailbox, request)).json();
    await rm(join(mailbox, request));
    const reply = request.replace(
      kind + "-",
      kind === "view" ? "reply-" : "answer-",
    );
    let response = { ...active, confirmed: !!msg.frameId };
    if (kind === "view") {
      assert.equal(msg.project, boardProject);
      assert.equal(msg.action, "inspect");
      response = JSON.parse(
        await browser({ cmd: "inspect", shared: true, docked: true }),
      ).results;
      assert(!JSON.stringify(response).includes("private"));
    }
    await writeFile(join(mailbox, "tmp-reply"), JSON.stringify(response));
    await rename(join(mailbox, "tmp-reply"), join(mailbox, reply));
  }
  const receipt = JSON.parse((await output).trim());
  assert(!receipt.result.isError, receipt.result.content[0].text.slice(0, 200));
  const saved = JSON.parse(receipt.result.content[0].text);
  assert(saved.saved && saved.editorConfirmed);
  const pngPath = join(dir, "board.png");
  execFileSync(bin, [
    "--data-dir",
    dir,
    "cli",
    "render",
    boardProject,
    "--frame-id",
    saved.frameId,
    "--out",
    pngPath,
  ]);
  assert((await Bun.file(pngPath).size) > 3000);
  console.log("Chromium → capture_moodboard → projeto → PNG OK");
  const token = randomUUID();
  const bridge = worker("studio-http", {
    IMHOTEP_ALLOW_EDITS: "0",
    IMHOTEP_DATA_DIR: dir,
    IMHOTEP_PORT: "0",
    IMHOTEP_BRIDGE_TOKEN: token,
  });
  const url = await bridge();
  const headers = { Authorization: "Bearer " + token };
  assert.equal((await fetch(url)).status, 401);
  const list = await fetch(url, {
    method: "POST",
    headers,
    body: JSON.stringify({ id: 81, jsonrpc: "2.0", method: "tools/list" }),
  }).then((r) => r.json());
  assert(list.result.tools.some((t) => t.name === "get_active_canvas"));
  assert(!list.result.tools.some((t) => t.name === "draw_on_canvas"));
  assert(!list.result.tools.some((t) => t.name === "deliver_screen"));
  assert(!list.result.tools.some((t) => t.name === "capture_moodboard"));
  const blocked = await fetch(url, {
    method: "POST",
    headers,
    body: JSON.stringify({
      id: 82,
      jsonrpc: "2.0",
      method: "tools/call",
      params: { name: "draw_on_canvas", arguments: {} },
    }),
  }).then((r) => r.json());
  assert(blocked.error);
  const oauth = worker("studio-http", {
    IMHOTEP_DATA_DIR: dir,
    IMHOTEP_PORT: "0",
    IMHOTEP_RESOURCE: "https://studio.example/mcp",
    IMHOTEP_ISSUER: "https://issuer.example",
    IMHOTEP_JWKS: "https://issuer.example/keys",
    IMHOTEP_SUBJECT: "test",
    IMHOTEP_BRIDGE_TOKEN: token,
  });
  const endpoint = await oauth();
  const unauth = await fetch(endpoint, { headers });
  assert.equal(unauth.status, 401);
  assert(
    unauth.headers.get("WWW-Authenticate").includes("oauth-protected-resource"),
  );
  const metadata = await fetch(
    new URL("/.well-known/oauth-protected-resource/mcp", endpoint),
  ).then((r) => r.json());
  assert.equal(metadata.resource, "https://studio.example/mcp");
  const socket = new WebSocket(
    url.replace("http:", "ws:").replace("/mcp", "/rooms/" + project.id),
    { headers },
  );
  const next = () =>
    new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(Error("timeout socket")), 4000);
      socket.onmessage = (e) => {
        clearTimeout(timer);
        resolve(JSON.parse(e.data));
      };
      socket.onerror = reject;
    });
  assert.equal((await next()).type, "ready");
  const cursor = next();
  const res = await fetch(url, {
    method: "POST",
    headers,
    body: JSON.stringify({
      id: 1,
      jsonrpc: "2.0",
      method: "tools/call",
      params: {
        name: "agent_cursor",
        arguments: {
          author: "test",
          projectId: project.id,
          nodeId: "html-root",
        },
      },
    }),
  });
  assert(!(await res.json()).result.isError);
  assert.equal((await cursor).type, "cursor");
  socket.close();
  const data = "verified";
  const asset = {
    name:
      process.platform === "win32"
        ? "imhotep-windows-x64.zip"
        : "imhotep-linux-x64.tar.gz",
    size: data.length,
    digest: "sha256:" + createHash("sha256").update(data).digest("hex"),
  };
  const mock = async (url) =>
    url.includes("api.github")
      ? Response.json({ tag_name: "v2.0.0", assets: [asset] })
      : new Response(data);
  assert.match(await check(dir, "1.0.0", mock), /pronta/);
  asset.digest = "sha256:" + "0".repeat(64);
  await assert.rejects(check(dir, "1.0.0", mock), /descartado/);
  console.log(
    "Captura dinâmica, privacidade de campos, sala autenticada, cursor e atualização OK",
  );
} finally {
  web.stop(true);
  for (const p of processes) {
    p.stdin.end();
    if ((await Promise.race([p.exited, Bun.sleep(500).then(() => -1)])) === -1)
      p.kill();
  }
  await rm(dir, { force: true, recursive: true });
}
