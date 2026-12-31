import { mkdtemp, writeFile, rm, readFile } from "node:fs/promises";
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
      timeout: 115000,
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
  const order = {
    sessionId,
    pageId,
    projectId,
    baseRevision: receipt.revision,
    operationId: "gui-delivery",
    author: "Acceptance",
    widths: [320],
    target: 99,
    jsx: '<Frame name="Entrega" width={390} height={220} fill="#ffffff"><Text width={155} height={44}>Olá</Text></Frame>',
  };
  const result = call("deliver_screen", order);
  assert(result.editorConfirmed && result.saved);
  const { directory, verified, views, targetMet } = result.delivery;
  assert(verified, JSON.stringify(result.delivery));
  assert.equal(views.length, 2);
  assert.equal(
    targetMet,
    views.every((v) => v.exactPercent >= 99),
  );
  const report = JSON.parse(
    await readFile(join(directory, "Report.json"), "utf8"),
  );
  const summary = await readFile(join(directory, "index.html"), "utf8");
  assert(
    summary.includes("Entrega") &&
      summary.includes("Design.tsx") &&
      summary.includes("320 px"),
  );
  assert(
    report.layout.issues.every((issue) =>
      issue.nodeId.startsWith("jsx-gui-delivery-"),
    ),
  );
  assert.equal(report.revision, result.revision);
  assert.equal(report.frameId, result.frameId);
  assert(
    (await readFile(join(directory, "Design.tsx"), "utf8")).includes("Olá"),
  );
  assert.equal(
    (await readFile(join(directory, "Canvas.png"))).readUInt32BE(16),
    390,
  );
  const retry = call("deliver_screen", order);
  assert(retry.replayed && retry.revision === result.revision);
  assert.equal(call("get_active_canvas").baseRevision, result.revision);
  const partial = call("deliver_screen", {
    ...order,
    operationId: "gui-partial",
    baseRevision: result.revision,
    widths: [700],
  });
  assert(
    partial.saved &&
      partial.editorConfirmed &&
      !partial.delivery.verified &&
      partial.delivery.verificationError,
  );
  assert(
    (
      await readFile(join(partial.delivery.directory, "Design.tsx"), "utf8")
    ).includes("Olá"),
  );
  console.log("Entrega React, repetição e recuperação de falhas OK");
  console.log("Janela, importação, seleção e revisão confirmadas");
} finally {
  child.kill();
  if (child.exitCode === null && child.signalCode === null)
    await new Promise((done) => child.once("exit", done));
  await rm(dir, { recursive: true, force: true });
}
