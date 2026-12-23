import test from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { AgentPresence, rebaseCheck } from "../src/core/agents.js";
import { Store } from "../src/core/store.js";

test("lease: uma IA por tela, heartbeat renova, expira e libera", () => {
  const presence = new AgentPresence(1000);
  const t0 = 1_000_000;
  assert.equal(
    presence.claim({ agentId: "codex", projectId: "p1", frameId: "f1" }, t0).ok,
    true,
  );
  const denied = presence.claim(
    { agentId: "claude", projectId: "p1", frameId: "f1" },
    t0 + 100,
  );
  assert.equal(denied.ok, false);
  assert.equal(denied.owner, "codex");
  presence.heartbeat(
    { agentId: "codex", projectId: "p1", frameId: "f1", status: "editando" },
    t0 + 900,
  );
  assert.equal(presence.ownerOf("p1", "f1", t0 + 1500), "codex");
  assert.equal(presence.ownerOf("p1", "f1", t0 + 2000), undefined);
  presence.claim({ agentId: "claude", projectId: "p1", frameId: "f1" }, t0 + 2000);
  assert.equal(
    presence.release({ agentId: "codex", projectId: "p1", frameId: "f1" }, t0 + 2100).ok,
    false,
  );
  assert.equal(
    presence.release({ agentId: "claude", projectId: "p1", frameId: "f1" }, t0 + 2100).released,
    true,
  );
  presence.heartbeat({ agentId: "codex", projectId: "p1", status: "livre" }, t0 + 2050);
  const { agents } = presence.list("p1", t0 + 2100);
  assert.ok(agents.some((a) => a.agentId === "codex"));
});

const frame = (id, x) => ({
  id, type: "frame", name: id, x, y: 0, width: 200, height: 200, fill: "#FFFFFF",
});
const text = (id, parentId, fill) => ({
  id, type: "text", name: id, parentId, x: 10, y: 10, width: 100, height: 20,
  fill, text: id, fontSize: 14, fontFamily: "Inter", fontWeight: 400,
});

test("rebase: nós diferentes entram, mesmo nó conflita", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "imhotep-agents-"));
  const store = new Store(dir);
  t.after(() => {
    store.close();
    rmSync(dir, { recursive: true, force: true });
  });
  const project = store.create("Multi", {
    schemaVersion: 1,
    name: "Multi",
    nodes: [frame("f1", 0), frame("f2", 300), text("t1", "f1", "#111111"), text("t2", "f2", "#111111")],
  });
  // IA A edita t1 a partir da revisão 0.
  const a = store.mutate(project.id, {
    baseRevision: 0,
    operationId: "a-1",
    author: "codex",
    operations: [{ type: "update_node", id: "t1", changes: { fill: "#FF0000" } }],
  });
  assert.equal(a.revision, 1);
  // IA B, ainda na revisão 0, edita t2: rebase automático.
  const b = store.mutate(project.id, {
    baseRevision: 0,
    operationId: "b-1",
    author: "claude",
    operations: [{ type: "update_node", id: "t2", changes: { fill: "#00FF00" } }],
  });
  assert.equal(b.revision, 2);
  assert.equal(b.rebasedFrom, 0);
  // IA C, na revisão 0, edita o mesmo t1: conflito nomeando o nó.
  assert.throws(
    () =>
      store.mutate(project.id, {
        baseRevision: 0,
        operationId: "c-1",
        author: "montana",
        operations: [{ type: "update_node", id: "t1", changes: { fill: "#0000FF" } }],
      }),
    /Conflito com edição simultânea nos nós: t1/,
  );
  const check = rebaseCheck(
    [{ type: "rename_project", name: "Outro" }],
    project.document,
    store.get(project.id).document,
  );
  assert.equal(check.ok, true);
});
