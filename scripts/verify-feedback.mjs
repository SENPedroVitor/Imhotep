import { execFileSync } from "node:child_process";
import { tmpdir } from "node:os";
import { mkdtempSync, rmSync, writeFileSync, readFileSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
const dir = mkdtempSync(join(tmpdir(), "imhotep-review-"));
const run = (args, input) =>
  execFileSync(process.env.IMHOTEP_BIN, ["--data-dir", dir, ...args], {
    input,
    encoding: "utf8",
    maxBuffer: 16e6,
    stdio: ["pipe", "pipe", "pipe"],
  });
function call(name, args) {
  const response = JSON.parse(
    run(
      ["mcp"],
      JSON.stringify({
        jsonrpc: "2.0",
        id: 1,
        method: "tools/call",
        params: { name, arguments: args },
      }) + "\n",
    ),
  );
  const r = response.result;
  if (!r || r.isError) throw Error(JSON.stringify(response).slice(0, 700));
  return JSON.parse(r.content[0].text);
}
try {
  const p = call("create_project", { name: "Feedback" });
  const projectId = p.id;
  const draw = call("design_jsx", {
    projectId,
    baseRevision: p.revision,
    operationId: "responsive",
    author: "test",
    mode: "commit",
    chunks: [
      '<Frame width={1024} height={360} layout="horizontal" responsive="stack" padding={24} mobilePadding={16} mobileGap={12} gap={24} fill="#ffffff"><Frame width={440} height={210} fill="#bbddff"><Text x={16} y={16} width={300} height={56} fontFamily="Newsreader" fontSize={40} fill="#123456">Imhotep</Text></Frame><Frame width={440} height={210} fill="#ffbbcc" /></Frame>',
    ],
  });
  const id = draw.document.nodes.find(
    (n) => n.id.startsWith("jsx-responsive") && !n.parentId,
  ).id;
  const report = call("verify_react", {
    projectId,
    frameId: id,
    widths: [390, 768],
    includeCode: true,
  });
  const { code, ...metrics } = report;
  console.log("Ajuste de texto", metrics.correction);
  assert(report.before[0].changed > report.after[0].changed);
  assert(code.includes("ResizeObserver"));
  assert.equal(report.after.length, 3);
  for (const [i, r] of report.after.entries()) {
    assert.equal(r.width, r.renderedWidth);
    assert.equal(r.height, r.renderedHeight);
    assert(r.heatmap.startsWith("data:image/png"));
    assert(r.changed <= report.before[i].changed);
    assert(r.error <= report.before[i].error);
  }
  assert.equal(report.after[1].height, 464);
  const create = (id, variant) => ({
    type: "create_node",
    node: {
      id,
      pageId: p.document.pages[0].id,
      name: "Button",
      type: "frame",
      x: 0,
      y: 0,
      width: 140,
      height: 48,
      componentMain: true,
      componentSetId: "actions",
      variant,
    },
  });
  call("apply_patch", {
    projectId,
    author: "test",
    operationId: "variants",
    baseRevision: draw.revision,
    operations: [
      create("light", "light"),
      create("dark", "dark"),
      {
        type: "instantiate_component",
        componentId: "light",
        id: "button",
        x: 1280,
        y: 0,
      },
    ],
  });
  const path = join(dir, "Screen.tsx"),
    out = join(dir, "Updated.tsx");
  const original =
    'export function Screen(){return <Button variant="dark">Enviar</Button>}';
  writeFileSync(path, original);
  const sync = (...args) => run(["cli", "sync", projectId, path, ...args]);
  assert.equal(JSON.parse(sync()).changes[0].componentId, "dark");
  writeFileSync(
    path,
    `import {Button as CTA} from "./ui";export const Card=()=> <CTA variant={"dark"} />`,
  );
  assert.equal(JSON.parse(sync()).changes[0].componentId, "dark");
  sync("--write");
  assert(readFileSync(path, "utf8").includes('variant={"light"}'));
  writeFileSync(path, original);
  sync("--out", out);
  assert.equal(readFileSync(out, "utf8"), original.replace("dark", "light"));
  assert.equal(JSON.parse(sync("--diff"))[0].to, "light");
  sync("--write");
  assert.equal(readFileSync(path, "utf8"), original.replace("dark", "light"));
  writeFileSync(path, original);
  sync("--apply");
  assert.equal(JSON.parse(sync()).changes.length, 0);
  writeFileSync(path, "const b=<Button variant={theme}/>");
  assert.throws(() => sync("--apply"));
  run([
    "cli",
    "install-extension",
    join(process.cwd(), "examples/studio-ink.json"),
  ]);
  const memory = call("design_memory", { projectId, preferences: "Inter" });
  assert.equal(memory.preferences, "Inter");
  call("apply_extension", {
    projectId,
    extensionId: "studio-ink",
    author: "test",
    operationId: "ink",
    baseRevision: memory.revision,
  });
  run([
    "cli",
    "install-extension",
    join(process.cwd(), "examples/move-right.json"),
  ]);
  const move = {
    projectId,
    extensionId: "move-right",
    author: "test",
    operationId: "move",
    baseRevision: call("design_memory", { projectId }).revision,
    nodeIds: ["light"],
  };
  assert.equal(
    call("apply_extension", { ...move, preview: true }).operations[0].changes.x,
    8,
  );
  call("apply_extension", move);
  assert.equal(
    call("apply_extension", { ...move, preview: true }).operations[0].changes.x,
    16,
  );
  const claim = {
    projectId,
    frameId: "light",
    author: "test",
    action: "claim",
  };
  call("frame_claim", claim);
  assert.throws(() => call("frame_claim", { ...claim, author: "another" }));
  call("frame_claim", { ...claim, action: "release" });
  call("frame_claim", { ...claim, author: "another" });
  writeFileSync(join(dir, "tokens.css"), ":root{--accent:#123456}");
  assert(run(["cli", "index", projectId, dir, "--apply"]).includes("accent"));
  console.log("Sincronização TSX e verificação em três tamanhos OK");
  const project = call("create_project", { name: "Texturas e formas" });
  const pid = project.id;
  const patch = (operationId, baseRevision, operations) =>
    call("apply_patch", {
      projectId: pid,
      operationId,
      baseRevision,
      operations,
      author: "vector-test",
    });
  const createLayer = (id, type, extra) => ({
    type: "create_node",
    node: {
      id,
      name: id,
      pageId: project.document.pages[0].id,
      type,
      x: 0,
      y: 0,
      width: 128,
      height: 128,
      ...extra,
    },
  });
  const mesh = {
    type: "meshGradient",
    columns: 2,
    colors: ["#ff0000", "#00ff00", "#0000ff", "#ffffff"],
  };
  const angular = {
    type: "angularGradient",
    stops: [
      { offset: 0, color: "#000000" },
      { offset: 1, color: "#ffffff" },
    ],
  };
  const drawn = patch("textures", project.revision, [
    createLayer("textures", "frame", { width: 256, fill: "#ffffff" }),
    createLayer("mesh", "rectangle", { parentId: "textures", fills: [mesh] }),
    createLayer("angular", "rectangle", {
      parentId: "textures",
      x: 128,
      fills: [angular],
    }),
  ]);
  const textureReport = call("verify_react", {
    projectId: pid,
    frameId: "textures",
    widths: [],
  });
  console.log("React • malha e angular", textureReport.after[0].exactPercent);
  assert(
    !textureReport.after[0].sizeMismatch &&
      textureReport.after[0].exactPercent === 100,
  );
  const joined = patch("combine", drawn.revision, [
    { type: "update_node", id: "angular", changes: { x: 64 } },
    {
      type: "boolean",
      ids: ["mesh", "angular"],
      operation: "union",
      id: "combined",
    },
  ]);
  const edited = patch("intersection", joined.revision, [
    { type: "edit_boolean", id: "combined", operation: "intersect" },
  ]);
  assert.equal(
    edited.document.nodes.find((n) => n.id === "combined").width,
    64,
  );
  const split = patch("split", edited.revision, [
    { type: "edit_boolean", id: "combined" },
  ]);
  assert.deepEqual(
    split.document.nodes
      .filter((n) => n.parentId === "textures")
      .map((n) => n.id),
    ["mesh", "angular"],
  );
} finally {
  rmSync(dir, { recursive: true, force: true });
}
