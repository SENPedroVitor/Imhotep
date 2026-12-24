import { mkdir, writeFile, rename, rm, readFile } from "node:fs/promises";
import { join } from "node:path";
import { createHash, randomUUID } from "node:crypto";
const repo = "SENPedroVitor/Imhotep";
export async function check(directory, current, request = fetch) {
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
  if (await readFile(file).then(valid, () => false)) return message;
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
  return message;
}
if (import.meta.main) {
  try {
    console.log(await check(process.argv[2], process.argv[3]));
  } catch (e) {
    console.log(e.message);
    process.exitCode = 1;
  }
}
