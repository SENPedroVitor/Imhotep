import { writeSync } from "node:fs";
// A reference board can exceed the stdout pipe capacity. Respect partial writes.
export async function send(value: unknown) {
  const bytes = Buffer.from(JSON.stringify(value) + "\n");
  let offset = 0;
  while (offset < bytes.length) {
    try {
      const n = writeSync(
        1,
        bytes,
        offset,
        Math.min(4096, bytes.length - offset),
      );
      if (!n) throw Error("Canal de saída encerrado");
      offset += n;
    } catch (e) {
      if ((e as NodeJS.ErrnoException).code !== "EAGAIN") throw e;
      await Bun.sleep(2);
    }
  }
}
