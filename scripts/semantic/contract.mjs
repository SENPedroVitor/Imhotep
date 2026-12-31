import { execFileSync } from "node:child_process";
import {
  mkdirSync,
  mkdtempSync,
  copyFileSync,
  existsSync,
  readFileSync,
  writeFileSync,
  rmSync,
} from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import assert from "node:assert/strict";
const dir = mkdtempSync(join(tmpdir(), "code-connect-"));
try {
  mkdirSync(join(dir, "components"));
  for (const file of ["components/Button.tsx", "imhotep.json"])
    copyFileSync(join("examples/fiscal", file), join(dir, file));
  const run = (...args) =>
    execFileSync(
      "bun",
      [
        "scripts/semantic/export.mjs",
        "examples/fiscal/notas.imhotep",
        dir,
        ...args,
      ],
      { encoding: "utf8", stdio: "pipe" },
    );
  const screen = join(dir, "imhotep-generated", "Screen.tsx");
  const diff = run();
  assert.match(diff, /Button as ProductButton/);
  assert(!existsSync(screen));
  assert.equal(run("--write"), diff);
  assert.equal(run(), "");
  writeFileSync(screen, "// manual");
  assert.throws(() => run("--write"), /Edição manual preservada/);
  assert.equal(readFileSync(screen, "utf8"), "// manual");
  writeFileSync(
    join(dir, "imhotep.json"),
    JSON.stringify({ sources: ["../outside.tsx"] }),
  );
  assert.throws(() => run(), /Fonte inválida/);
} finally {
  rmSync(dir, { recursive: true, force: true });
}
