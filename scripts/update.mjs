import {
  mkdtemp,
  mkdir,
  writeFile,
  rename,
  rm,
  readFile,
} from "node:fs/promises";
import { join } from "node:path";
import { createHash, randomUUID } from "node:crypto";
const repo = "SENPedroVitor/Imhotep";
export async function check(directory, current, request = fetch, installRoot) {
  const get = async (url) => {
    const response = await request(url, {
      signal: AbortSignal.timeout(90000),
      headers: { "User-Agent": "Imhotep-Updater" },
    });
    if (!response.ok)
      throw Error("GitHub indisponível (" + response.status + ")");
    return response;
  };
  const info = await (
    await get("https://api.github.com/repos/" + repo + "/releases/latest")
  ).json();
  const tag = info.tag_name;
  if (!/^v\d+\.\d+\.\d+$/.test(tag) || info.draft || info.prerelease)
    throw Error("Versão inválida");
  if (Bun.semver.order(tag.slice(1), current) <= 0) return "Imhotep atualizado";
  const name =
    process.platform === "win32"
      ? "imhotep-windows-x64.zip"
      : "imhotep-linux-x64.tar.gz";
  const asset = info.assets.find((a) => a.name === name);
  if (
    !asset ||
    !/^sha256:[0-9a-f]{64}$/.test(asset.digest) ||
    asset.size > 300000000
  )
    throw Error("Pacote sem verificação disponível");
  const target = join(directory, "updates", tag);
  await mkdir(target, { recursive: true });
  const file = join(target, name);
  const valid = (bytes) =>
    bytes.length === asset.size &&
    "sha256:" + createHash("sha256").update(bytes).digest("hex") ===
      asset.digest;
  const message = "Versão " + tag + " pronta para extrair em " + file;
  const cached = await readFile(file).catch(() => null);
  if (cached && valid(cached))
    return installRoot ? stage(installRoot, tag, cached) : message;
  const bytes = await (
    await get(
      "https://github.com/" + repo + "/releases/download/" + tag + "/" + name,
    )
  ).bytes();
  if (!valid(bytes)) throw Error("Pacote inválido. Download descartado.");
  const tmp = file + "." + randomUUID();
  try {
    await writeFile(tmp, bytes, { flag: "wx" });
    await rename(tmp, file);
  } finally {
    await rm(tmp, { force: true });
  }
  return installRoot ? stage(installRoot, tag, bytes) : message;
}
async function stage(root, tag, bytes) {
  const versions = join(root, "versions");
  await mkdir(versions, { recursive: true });
  const work = await mkdtemp(join(versions, ".stage-"));
  const win = process.platform === "win32";
  const marker = join(versions, "current");
  try {
    const archive = join(work, win ? "app.zip" : "app.tar.gz");
    await writeFile(archive, bytes, { flag: "wx" });
    const tar = win
      ? join(process.env.SystemRoot || "C:\\Windows", "System32", "tar.exe")
      : "tar";
    const extract = Bun.spawn([tar, "-xf", archive, "-C", work], {
      stderr: "inherit",
    });
    if (await extract.exited) throw Error("Falha na extração");
    const folder = join(
      work,
      win ? "imhotep-windows-x64" : "imhotep-linux-x64",
    );
    const exe = win ? "Imhotep.exe" : "imhotep";
    for (const file of [
      exe,
      win ? "engine/bun.exe" : "engine/bun",
      "engine/scripts/studio-http.mjs",
    ]) {
      if (!(await Bun.file(join(folder, file)).exists()))
        throw Error("Pacote incompleto");
    }
    const test = Bun.spawn([join(folder, exe), "--version"], {
      stdout: "pipe",
    });
    const version = (await new Response(test.stdout).text()).trim();
    if ((await test.exited) || version !== "imhotep " + tag.slice(1))
      throw Error("Versão inesperada");
    const target = join(versions, tag);
    if (await Bun.file(join(target, exe)).exists())
      await rename(target, join(versions, tag + "-" + randomUUID()));
    await rename(folder, target);
    const temp = join(work, "next");
    await writeFile(temp, tag);
    await rename(temp, marker);
    return "Instalação concluída. Reabra pelo executável original. Para voltar use rollback.";
  } finally {
    await rm(work, { recursive: true, force: true });
  }
}
if (import.meta.main) {
  try {
    console.log(
      await check(
        process.argv[2],
        process.argv[3],
        fetch,
        process.argv[4] === "--install"
          ? join(import.meta.dir, "../..")
          : undefined,
      ),
    );
  } catch (e) {
    console.log(e.message);
    process.exitCode = 1;
  }
}
