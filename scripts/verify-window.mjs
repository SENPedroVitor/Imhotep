import { mkdtemp, writeFile, rm } from "node:fs/promises";
import { join, resolve } from "node:path";
import { tmpdir } from "node:os";
import { execFileSync, spawn } from "node:child_process";
import assert from "node:assert/strict";
const bin = resolve(process.argv[2] || process.env.IMHOTEP_BIN);
const dir = await mkdtemp(join(tmpdir(), "imhotep-window-"));
const file = join(dir, "Painel.html");
await writeFile(file, "<main>Projeto descartável</main>");
const child = spawn(bin, ["--data-dir", dir, "--open", file], {
  stdio: "inherit",
});
let next = 0;
function call(name, args = {}) {
  const input =
    JSON.stringify({
      jsonrpc: "2.0",
      id: ++next,
      method: "tools/call",
      params: { name, arguments: args },
    }) + "\n";
  const { result } = JSON.parse(
    execFileSync(bin, ["--data-dir", dir, "mcp"], {
      input,
      encoding: "utf8",
      timeout: 15000,
    }),
  );
  if (result.isError) throw Error(result.content[0].text);
  return JSON.parse(result.content[0].text);
}
try {
  let ctx;
  for (let i = 0; i < 12; i++) {
    await Bun.sleep(500);
    if (child.exitCode !== null) throw Error("Editor encerrou antes do teste");
    try {
      ctx = call("get_active_canvas");
    } catch {
      continue;
    }
    if (ctx.editorOpen && ctx.name === "Painel") break;
  }
  assert.equal(ctx?.name, "Painel");
  const { projectId, pageId, sessionId, baseRevision } = ctx;
  const receipt = call("draw_on_canvas", {
    projectId,
    pageId,
    sessionId,
    baseRevision,
    operationId: "gui-test",
    author: "Teste",
    jsx: '<Frame name="Janela" width={320} height={440}><Text>Olá</Text></Frame>',
  });
  assert(receipt.saved && receipt.editorConfirmed);
  assert(call("get_active_canvas").selection.includes(receipt.frameId));
  console.log("Janela, importação, seleção e revisão confirmadas");
} finally {
  child.kill();
  if (child.exitCode === null && child.signalCode === null)
    await new Promise((done) => child.once("exit", done));
  await rm(dir, { recursive: true, force: true });
}
