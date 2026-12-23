// Run from the repository root after building the corresponding Rust target.
import { mkdir, copyFile, cp, mkdtemp, chmod } from "node:fs/promises";
import { join, resolve } from "node:path";
const [target = process.platform, binary, runtime = process.execPath] =
  process.argv.slice(2);
if (!["linux", "win32"].includes(target)) throw new Error("Use linux ou win32");
if (target !== process.platform && (!binary || !process.argv[4]))
  throw new Error("Informe o executável Rust e o Bun da plataforma de destino");
const ext = target === "win32" ? ".exe" : "";
await mkdir("artifacts", { recursive: true });
const dest = await mkdtemp(resolve("artifacts", "Imhotep-" + target + "-"));
const engine = join(dest, "engine");
await mkdir(join(engine, "scripts"), { recursive: true });
for (const entry of [
  "src",
  "public",
  "package.json",
  "bun.lock",
  "examples/system.json",
  "scripts/desktop.mjs",
  "scripts/browser.mjs",
  "scripts/seed.mjs",
  "scripts/prepare-pr.mjs",
  "examples/annotate.mjs",
  "integrations/vscode",
]) {
  await cp(entry, join(engine, entry), { recursive: true });
}
const installer = Bun.spawn(
  [
    process.execPath,
    "install",
    "--frozen-lockfile",
    "--production",
    "--os=" + target,
    "--cpu=x64",
  ],
  { cwd: engine, stdout: "inherit", stderr: "inherit" },
);
if (await installer.exited) throw new Error("Falha ao instalar o motor");
const exe = join(dest, "Imhotep" + ext);
await copyFile(binary || "desktop/target/release/imhotep" + ext, exe);
await copyFile(runtime, join(engine, "bun" + ext));
if (!ext)
  for (const file of [exe, join(engine, "bun")]) await chmod(file, 0o755);
await copyFile("desktop/README.md", join(dest, "LEIA-ME.md"));
await copyFile("THIRD_PARTY_NOTICES.md", join(dest, "THIRD_PARTY_NOTICES.md"));
await copyFile("desktop/BUN-LICENSE.md", join(dest, "BUN-LICENSE.md"));
await copyFile("ESTUDIO.md", join(dest, "ESTUDIO.md"));
console.log(dest);
