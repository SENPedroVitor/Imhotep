// Test the installed Codex MCP client without a model turn or persistent configuration.
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { spawn } from "node:child_process";
import assert from "node:assert/strict";
const binary = resolve(process.env.IMHOTEP_BIN || process.argv[2] || "");
assert(
  process.env.IMHOTEP_BIN || process.argv[2],
  "Informe o executável do Imhotep",
);
const dir = mkdtempSync(join(tmpdir(), "imhotep-codex-"));
const server = "imhotep_test";
const client = spawn(
  "codex",
  [
    "app-server",
    "-c",
    "mcp_servers." + server + ".command=" + JSON.stringify(binary),
    "-c",
    "mcp_servers." +
      server +
      ".args=" +
      JSON.stringify(["--data-dir", dir, "mcp"]),
  ],
  {
    cwd: dir,
    env: { ...process.env, CODEX_HOME: dir },
    stdio: ["pipe", "pipe", "inherit"],
  },
);
const timer = setTimeout(() => client.kill(), 30000);
const lines = createInterface({ input: client.stdout })[Symbol.asyncIterator]();
let id = 0;
async function rpc(method, params, notify = false) {
  client.stdin.write(
    JSON.stringify({ method, params, id: notify ? undefined : ++id }) + "\n",
  );
  if (notify) return;
  for (;;) {
    const { done, value } = await lines.next();
    if (done) throw Error("Codex desconectado");
    const response = JSON.parse(value);
    if (response.id !== id) continue;
    if (response.error) throw Error(response.error.message);
    return response.result;
  }
}
try {
  await rpc("initialize", {
    clientInfo: { name: server, version: "1" },
    capabilities: { experimentalApi: true },
  });
  await rpc("initialized", {}, true);
  const catalog = (await rpc("mcpServerStatus/list", {})).data.find(
    (s) => s.name === server,
  );
  assert(catalog?.tools.design_jsx);
  const { thread } = await rpc("thread/start", {
    ephemeral: true,
    cwd: dir,
    approvalPolicy: "never",
    sandbox: "read-only",
  });
  async function call(tool, args) {
    const result = await rpc("mcpServer/tool/call", {
      threadId: thread.id,
      server,
      tool,
      arguments: args,
    });
    assert(!result.isError, result.content[0].text);
    return JSON.parse(result.content[0].text);
  }
  const project = await call("create_project", { name: "Codex smoke" });
  const drawn = await call("design_jsx", {
    projectId: project.id,
    baseRevision: project.revision,
    author: "codex-test",
    operationId: "test",
    mode: "commit",
    chunks: ['<Frame width={500} height={300} fill="#ab3399" />'],
  });
  assert(drawn.document.nodes.some((n) => n.fill === "#ab3399"));
  const record = await call("design_memory", { projectId: project.id });
  assert.equal(record.revision, drawn.revision);
  console.log(
    Object.keys(catalog.tools).length,
    "ferramentas, criação, desenho e leitura via Codex OK",
  );
} finally {
  clearTimeout(timer);
  client.stdin.end();
  if (client.exitCode === null && client.signalCode === null)
    await new Promise((resolve) => {
      client.once("close", resolve);
      client.kill();
    });
  rmSync(dir, { recursive: true, force: true, maxRetries: 3 });
}
