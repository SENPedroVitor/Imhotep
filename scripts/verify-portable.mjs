import { sample } from "./fig-sample.mjs";
import { mkdtemp, writeFile, rm } from "node:fs/promises";
import { join, resolve } from "node:path";
import { tmpdir } from "node:os";
import { execFileSync } from "node:child_process";
import assert from "node:assert/strict";
const bin = resolve(process.argv[2]);
const dir = await mkdtemp(join(tmpdir(), "imhotep-portable-"));
try {
  for (const [name, data, label] of [
    ["sample.fig", await sample(), "Olá"],
    ["sample.html", "<p>Teste</p>", "Teste"],
  ]) {
    await writeFile(join(dir, name), data);
    const project = JSON.parse(
      execFileSync(bin, ["--data-dir", dir, "cli", "import", name], {
        encoding: "utf8",
        cwd: dir,
      }),
    );
    assert(project.document.nodes.some((n) => n.text === label));
  }
  console.log("Importadores portáteis OK");
} finally {
  await rm(dir, { recursive: true, force: true });
}
