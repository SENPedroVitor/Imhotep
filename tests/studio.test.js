import test from "node:test";
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { createInterface } from "node:readline";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { transform } from "esbuild";
import { startServer } from "../src/server/index.js";
import { bundle } from "../src/cli/bundle.js";

test(
  "MCP cria biblioteca, reutiliza componentes e exporta uma revisão",
  { timeout: 20000 },
  async (t) => {
    const dir = await mkdtemp(join(tmpdir(), "studio-"));
    const app = await startServer({
      port: 0,
      dataDir: join(dir, "data"),
      seed: false,
    });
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
    async function call(name, args) {
      child.stdin.write(
        JSON.stringify({
          jsonrpc: "2.0",
          id: ++id,
          method: "tools/call",
          params: { name, arguments: args },
        }) + "\n",
      );
      const { result } = JSON.parse((await lines.next()).value);
      if (result.isError) throw new Error(result.content[0].text);
      return JSON.parse(result.content[0].text);
    }
    const { id: projectId } = await call("create_project", { name: "Kit" });
    const spec = JSON.parse(await readFile("examples/system.json", "utf8"));
    const args = {
      projectId,
      author: "codex",
      operationId: "kit",
      baseRevision: 0,
      spec,
    };
    const { frameId } = await call("create_screen", args);
    assert.equal((await call("create_screen", args)).replayed, true);
    await assert.rejects(
      call("create_screen", { ...args, spec: { ...spec, name: "Outro" } }),
      /reutilizado/,
    );
    const { tokens, components } = await call("get_design_system", {
      projectId,
    });
    assert.equal(components.length, 3);
    const agent = { projectId, frameId, agentId: "codex" };
    await call("agent_heartbeat", agent);
    await call("claim_frame", agent);
    assert.equal((await call("list_agents", { projectId })).leases.length, 1);
    await call("release_frame", agent);
    const button = components.at(-1);
    const next = await call("create_screen", {
      ...args,
      operationId: "second",
      baseRevision: 1,
      spec: { name: "Compra", elements: [{ componentId: button.id }] },
    });
    const { children } = await call("get_node", {
      projectId,
      nodeId: next.frameId,
    });
    assert.equal(children[0].sourceId, button.id);
    assert.equal((await call("describe_document", { projectId })).revision, 2);
    assert.equal((await call("lint_design", { projectId })).ok, true);
    tokens.find((t) => t.id === "brand").value = "#123456";
    await call("apply_patch", {
      projectId,
      author: "codex",
      baseRevision: 2,
      operationId: "update",
      operations: [
        { type: "set_project_data", field: "tokens", value: tokens },
        { type: "update_node", id: button.id, changes: { radius: 19 } },
      ],
    });
    const project = app.store.get(projectId);
    assert.equal(
      project.document.nodes.find((n) => n.id === children[0].id).radius,
      19,
    );
    const planned = await call("plan_work", {
      projectId,
      nodeId: next.frameId,
      brief: "Melhorar botão",
      operationId: "planning",
      baseRevision: project.revision,
      author: "Kendrick",
    });
    assert.equal(planned.tasks.length, 3);
    assert.equal((await call("get_studio", { projectId })).tasks.length, 3);
    assert.ok(await call("compare_revision", { projectId, from: 1 }));
    const out = await bundle(project, next.frameId, dir);
    assert.match(
      await readFile(join(out.dir, "tokens.css"), "utf8"),
      /--imhotep-brand: #123456/,
    );
    for (const name of ["Design.tsx", "DesignTailwind.tsx"]) {
      const code = await readFile(join(out.dir, name), "utf8");
      assert.match(code, /Continuar/);
      assert.match(code, /#123456/);
      await transform(code, { loader: "tsx" });
    }
  },
);
