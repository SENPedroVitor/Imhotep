import assert from "node:assert/strict";
import { mkdtempSync, rmSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { execFileSync } from "node:child_process";
const bin = process.env.IMHOTEP_BIN || "imhotep";
const dir = mkdtempSync(join(tmpdir(), "imhotep-engines-"));
function call(name, args, fail = false) {
  const input =
    JSON.stringify({
      jsonrpc: "2.0",
      id: 1,
      method: "tools/call",
      params: { name, arguments: args },
    }) + "\n";
  const { result, error } = JSON.parse(
    execFileSync(bin, ["--data-dir", dir, "mcp"], { input, encoding: "utf8" }),
  );
  assert(!error, JSON.stringify(error));
  const text = result.content[0].text;
  assert.equal(!!result.isError, fail, text.slice(0, 200));
  if (!fail) return JSON.parse(text);
}
try {
  const { id, revision } = call("create_project", { name: "Engines" });
  const args = {
    projectId: id,
    baseRevision: revision,
    operationId: "draft",
    author: "Kendrick",
  };
  const chunks = [
    '<Frame name="Notas" width={390} height={480} fill="#FFFFFF" layout="vertical" gap={18} padding={20}>',
    "<Text width={340}>Conferência",
  ];
  const preview = call("design_jsx", { ...args, chunks });
  assert.equal(preview.layers, 2);
  const bridge = join(dir, "bridge");
  const draft = JSON.parse(
    readFileSync(
      join(
        bridge,
        readdirSync(bridge).find((n) => n.startsWith("jsx-")),
      ),
      "utf8",
    ),
  );
  assert.equal(draft.nodes[1].text, "Conferência");
  call("design_jsx", { ...args, chunks, mode: "commit" }, true);
  call("design_jsx", { ...args, mode: "cancel" });
  chunks.push(
    ' fiscal</Text><Button fill="#246147" color="#FFFFFF">Salvar</Button><Avatar width={80} preset="cloud"/></Frame>',
  );
  const saved = call("design_jsx", { ...args, chunks, mode: "commit" });
  const compare = call("compare_frames", {
    projectId: id,
    referenceId: "jsx-draft-0",
    actualId: "jsx-draft-0",
  });
  assert.equal(compare.strict.mismatched, 0);
  assert.equal(compare.strict.ssim, 1);
  call(
    "design_jsx",
    { ...args, operationId: "stale", chunks, mode: "commit" },
    true,
  );
  console.log(
    "MCP: prévia, cancelamento, gravação, conflito e comparação OK",
    saved.revision,
  );
} finally {
  rmSync(dir, { recursive: true, force: true });
}
