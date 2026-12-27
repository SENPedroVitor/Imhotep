import { BrowserTab } from "./browser.mjs";
import { execFileSync } from "node:child_process";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import assert from "node:assert/strict";
const bin = resolve(process.env.IMHOTEP_BIN);
const data = await mkdtemp(join(tmpdir(), "forms-"));
const dir = await mkdtemp(resolve(".forms-"));
const tab = new BrowserTab();
function run(args, input) {
  return execFileSync(bin, ["--data-dir", data, ...args], {
    input,
    encoding: "utf8",
    maxBuffer: 12e6,
  });
}
function call(name, args) {
  const reply = JSON.parse(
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
  assert(!reply.result?.isError, JSON.stringify(reply).slice(0, 400));
  return JSON.parse(reply.result.content[0].text);
}
try {
  const project = call("create_project", { name: "Contato" });
  const draw = call("design_jsx", {
    projectId: project.id,
    baseRevision: project.revision,
    operationId: "form",
    author: "studio",
    mode: "commit",
    chunks: [
      '<Frame width={1100} height={450} responsive="stack" layout="horizontal" stackAt={800} gap={30} tabletGap={12} fill="#ffffff"><Frame name="panel" width={300} height={120} fill="#aaeeff"/><Form width={320} height={200} name="signup"><Input x={10} y={10} width={260} field="email" inputType="email" required={1} label="Email" placeholder="Email"/><Button x={10} y={80} width={200} fill="#2277ff">Enviar</Button></Form></Frame>',
    ],
  });
  const id = draw.document.nodes.find(
    (n) => n.id.startsWith("jsx-form") && !n.parentId,
  ).id;
  const tsx = run([
    "cli",
    "export",
    project.id,
    "--format",
    "react",
    "--frame-id",
    id,
  ]);
  const entry = join(dir, "form.tsx");
  await writeFile(
    entry,
    tsx +
      '\nimport {createRoot} from "react-dom/client";createRoot(document.body).render(<Design onSubmit={(id,fields)=>document.body.dataset.sent=String(fields.get("email"))}/>);',
  );
  const build = await Bun.build({ entrypoints: [entry], target: "browser" });
  assert(build.success, build.logs.join("\n"));
  await tab.handle({ cmd: "init", w: 801, h: 560 });
  const page = tab.page;
  await page.setContent('<body style="margin:0"></body>');
  await page.addScriptTag({
    content: await build.outputs[0].text(),
    type: "module",
  });
  await page.waitForFunction(
    () => document.querySelector("form")?.getBoundingClientRect().left > 250,
    null,
    { timeout: 5000 },
  );
  await page.setViewportSize({ width: 800, height: 560 });
  await page.waitForFunction(
    () => document.querySelector("form")?.getBoundingClientRect().top >= 132,
    null,
    { timeout: 5000 },
  );
  await page.getByRole("button").click();
  assert.equal(await page.getAttribute("body", "data-sent"), null);
  await page.getByLabel("Email").fill("studio@example.org");
  await page.getByRole("button").click();
  assert.equal(
    await page.getAttribute("body", "data-sent"),
    "studio@example.org",
  );
  console.log("React: empilhamento em 800 px e envio validado OK");
} finally {
  await tab.close();
  await rm(data, { recursive: true, force: true });
  await rm(dir, { recursive: true, force: true });
}
