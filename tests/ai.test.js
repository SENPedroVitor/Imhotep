import test from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { buildScreen, describeDocument, lintDesign } from "../src/core/ai.js";
import { applyOperations, validateDocument } from "../src/core/document.js";
import { startServer } from "../src/server/index.js";

const spec = {
  name: "Login",
  elements: [
    { kind: "heading", text: "Bem-vindo de volta" },
    { kind: "text", text: "Entre para continuar usando o app." },
    { kind: "input", text: "seu@email.com" },
    { kind: "button", text: "Entrar" },
    { kind: "card", text: "Plano Pro\nTudo liberado por R$ 29/mês." },
  ],
};

test("create_screen spec vira documento válido e sem erros de lint", () => {
  const doc = { schemaVersion: 1, name: "Teste", nodes: [] };
  const { frameId, operations } = buildScreen(spec, doc);
  const next = applyOperations(doc, operations);
  validateDocument(next);
  const frame = next.nodes.find((n) => n.id === frameId);
  assert.equal(frame.type, "frame");
  assert.equal(frame.width, 390);
  const lint = lintDesign(next);
  assert.equal(lint.counts.error, 0, JSON.stringify(lint.issues));
  const summary = describeDocument(next);
  assert.equal(summary.frames.length, 1);
  assert.ok(summary.texts.some((t) => t.text === "Entrar"));
});

test("lint aponta contraste baixo e nó fora do pai", () => {
  const doc = {
    schemaVersion: 1,
    name: "Ruim",
    nodes: [
      {
        id: "f1",
        type: "frame",
        name: "Tela",
        x: 0,
        y: 0,
        width: 200,
        height: 200,
        fill: "#FFFFFF",
      },
      {
        id: "t1",
        type: "text",
        name: "Aviso",
        parentId: "f1",
        x: 180,
        y: 10,
        width: 80,
        height: 20,
        fill: "#CCCCCC",
        text: "oi",
        fontSize: 14,
        fontFamily: "Inter",
        fontWeight: 400,
      },
    ],
  };
  const lint = lintDesign(doc);
  assert.equal(lint.ok, false);
  assert.ok(lint.issues.some((i) => i.message.includes("Contraste")));
  assert.ok(lint.issues.some((i) => i.message.includes("Fora dos limites")));
});

test("servidor é ai-only: raiz JSON e nenhuma interface humana servida", async (t) => {
  const dir = mkdtempSync(join(tmpdir(), "imhotep-ai-"));
  const app = await startServer({ port: 0, dataDir: dir, seed: false });
  t.after(async () => {
    await app.close();
    rmSync(dir, { recursive: true, force: true });
  });
  const base = `http://127.0.0.1:${app.port}`;
  const root = await (await fetch(`${base}/`)).json();
  assert.equal(root.mode, "ai-only");
  for (const path of [
    "/app.js",
    "/workbench.js",
    "/interface.css",
    "/index.html",
  ])
    assert.equal((await fetch(`${base}${path}`)).status, 404, path);
});

test("create_screen preserva colunas e linhas aninhadas", () => {
  const doc = { schemaVersion: 1, name: "Teste", nodes: [] };
  const { operations } = buildScreen(
    {
      name: "Painel",
      elements: [
        {
          kind: "column",
          children: [
            {
              kind: "row",
              gap: 10,
              elements: [
                { kind: "text", text: "A" },
                { kind: "button", text: "B" },
              ],
            },
          ],
        },
      ],
    },
    doc,
  );
  const { nodes } = applyOperations(doc, operations);
  const row = nodes.find((n) => n.layout === "horizontal");
  assert.equal(nodes.find((n) => n.id === row.parentId).layout, "vertical");
  assert.equal(nodes.filter((n) => n.parentId === row.id).length, 2);
  assert(nodes.some((n) => n.text === "B"));
});
