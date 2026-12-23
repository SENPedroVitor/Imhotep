import { execFile } from "node:child_process";
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { promisify } from "node:util";
import { startServer } from "../src/server/index.js";

const spec = process.argv[2] ?? "examples/screen-login.json";
const output = resolve(process.argv[3] ?? "artifacts");
const temp = await mkdtemp(join(tmpdir(), "imhotep-"));
try {
  const app = await startServer({
    port: 0,
    seed: false,
    dataDir: join(temp, "data"),
    backupDir: join(temp, "backups"),
    publicOrigin: "",
  });
  try {
    async function cli(...args) {
      const { stdout } = await promisify(execFile)(
        process.execPath,
        ["src/cli/index.js", ...args],
        {
          env: { ...process.env, IMHOTEP_URL: `http://127.0.0.1:${app.port}` },
          maxBuffer: 16 * 1024 * 1024,
        },
      );
      return JSON.parse(stdout);
    }
    const { id } = await cli("create", "Demonstração");
    const { frameId } = await cli("screen", id, spec);
    const report = await cli("lint", id);
    await mkdir(output, { recursive: true });
    const dir = await mkdtemp(join(output, "demo-"));
    await cli("render", id, join(dir, "tela.png"), frameId);
    await cli("export", id, join(dir, "index.html"), frameId);
    await cli("export", id, join(dir, "Tela.tsx"), frameId);
    await writeFile(join(dir, "lint.json"), JSON.stringify(report, null, 2));
    console.log("Abra", join(dir, "index.html"));
    console.log("PNG, React e relatório de design em", dir);
  } finally {
    await app.close();
  }
} finally {
  await rm(temp, { recursive: true, force: true });
}
