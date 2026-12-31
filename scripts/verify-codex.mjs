// Uses the installed Codex app-server without starting a model turn.
// This deliberately adds one frame. Require a specific disposable project.
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { spawn } from "node:child_process";
import assert from "node:assert/strict";
const {
  IMHOTEP_BIN: bin,
  IMHOTEP_DATA_DIR: data,
  IMHOTEP_TEST_PROJECT: target,
} = process.env;
assert(bin && data && target);
const cwd = await mkdtemp(join(tmpdir(), "imhotep-codex-"));
const child = spawn(
  resolve(bin),
  ["--data-dir", resolve(data), "codex", "app-server"],
  {
    cwd,
    env: {
      ...process.env,
      CODEX_HOME: cwd,
      OPENAI_API_KEY: "",
      CODEX_API_KEY: "",
    },
    stdio: ["pipe", "pipe", "inherit"],
  },
);
const lines = createInterface({ input: child.stdout })[Symbol.asyncIterator]();
let id = 0;
async function rpc(method, params) {
  child.stdin.write(JSON.stringify({ id: ++id, method, params }) + "\n");
  for (;;) {
    const { done, value } = await lines.next();
    if (done) throw Error("Codex encerrou");
    const reply = JSON.parse(value);
    if (reply.id !== id) continue;
    if (reply.error) throw Error(JSON.stringify(reply.error));
    return reply.result;
  }
}
const timer = setTimeout(() => child.stdin.end(), 125000);
try {
  await rpc("initialize", {
    clientInfo: { name: "imhotep_test", version: "1.0.0" },
    capabilities: { experimentalApi: true },
  });
  child.stdin.write('{"method":"initialized"}\n');
  const { thread } = await rpc("thread/start", {
    ephemeral: true,
    sandbox: "read-only",
    cwd,
  });
  const call = async (tool, args) => {
    const res = await rpc("mcpServer/tool/call", {
      threadId: thread.id,
      server: "imhotep",
      tool,
      arguments: args,
    });
    assert(!res.isError, res.content[0].text);
    return res.content[0].type === "image"
      ? res.content[0]
      : JSON.parse(res.content[0].text);
  };
  const { sessionId, projectId, pageId, baseRevision } = await call(
    "get_active_canvas",
    {},
  );
  assert.equal(projectId, target);
  const receipt = await call("deliver_screen", {
    sessionId,
    projectId,
    pageId,
    baseRevision,
    operationId: crypto.randomUUID(),
    author: "Codex",
    jsx: '<Frame name="Resumo fiscal" width={390} height={390} fill="#F6F5F2" layout="vertical" gap={14} padding={24}><Text width={330} fontSize={14} fill="#295545">CONT SANTOS / FISCAL</Text><Text width={340} fontSize={24} fontWeight={700}>Conferência de notas</Text><Frame width={340} height={108} fill="#E4ECE6" layout="vertical" padding={14}><Text width={300} fontSize={18}>Nino · Agente fiscal</Text><Text width={300}>3 documentos em revisão</Text></Frame><Button width={340} fill="#295545" color="#FFFFFF">Revisar pendências</Button></Frame>',
  });
  console.log(receipt);
  assert(receipt.editorConfirmed);
  assert(receipt.delivery.verified, JSON.stringify(receipt.delivery));
  assert.equal(receipt.delivery.revision, receipt.revision);
  assert.equal(
    (await call("render_frame", { projectId, frameId: receipt.frameId }))
      .mimeType,
    "image/png",
  );
  console.log("Codex app-server → MCP → editor → PNG OK");
} finally {
  clearTimeout(timer);
  child.stdin.end();
  await rm(cwd, { recursive: true, force: true });
}
