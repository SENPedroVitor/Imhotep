import sharp from "sharp";
import { outlineFonts } from "./fonts.js";
import { renderSvg } from "../../public/renderer.js";
export async function diffImage(a, b, frame) {
  const render = async (doc) => {
    if (frame && !doc.nodes.some((n) => n.id === frame)) return null;
    return sharp(Buffer.from(renderSvg(outlineFonts(doc), frame)), {
      limitInputPixels: 16000000,
    })
      .ensureAlpha()
      .raw()
      .toBuffer({ resolveWithObject: true });
  };
  const images = await Promise.all([render(a), render(b)]);
  const width = Math.max(...images.map((i) => i?.info.width || 0)),
    height = Math.max(...images.map((i) => i?.info.height || 0));
  if (!width || !height || width * height > 16000000)
    throw new Error("Frame ausente ou grande demais");
  const out = Buffer.alloc(width * height * 4);
  function at(img, x, y, c) {
    return !img || x >= img.info.width || y >= img.info.height
      ? 0
      : img.data[(y * img.info.width + x) * 4 + c];
  }
  let count = 0;
  for (let y = 0; y < height; y++)
    for (let x = 0; x < width; x++) {
      const i = (y * width + x) * 4;
      let changed = false;
      for (let c = 0; c < 4; c++) {
        const v = at(images[1], x, y, c);
        out[i + c] = v;
        if (v !== at(images[0], x, y, c)) changed = true;
      }
      if (changed) {
        count++;
        out.writeUInt32BE(0xff285fff, i);
      } else out[i + 3] = Math.round(out[i + 3] * 0.25);
    }
  return {
    count,
    width,
    height,
    png: await sharp(out, { raw: { width, height, channels: 4 } })
      .png()
      .toBuffer(),
  };
}
