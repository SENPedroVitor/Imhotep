import test from "node:test";
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { createInterface } from "node:readline";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { transform } from "esbuild";
import { buildScreen, lintDesign } from "../src/core/ai.js";
import {
  applyOperations,
  blankDocument,
  validateDocument,
} from "../src/core/document.js";
import { layoutDocument } from "../public/renderer.js";
import { startServer } from "../src/server/index.js";

test("composed dashboard compiles editably into nested frames, grid and table cells", async () => {
  const spec = JSON.parse(
    await readFile("examples/screen-dashboard.json", "utf8"),
  );
  const doc = blankDocument("Teste");
  const built = buildScreen(spec, doc);
  assert.ok(built.operations.length <= 200);
  const d = layoutDocument(applyOperations(doc, built.operations));
  const screen = d.nodes.find((n) => n.id === built.frameId);
  const menu = d.nodes.find((n) => n.name === "Menu");
  const review = d.nodes.find((n) => n.name === "Revisão");
  const grid = d.nodes.find((n) => n.name === "Indicadores");
  const table = d.nodes.find((n) => n.name === "Notas");
  assert.equal(screen.layout, "vertical");
  assert.equal(menu.width, 180);
  assert.equal(review.x - menu.x, 196);
  assert.equal(grid.layout, "grid");
  assert.equal(grid.columns, 3);
  assert.equal(table.layout, "vertical");
  assert.ok(d.nodes.find((n) => n.text === "Horizonte Ltda."));
  assert.ok(d.nodes.some((n) => n.componentMain && n.name === "Botão"));
  const lint = lintDesign(d);
  assert.equal(lint.counts.error, 0, JSON.stringify(lint.issues));
  assert.equal(lint.counts.warn, 0, JSON.stringify(lint.issues));
  assert.throws(
    () => buildScreen({ ...spec, height: 100 }, doc),
    /Altura da tela insuficiente/,
  );
  assert.throws(
    () =>
      buildScreen(
        { elements: [{ kind: "table", headers: ["A", "B"], rows: [["val"]] }] },
        doc,
      ),
    /Tabela exige/,
  );
  assert.throws(
    () =>
      buildScreen(
        {
          width: 150,
          elements: [
            {
              kind: "row",
              elements: [{ kind: "text", text: "A", width: 300 }],
            },
          ],
        },
        doc,
      ),
    /largura disponível/,
  );
});

test("nested component frames can be registered and reused; legacy specs remain compatible", () => {
  let d = blankDocument("Componentes");
  const built = buildScreen(
    {
      width: 500,
      elements: [
        {
          kind: "column",
          name: "Cartão composto",
          component: true,
          padding: 12,
          gap: 6,
          fill: "#F1F4F2",
          elements: [
            { kind: "text", text: "Título", fontSize: 16 },
            { kind: "button", text: "Continuar", fill: "#234D3B" },
          ],
        },
      ],
    },
    d,
  );
  d = applyOperations(d, built.operations);
  const source = d.nodes.find((n) => n.name === "Cartão composto");
  assert.equal(source.componentMain, true);
  d = applyOperations(
    d,
    buildScreen(
      { name: "Cópia", width: 500, elements: [{ componentId: source.id }] },
      d,
    ).operations,
  );
  const instance = d.nodes.find((n) => n.sourceId === source.id);
  assert.ok(instance);
  assert.ok(d.nodes.some((n) => n.parentId === instance.id));
});

const root = {
  id: "root",
  type: "frame",
  name: "Tela",
  x: 0,
  y: 0,
  width: 300,
  height: 200,
  fill: "#FFFFFF",
};
const rect = {
  id: "dark",
  type: "rectangle",
  name: "Fundo escuro",
  parentId: "root",
  x: 20,
  y: 20,
  width: 200,
  height: 70,
  fill: "#234D3B",
};
const label = {
  id: "label",
  type: "text",
  name: "Legenda",
  parentId: "root",
  x: 40,
  y: 40,
  width: 100,
  height: 20,
  text: "Continuar",
  fontSize: 14,
  fill: "#FFFFFF",
};
const lintNodes = (nodes) =>
  lintDesign({ schemaVersion: 1, name: "Teste", nodes });
test("contrast follows real sibling paint order and uses the visible solid background", () => {
  let l = lintNodes([root, rect, label]);
  assert.equal(l.counts.error, 0);
  assert.equal(l.counts.warn, 0);
  l = lintNodes([root, label, rect]); // dark rect painted after label is not its background
  assert.equal(l.counts.error, 1);
  l = lintNodes([root, rect, { ...label, fill: "#345445" }]);
  assert.equal(l.counts.error, 1);
  // A sibling in a subtree painted earlier should still be visible behind label.
  const group = { ...rect, id: "group", type: "frame", fill: "none" };
  const child = { ...rect, id: "child", parentId: "group", x: 0, y: 0 };
  assert.equal(lintNodes([root, group, child, label]).counts.warn, 0);
});
test("contrast does not certify partial, translucent, rounded or transformed backgrounds", () => {
  for (const candidate of [
    { ...rect, width: 50 },
    { ...rect, fill: "#234D3B80" },
    { ...rect, opacity: 0.5 },
    { ...rect, rotation: 12 },
    { ...rect, radius: 40, width: 80, height: 70 },
  ]) {
    const l = lintNodes([root, candidate, label]);
    assert.equal(l.counts.error, 0);
    assert.ok(
      l.issues.some(
        (i) => i.nodeId === "label" && i.message.includes("não verificável"),
      ),
      JSON.stringify(l),
    );
  }
  const l = lintNodes([root, { ...rect, fill: "none" }, label]);
  assert.equal(l.counts.error, 1);
});

test("page defaults inherit parent regardless of node order; reparent remains page-consistent", () => {
  let d = validateDocument({
    schemaVersion: 1,
    name: "Páginas",
    pages: [
      { id: "one", name: "Uma" },
      { id: "two", name: "Duas" },
    ],
    nodes: [
      { ...label, parentId: "new" },
      { ...root, id: "new", pageId: "two" },
      { ...root, id: "first", pageId: "one" },
    ],
  });
  assert.equal(d.nodes[0].pageId, "two");
  d = applyOperations(d, [
    {
      type: "create_node",
      node: { ...rect, id: "new-group", type: "frame", parentId: "new" },
    },
    {
      type: "update_node",
      id: "label",
      changes: { parentId: "new-group", x: 20, y: 12 },
    },
  ]);
  assert.equal(d.nodes.find((n) => n.id === "new-group").pageId, "two");
  assert.throws(
    () =>
      applyOperations(d, [
        { type: "update_node", id: "label", changes: { parentId: "first" } },
      ]),
    /Pai em página diferente.*pageId/,
  );
  assert.throws(
    () =>
      applyOperations(d, [
        {
          type: "create_node",
          node: { ...rect, id: "mismatch", parentId: "new", pageId: "one" },
        },
      ]),
    /Pai em página diferente/,
  );
  d = applyOperations(d, [
    {
      type: "update_node",
      id: "label",
      changes: { parentId: "first", pageId: "one" },
    },
  ]);
  assert.equal(d.nodes.find((n) => n.id === "label").pageId, "one");
  d = applyOperations(d, [
    { type: "create_component", id: "new-group" },
    {
      type: "instantiate_component",
      componentId: "new-group",
      id: "copy",
      parentId: "first",
    },
  ]);
  assert.equal(d.nodes.find((n) => n.id === "copy").pageId, "one");
  assert.throws(
    () =>
      applyOperations(d, [
        {
          type: "instantiate_component",
          componentId: "new-group",
          id: "copy-bad",
          parentId: "first",
          pageId: "two",
        },
      ]),
    /Pai em página diferente/,
  );
});

test(
  "MCP smoke: create composed screen on second page, patch, lint, render PNG and export React",
  { timeout: 20000 },
  async (t) => {
    const dir = await mkdtemp(join(tmpdir(), "imhotep-mcp-composition-"));
    const app = await startServer({ port: 0, dataDir: dir, seed: false });
    const child = spawn(process.execPath, ["src/mcp/index.js"], {
      env: { ...process.env, IMHOTEP_URL: "http://127.0.0.1:" + app.port },
      stdio: ["pipe", "pipe", "inherit"],
    });
    t.after(async () => {
      child.kill();
      await app.close();
      await rm(dir, { recursive: true, force: true });
    });
    const lines = createInterface({ input: child.stdout })[
      Symbol.asyncIterator
    ]();
    let id = 0;
    async function rpc(method, params = {}) {
      child.stdin.write(
        JSON.stringify({ jsonrpc: "2.0", id: ++id, method, params }) + "\n",
      );
      const response = JSON.parse((await lines.next()).value);
      assert.equal(response.id, id);
      assert.ok(
        response.result && !response.result.isError,
        JSON.stringify(response),
      );
      return response.result;
    }
    const call = async (name, args) => {
      const r = await rpc("tools/call", { name, arguments: args });
      const c = r.content[0];
      if (c.type === "image") return Buffer.from(c.data, "base64");
      if (name === "export_code") return c.text;
      return JSON.parse(c.text);
    };
    const tools = await rpc("tools/list");
    assert.ok(
      tools.tools.find((t) => t.name === "create_screen").inputSchema.$defs
        .element.properties.rows,
    );
    const { id: projectId } = await call("create_project", { name: "Smoke" });
    await call("apply_patch", {
      projectId,
      author: "test",
      baseRevision: 0,
      operationId: "page",
      operations: [
        {
          type: "set_project_data",
          field: "pages",
          value: [
            { id: "page-1", name: "Página 1" },
            { id: "page-2", name: "Dashboard" },
          ],
        },
      ],
    });
    const spec = JSON.parse(
      await readFile("examples/screen-dashboard.json", "utf8"),
    );
    const args = {
      projectId,
      author: "test",
      baseRevision: 1,
      operationId: "dashboard",
      spec: { ...spec, pageId: "page-2" },
    };
    const built = await call("create_screen", args);
    assert.equal((await call("create_screen", args)).replayed, true);
    const project = app.store.get(projectId);
    const text = project.document.nodes.find(
      (n) => n.text === "Horizonte Ltda.",
    );
    assert.equal(text.pageId, "page-2");
    await call("apply_patch", {
      projectId,
      author: "test",
      baseRevision: built.revision,
      operationId: "rename",
      operations: [
        {
          type: "update_node",
          id: text.id,
          changes: { text: "Empresa de teste" },
        },
      ],
    });
    const l = await call("lint_design", { projectId });
    assert.equal(l.counts.error, 0, JSON.stringify(l.issues));
    assert.equal(l.counts.warn, 0, JSON.stringify(l.issues));
    const png = await call("render_frame", {
      projectId,
      frameId: built.frameId,
      format: "png",
    });
    assert.equal(png.subarray(0, 8).toString("hex"), "89504e470d0a1a0a");
    const react = await call("export_code", {
      projectId,
      frameId: built.frameId,
      format: "react",
    });
    assert.match(react, /Empresa de teste/);
    await transform(react, { loader: "tsx" });
  },
);
