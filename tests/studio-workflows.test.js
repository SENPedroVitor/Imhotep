import { test } from "node:test";
import assert from "node:assert/strict";
import { applyOperations, blankDocument } from "../src/core/document.js";
import {
  encode,
  decode,
  figmaDocument,
  compareDocs,
  importLibrary,
} from "../src/core/files.js";
import { plan } from "../src/core/studio.js";
import { exportCode } from "../src/core/export-code.js";
import { diffImage } from "../src/core/compare.js";
import { layoutDocument } from "../public/renderer.js";
import { rebaseCheck } from "../src/core/agents.js";
import { staticJsx } from "../src/core/source.js";
import { buildScreen } from "../src/core/ai.js";
import { readFile } from "node:fs/promises";
import { transform } from "esbuild";

test("arquivo estável, diff visual, comentários e tarefas", async () => {
  const doc = blankDocument("Projeto"),
    nodeId = doc.nodes[0].id;
  doc.nodes[0].radius = 0;
  assert.equal(encode(decode(encode(doc))), encode(doc));
  const p = plan(nodeId, "Carrinho", "s");
  const a = applyOperations(doc, [
    ...p,
    { type: "comment", id: "note", text: "privado", nodeId },
    { type: "update_node", id: nodeId, changes: { fill: "#112233" } },
  ]);
  assert.deepEqual(compareDocs(doc, a).changed[0].properties, ["fill"]);
  assert.equal((await diffImage(doc, a, nodeId)).count, 960 * 640);
  assert.ok(!(await exportCode(a)).includes("privado"));
  assert.throws(() => applyOperations(a, [{ type: "claim_task", id: "s-1" }]));
  const claim = { type: "claim_task", id: "s-0", author: "worker" };
  const b = applyOperations(a, [
    claim,
    { type: "submit_task", id: "s-0", author: "worker", result: "terminado" },
  ]);
  assert.equal(rebaseCheck([claim], a, b).ok, false);
  assert.throws(() =>
    applyOperations(b, [
      { type: "review_task", id: "s-0", author: "worker", approve: true },
    ]),
  );
  const c = applyOperations(b, [
    { type: "review_task", id: "s-0", author: "review", approve: true },
    { type: "claim_task", id: "s-1" },
  ]);
  assert.equal(c.studio.tasks[1].status, "working");
});
test("biblioteca, tema e conexão React", async () => {
  const d = blankDocument("Kit");
  const spec = JSON.parse(await readFile("examples/system.json"));
  const a = applyOperations(d, buildScreen(spec, d).operations);
  const b = applyOperations(d, importLibrary(a, d));
  const button = b.nodes.find((n) => n.semanticTag === "button");
  const c = applyOperations(b, [
    { type: "define_theme", id: "dark", values: { brand: "#111111" } },
    { type: "use_theme", id: "dark" },
    {
      type: "connect_code",
      id: button.id,
      name: "Button",
      from: "@/ui/button",
      props: { variant: "outline" },
    },
  ]);
  assert.equal(
    layoutDocument(c).nodes.find((n) => n.id === button.id).fill,
    "#111111",
  );
  const tsx = await exportCode(c, "react", button.id);
  assert.match(tsx, /import \{Button as Linked0\}/);
  assert.match(tsx, /outline/);
  await transform(tsx, { loader: "tsx" });
  assert.equal(
    applyOperations(c, [{ type: "use_theme", id: "default" }]).tokens[0].value,
    a.tokens[0].value,
  );
});
test("Figma JSON, Grid e JSX estático", async () => {
  const a = figmaDocument({
    name: "Exemplo",
    document: {
      type: "FRAME",
      absoluteBoundingBox: { x: 0, y: 0, width: 220, height: 100 },
      children: [0, 1].map((i) => ({
        name: "n" + i,
        type: "TEXT",
        characters: "oi",
        absoluteBoundingBox: { x: 0, y: 0, width: 80, height: 24 },
      })),
    },
  });
  const b = applyOperations(a, [
    {
      type: "update_node",
      id: a.nodes[0].id,
      changes: { layout: "grid", columns: 2, padding: 10, gap: 10 },
    },
  ]);
  assert.equal(layoutDocument(b).nodes[2].x, 115);
  assert.match(await exportCode(b, "react"), /gridTemplateColumns/);
  assert.match(
    staticJsx(
      "export default function App(){return <button style={{fontSize:17}}>Olá</button>}",
    ),
    /font-size:17px/,
  );
});

test("instância escolhe a variante do mesmo conjunto", () => {
  const doc = blankDocument("Botões");
  const a = doc.nodes[0];
  const { nodes } = applyOperations(doc, [
    { type: "create_node", node: { ...a, id: "secondary", fill: "#abcabc" } },
    {
      type: "create_component",
      id: a.id,
      setId: "buttons",
      variant: "primary",
    },
    {
      type: "create_component",
      id: "secondary",
      setId: "buttons",
      variant: "subtle",
    },
    {
      type: "instantiate_component",
      id: "example",
      componentId: a.id,
      variant: "subtle",
    },
  ]);
  assert.equal(nodes.find((n) => n.id === "example").componentId, "secondary");
});
