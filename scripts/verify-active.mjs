// Explicit live test. Creates a frame in the currently open test project.
import { studio } from "../integrations/studio/sdk/client.mjs";
import assert from "node:assert/strict";
const client = studio(
  process.env.IMHOTEP_URL || "http://127.0.0.1:4874/mcp",
  process.env.IMHOTEP_BRIDGE_TOKEN,
);
assert((await client.connect()).includes("draw_on_canvas"));
const ctx = await client.active();
assert(
  ctx.editorOpen && ctx.projectId === process.env.IMHOTEP_TEST_PROJECT,
  "Abra o projeto de teste e defina IMHOTEP_TEST_PROJECT com seu ID",
);
const id = crypto.randomUUID();
const jsx =
  '<Frame name="Conferência" width={390} height={410} layout="vertical" padding={28} gap={18} fill="#F6F5F2"><Text fontSize={14} fill="#295545">CONT SANTOS / FISCAL</Text><Text fontSize={26}>Conferência de notas</Text><Frame width={330} height={110} fill="#E4ECE6" layout="vertical" padding={16}><Text fontSize={19}>Nino · Agente fiscal</Text><Text>3 documentos em revisão</Text></Frame><Button width={330} fill="#295545" color="#FFFFFF">Revisar pendências</Button></Frame>';
await assert.rejects(
  client.draw({ ...ctx, pageId: "wrong" }, jsx, "Teste", id),
  /Canvas/,
);
const receipt = await client.draw(ctx, jsx, "Teste MCP", id);
console.log(receipt);
assert(receipt.saved && receipt.editorConfirmed);
assert((await client.active()).selection.includes(receipt.frameId));
assert((await client.draw(ctx, jsx, "Teste MCP", id)).replayed);
const png = await client.render(receipt);
assert.equal(png.mimeType, "image/png");
assert.equal(Buffer.from(png.data, "base64").subarray(1, 4).toString(), "PNG");
console.log(
  "Editor confirmou, selecionou e renderizou o quadro. Reenvio idempotente.",
);
