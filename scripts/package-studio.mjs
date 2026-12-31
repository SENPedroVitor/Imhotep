import {
  copyFile,
  stat,
  readdir,
  mkdir,
  chmod,
  access,
} from "node:fs/promises";
import { join, resolve, dirname } from "node:path";
const [bin, out, runtime = process.execPath] = process.argv.slice(2);
if (!bin || !out) throw Error("Informe executável e pasta de destino");
const win = bin.toLowerCase().endsWith(".exe");
const dest = resolve(out);
await access(bin);
await mkdir(dest, { recursive: true });
// Bun cp may skip files when reusing a staging directory.
async function syncTree(src, target) {
  if ((await stat(src)).isDirectory()) {
    for (const entry of await readdir(src))
      await syncTree(join(src, entry), join(target, entry));
  } else {
    await mkdir(dirname(target), { recursive: true });
    await copyFile(src, target);
  }
}
for (const name of [
  "scripts/browser.mjs",
  "scripts/native-browser.mjs",
  "scripts/studio-http.mjs",
  "scripts/bridge-auth.mjs",
  "node_modules/jose",
  "scripts/update.mjs",
  "node_modules/playwright-core",
]) {
  await syncTree(name, join(dest, "engine", name));
}
for (const name of [
  "licenses",
  "THIRD_PARTY_NOTICES.md",
  "integrations/studio",
  ".agents/plugins",
  "examples/vinyl-sundays.imhotep",
  "examples/studio-ink.json",
  "examples/move-right.json",
  "desktop/BUN-LICENSE.md",
  "public/fonts/Inter-LICENSE.txt",
  "public/fonts/JetBrainsMono-LICENSE.txt",
  "public/fonts/Newsreader-LICENSE.txt",
  "PONTE.md",
]) {
  await syncTree(name, join(dest, name));
}
for (const [file, name] of [
  [bin, win ? "Imhotep.exe" : "imhotep"],
  [runtime, win ? "engine/bun.exe" : "engine/bun"],
]) {
  const path = join(dest, name);
  await copyFile(file, path);
  if (!win) await chmod(path, 0o755);
}

const result = await Bun.build({
  entrypoints: ["scripts/design-jsx.ts"],
  target: "bun",
  outdir: join(dest, "engine", "scripts"),
  naming: "design-jsx.js",
  minify: true,
});
if (!result.success)
  throw new AggregateError(result.logs, "Falha ao empacotar o motor JSX");

// Resolve OpenPencil's compiled "import" exports (its Bun source uses ?raw).
// The ESM bundles still execute on the portable Bun runtime.
const tools = await Bun.build({
  entrypoints: [
    "scripts/import-design.ts",
    "scripts/harness.ts",
    "scripts/sync-components.ts",
    "scripts/project-index.ts",
    "scripts/github-extension.ts",
  ],
  target: "node",
  format: "esm",
  outdir: join(dest, "engine", "scripts"),
  minify: true,
});
if (!tools.success)
  throw new AggregateError(tools.logs, "Motores de importação e sessões");
const assets = join(dest, "engine", "assets");
await mkdir(assets, { recursive: true });
for (const f of ["Inter.ttf", "Newsreader.ttf", "JetBrainsMono.ttf"])
  await copyFile(join("public/fonts", f), join(assets, f));
await copyFile(
  "node_modules/@open-pencil/html-engine/wasm/html-engine.wasm",
  join(assets, "html-engine.wasm"),
);
for (const pkg of ["react", "react-dom", "scheduler"]) {
  await syncTree(
    "node_modules/" + pkg + "/LICENSE",
    join(dest, "licenses", pkg + ".txt"),
  );
}
const ui = await Bun.build({
  entrypoints: ["scripts/react-boot.ts"],
  target: "browser",
  format: "iife",
  outdir: join(dest, "engine", "scripts"),
  minify: true,
  define: { "process.env.NODE_ENV": '"production"' },
});
if (!ui.success) throw Error(String(ui.logs));
const qa = await Bun.build({
  entrypoints: ["scripts/visual-react.ts"],
  target: "bun",
  external: ["playwright-core"],
  outdir: join(dest, "engine", "scripts"),
});
if (!qa.success) throw Error(String(qa.logs));
