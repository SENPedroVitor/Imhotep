import {
  initCodec,
  getSchemaBytes,
  encodeMessage,
  createNodeChange,
  createNodeChangesMessage,
} from "@open-pencil/kiwi/fig/codec";
import { writeFigArchive } from "@open-pencil/fig";
import { deflateRawSync } from "node:zlib";
export async function sample() {
  await initCodec();
  const nodes = ["DOCUMENT", "CANVAS", "FRAME", "RECTANGLE", "TEXT"].map(
    (type, i) =>
      createNodeChange({
        sessionID: 1,
        localID: i + 1,
        parentSessionID: 1,
        parentLocalID: Math.min(i, 3),
        type,
        name: type,
        x: 12,
        y: 14,
        width: i === 2 ? 320 : 120,
        height: i === 2 ? 450 : 42,
        fill: { r: 1, g: 0, b: 0, a: 1 },
      }),
  );
  nodes[4].textData = { characters: "Olá" };
  return writeFigArchive({
    schemaDeflated: deflateRawSync(getSchemaBytes()),
    kiwiData: encodeMessage(createNodeChangesMessage(1, 1, nodes)),
    thumbnailPNG: new Uint8Array(),
    metaJSON: "{}",
  });
}
