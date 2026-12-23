import test from "node:test";
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { mkdtemp, readFile, readdir, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { promisify } from "node:util";
import sharp from "sharp";
import { transform } from "esbuild";

test("demo gera PNG, HTML, React e lint sem servidor externo", async (t) => {
  const root = await mkdtemp(join(tmpdir(), "demo-test-"));
  t.after(() => rm(root, { recursive: true, force: true }));
  await promisify(execFile)(
    process.execPath,
    ["scripts/demo.mjs", "examples/screen-login.json", root],
    { env: { ...process.env, IMHOTEP_URL: "http://127.0.0.1:1" } },
  );
  const [dir] = await readdir(root);
  const file = (name) => join(root, dir, name);
  const png = await sharp(file("tela.png")).metadata();
  assert.deepEqual([png.format, png.width, png.height], ["png", 390, 844]);
  assert.match(
    await readFile(file("index.html"), "utf8"),
    /Bem-vindo de volta/,
  );
  const tsx = await readFile(file("Tela.tsx"), "utf8");
  assert.match(tsx, /Bem-vindo de volta/);
  await transform(tsx, { loader: "tsx" });
  assert.equal(JSON.parse(await readFile(file("lint.json"), "utf8")).ok, true);
});
