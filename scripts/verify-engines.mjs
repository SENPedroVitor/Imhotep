import * as Y from "yjs";
import { sample } from "./fig-sample.mjs";
import { runHarness } from "./harness.ts";
import { writeFileSync } from "node:fs";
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
  assert(
    call("design_skills", {}).some(
      ([name, body]) =>
        name === "Ícones SVG" && body.includes("generate-icons"),
    ),
  );
  const p = call("create_project", { name: "Workbench" });
  const work = {
    projectId: p.id,
    operationId: "layers",
    author: "Teste",
    baseRevision: p.revision,
  };
  const create = (id, type, extra) => ({
    type: "create_node",
    node: {
      id,
      type,
      pageId: p.document.pages[0].id,
      name: id,
      x: 0,
      y: 0,
      width: 80,
      height: 10,
      ...extra,
    },
  });
  const rec = call("apply_patch", {
    ...work,
    operations: [
      create("panel", "frame", {
        width: 420,
        height: 400,
        componentMain: true,
      }),
      create("body", "text", {
        parentId: "panel",
        text: "Teste",
        fontSize: 18,
      }),
      create("box", "frame", { width: 390, height: 300, x: 520 }),
      create("short", "text", { parentId: "box", text: "A\nB", fontSize: 16 }),
      create("second", "text", {
        parentId: "box",
        text: "Texto",
        fontSize: 16,
      }),
      create("curve", "path", {
        parentId: "box",
        y: 80,
        pathData: "M0 0 C10 0 20 10 30 10",
        pathWidth: 30,
        pathHeight: 10,
      }),
    ],
  });
  for (const width of [390, 768, 1440]) {
    const report = call("review_layout", { projectId: p.id, width });
    assert(report.issues.some((i) => i.kind === "siblingOverlap"));
    assert(report.issues.some((i) => i.kind === "possibleTextOverflow"));
  }
  const patchPreview = call("repair_text", { projectId: p.id });
  assert.equal(patchPreview.operations.length, 2);
  const fixed = call("repair_text", {
    ...work,
    baseRevision: rec.revision,
    operationId: "fix",
    apply: true,
  });
  assert.equal(fixed.revision, rec.revision + 1);
  call("edit_vector", {
    ...work,
    nodeId: "curve",
    operationId: "split",
    baseRevision: fixed.revision,
    index: 0,
    t: 0.5,
  });
  assert.equal(
    call("edit_vector", { projectId: p.id, nodeId: "curve" }).contours[0]
      .anchors.length,
    3,
  );
  const dest = call("create_project", { name: "Library" });
  const copy = call("copy_component", {
    ...work,
    projectId: dest.id,
    baseRevision: dest.revision,
    sourceProjectId: p.id,
    componentId: "panel",
    operationId: "lib",
  });
  assert(
    copy.document.nodes.some(
      (n) => n.name === "body" && n.parentId === "lib-lib-0",
    ),
  );
  for (const [format, marker] of Object.entries({
    vue: "<template>",
    svelte: "data:image/svg",
    flutter: "SvgPicture",
    "react-native": "SvgXml",
    tokens: "{",
    prototype: "data-node-id",
  })) {
    const output = execFileSync(
      bin,
      ["--data-dir", dir, "cli", "export", p.id, "--format", format],
      { encoding: "utf8" },
    );
    assert(output.includes(marker));
  }
  console.log("Layout, revisão, reparo, Bézier, cópia e exportações OK");
  const mod = join(dir, "Design.ts");
  const sync = (...extra) =>
    execFileSync(bin, ["--data-dir", dir, "cli", "sync", p.id, mod, ...extra], {
      stdio: "pipe",
    });
  sync();
  const ts = readFileSync(mod, "utf8");
  assert(ts.includes('"name": "curve"'));
  writeFileSync(mod, ts.replace('"name": "curve"', '"name": "Curva editada"'));
  sync("--apply");
  assert.throws(() => sync("--apply"));
  assert(
    JSON.stringify(
      call("get_node", { projectId: p.id, nodeId: "curve" }),
    ).includes("Curva editada"),
  );
  writeFileSync(mod, "throw Error('Este código não deve executar')");
  assert.throws(() => sync("--apply"));
  const nestedProject = call("create_project", { name: "Layouts" });
  const nested = call("create_screen", {
    projectId: nestedProject.id,
    baseRevision: nestedProject.revision,
    author: "Teste",
    operationId: "nested",
    spec: {
      name: "Resumo",
      elements: [
        {
          kind: "column",
          children: [
            {
              kind: "row",
              gap: 10,
              children: [
                { kind: "text", text: "A" },
                { kind: "button", text: "B" },
              ],
            },
          ],
        },
      ],
    },
  });
  const row = nested.document.nodes.find(
    (n) => n.layout === "horizontal" && n.name === "row",
  );
  assert.equal(
    nested.document.nodes.filter((n) => n.parentId === row.id).length,
    2,
  );
  assert.equal(
    nested.document.nodes.find((n) => n.id === row.parentId).layout,
    "vertical",
  );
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
  assert.equal(draft.author, "Kendrick");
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
  const snap = call("collab_state", { projectId: id });
  function delta(key, v) {
    const d = new Y.Doc();
    Y.applyUpdate(d, Buffer.from(snap.update, "base64"));
    const vec = Y.encodeStateVector(d);
    d.getMap("fields").set("jsx-draft-0:" + key, JSON.stringify(v));
    return Buffer.from(Y.encodeStateAsUpdate(d, vec)).toString("base64");
  }
  const send = (op, updates, fail = false) =>
    call(
      "collab_merge",
      { ...args, operationId: op, baseRevision: snap.baseRevision, updates },
      fail,
    );
  send("change-x", [delta("x", 81)]);
  const later = send("change-y", [delta("y", 76), delta("width", 420)]);
  assert.equal(later.revision, saved.revision + 2);
  const merged = new Y.Doc();
  Y.applyUpdate(
    merged,
    Buffer.from(call("collab_state", { projectId: id }).update, "base64"),
  );
  for (const [key, v] of Object.entries({ x: 81, y: 76, width: 420 }))
    assert.equal(
      JSON.parse(merged.getMap("fields").get("jsx-draft-0:" + key)),
      v,
    );
  send("conflict", [delta("x", 82)], true);
  send("protected", [delta("id", "new")], true);
  const cli = (...argv) =>
    execFileSync(bin, ["--data-dir", dir, "cli", ...argv], {
      encoding: "utf8",
    });
  for (const [filename, data, label] of [
    ["test.fig", await sample(), "Olá"],
    ["test.html", "<style>body{display:flex}</style><div>Teste</div>", "Teste"],
  ]) {
    const path = join(dir, filename);
    writeFileSync(path, data);
    const project = JSON.parse(cli("import", path, "--width", "390"));
    if (filename.endsWith(".fig")) {
      const frame = project.document.nodes.find((n) => n.id === "fig-1-3");
      assert.equal(frame.layout, "vertical");
      assert.equal(frame.gap, 12);
      assert.equal(frame.effects[0].blur, 4);
    }
    assert(project.document.nodes.some((n) => n.text === label));
    const out = path + ".imhotep";
    cli("save", project.id, out);
    assert.deepEqual(
      JSON.parse(cli("import", out)).document.nodes,
      project.document.nodes,
    );
  }
  const fake = join(dir, "mock-codex");
  writeFileSync(
    fake,
    `#!/usr/bin/env bun
const prompt=await Bun.stdin.text()
if(prompt.includes("icon-test")&&(!prompt.includes("pathData")||!prompt.includes("generate-icons/SKILL.md")))process.exit(3)
if(!prompt.includes("test-input")||Bun.argv.some(a=>["resume","--resume","--session"].includes(a))!==prompt.includes("expect-resume"))process.exit(2)
console.log(JSON.stringify({type:"thread.started",thread_id:"fake-thread",sessionID:"fake-thread",session_id:"fake-thread"}))
console.log(JSON.stringify({type:"turn.completed"}))
`,
    { mode: 0o700 },
  );
  const opts = {
    directory: dir,
    projectId: id,
    session: "test",
    prompt: "test-input",
  };
  const events = [];
  const run = (extra = {}) =>
    runHarness({ ...opts, ...extra }, fake, (e) => events.push(e));
  await run({ prompt: "/generate-icons test-input icon-test" });
  await run({ prompt: "test-input expect-resume" });
  await run({ forget: true });
  await run();
  assert.deepEqual(
    events.filter((e) => e.type === "imhotep.session").map((e) => e.isResume),
    [false, true, false],
  );
  for (const agent of ["claude", "opencode"]) {
    await run({ agent });
    await run({ agent, prompt: "test-input expect-resume" });
    await run({ agent, forget: true });
    assert.deepEqual(
      events
        .filter((e) => e.type === "imhotep.session")
        .slice(-2)
        .map((e) => e.isResume),
      [false, true],
    );
  }
  console.log("Yjs, FIG, HTML, .imhotep e sessões simuladas OK");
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
