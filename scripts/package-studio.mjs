import { copyFile, cp, mkdir, chmod, access } from "node:fs/promises";
import { join, resolve } from "node:path";
const [bin, out, runtime = process.execPath] = process.argv.slice(2);
if (!bin || !out) throw Error("Informe executável e pasta de destino");
const win = bin.toLowerCase().endsWith(".exe");
const dest = resolve(out);
await access(bin);
await mkdir(dest, { recursive: true });
for (const name of [
  "scripts/browser.mjs",
  "scripts/native-browser.mjs",
  "scripts/studio-http.mjs",
  "node_modules/playwright-core",
]) {
  await cp(name, join(dest, "engine", name), {
    recursive: true,
    dereference: true,
  });
}
for (const name of [
  "integrations/studio",
  ".agents/plugins",
  "examples/vinyl-sundays.imhotep",
  "desktop/BUN-LICENSE.md",
  "public/fonts/Inter-LICENSE.txt",
  "public/fonts/JetBrainsMono-LICENSE.txt",
  "public/fonts/Newsreader-LICENSE.txt",
  "PONTE.md",
]) {
  await cp(name, join(dest, name), { recursive: true });
}
for (const [file, name] of [
  [bin, win ? "Imhotep.exe" : "imhotep"],
  [runtime, win ? "engine/bun.exe" : "engine/bun"],
]) {
  const path = join(dest, name);
  await copyFile(file, path);
  if (!win) await chmod(path, 0o755);
}
