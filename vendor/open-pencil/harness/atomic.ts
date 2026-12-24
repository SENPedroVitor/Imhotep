import { randomUUID } from "node:crypto";
import { writeFile, rename, unlink } from "node:fs/promises";
export async function writeFileAtomic(
  path: string,
  text: string,
  options: { mode: number },
) {
  const tmp = path + "." + randomUUID();
  await writeFile(tmp, text, { ...options, flag: "wx" });
  try {
    await rename(tmp, path);
  } finally {
    await unlink(tmp).catch(() => {});
  }
}
