import { parseFigBuffer } from "@open-pencil/fig";
import {
  createHTMLEngine,
  setHTMLEngineLocator,
} from "@open-pencil/html-engine/styles";
import { pathToFileURL } from "node:url";
import { join } from "node:path";

function hex(values: number[]) {
  return (
    "#" +
    values
      .map((x) =>
        Math.round(Math.min(255, Math.max(0, x)))
          .toString(16)
          .padStart(2, "0"),
      )
      .join("")
  );
}
function color(s = "") {
  const c = s.match(/[\d.]+/g)?.map(Number);
  if (!c || c.length < 3 || c[3] === 0) return;
  return hex(c.length === 4 ? [...c.slice(0, 3), c[3] * 255] : c.slice(0, 3));
}
const px = (s: string) => parseFloat(s) || 0;
const supported = new Set([
  "article",
  "header",
  "footer",
  "section",
  "aside",
  "nav",
  "main",
  "form",
  "button",
  "table",
  "thead",
  "tbody",
  "tr",
  "h1",
  "h2",
  "h3",
  "p",
  "div",
  "span",
  "input",
  "label",
]);
export async function htmlDocument(html: string, width = 1280, height = 900) {
  if (![width, height].every((v) => Number.isInteger(v) && v >= 1 && v <= 8192))
    throw Error("Viewport inválida");
  const bundled = import.meta.path.endsWith(".js");
  const assets = join(import.meta.dir, "../assets");
  if (bundled)
    setHTMLEngineLocator(
      () => pathToFileURL(join(assets, "html-engine.wasm")).href,
    );
  const engine = await createHTMLEngine();
  for (const family of ["Inter", "Newsreader", "JetBrainsMono"])
    engine.addFont(
      await Bun.file(
        join(
          bundled ? assets : join(import.meta.dir, "../public/fonts"),
          family + ".ttf",
        ),
      ).bytes(),
    );
  engine.setGenericFamily("sans-serif", ["Inter"]);
  engine.setGenericFamily("serif", ["Newsreader"]);
  const capture = await engine.layout(html, {
    baseURL: "https://imhotep.invalid/",
    viewport: { width, height },
    fetch: async () => null,
  });
  const nodes: any[] = [];
  const boxes = new Map();
  const root = {
    id: "html-root",
    type: "frame",
    name: "HTML",
    pageId: "page-1",
    x: 0,
    y: 0,
    width,
    height,
    fill: "#FFFFFF",
  };
  nodes.push(root);
  for (const [i, item] of capture.nodes.entries()) {
    const parent = boxes.get(item.parent) ?? root;
    boxes.set(i, parent);
    if (
      !item.tag ||
      !item.box ||
      item.style?.visibility === "hidden" ||
      item.style?.display === "none"
    )
      continue;
    const [x, y, w, h] = item.box,
      s = item.style ?? {};
    if (w <= 0 || h <= 0) continue;
    const id = "dom-" + i;
    const bitmap = item.attrs?.["data-bitmap"];
    const name = (item.attrs?.id || item.tag).slice(0, 120);
    nodes.push({
      id,
      parentId: parent.id,
      pageId: "page-1",
      type: bitmap?.startsWith("data:image/jpeg;base64,") ? "image" : "frame",
      src: bitmap?.startsWith("data:image/jpeg;base64,") ? bitmap : undefined,
      name,
      x: x - parent.x,
      y: y - parent.y,
      width: w,
      height: h,
      fill: color(s["background-color"]),
      radius: px(s["border-top-left-radius"]),
      semanticTag: supported.has(item.tag) ? item.tag : undefined,
    });
    boxes.set(i, { id, x, y });
    root.height = Math.max(root.height, y + h);
    for (const line of item.lines ?? []) {
      for (const run of line.runs) {
        if (!("text" in run) || !run.text.trim()) continue;
        const size = px(s["font-size"]) || 16;
        nodes.push({
          type: "text",
          id: "txt-" + nodes.length,
          name: run.text.trim().slice(0, 36),
          pageId: "page-1",
          parentId: id,
          text: run.text,
          x: run.x - x,
          y: line.baseline - size - y,
          width: Math.max(1, run.width + 1),
          height: Math.max(1, line.height),
          fontSize: size,
          fontWeight: Math.round(px(s["font-weight"]) || 400),
          fontFamily: /Newsreader/.test(s["font-family"])
            ? "Newsreader"
            : /mono/i.test(s["font-family"])
              ? "JetBrains Mono"
              : "Inter",
          fill: color(s.color) ?? "#000000",
        });
      }
    }
    if (nodes.length > 2000) throw Error("O HTML ultrapassa 2000 camadas");
  }
  return {
    schemaVersion: 1,
    name: "HTML",
    pages: [{ id: "page-1", name: "Página 1" }],
    nodes,
  };
}

export function figDocument(bytes: Uint8Array) {
  const { nodeChanges } = parseFigBuffer(bytes.slice().buffer as ArrayBuffer);
  const key = (g: any) =>
    g ? "fig-" + g.sessionID + "-" + g.localID : undefined;
  const all = new Map(
    nodeChanges
      .filter((n) => n.guid && n.phase !== "REMOVED")
      .map((n) => [key(n.guid), n]),
  );
  const pages = Array.from(all.values())
    .filter((n) => n.type === "CANVAS")
    .map((n) => ({ id: key(n.guid), name: n.name || "Página" }));
  if (!pages.length) pages.push({ id: "page-1", name: "Página 1" });
  const nodes: any[] = [];
  const parent = (n: any) => all.get(key(n.parentIndex?.guid));
  for (const [id, n] of all) {
    if (
      ["CANVAS", "DOCUMENT", "VARIABLE", "VARIABLE_SET"].includes(n.type) ||
      n.styleType
    )
      continue;
    let ancestor = parent(n),
      depth = 0;
    while (ancestor && ancestor.type !== "CANVAS") {
      if (++depth > 128) throw Error("Hierarquia FIG inválida");
      ancestor = parent(ancestor);
    }
    const pageId = key(ancestor?.guid) ?? pages[0].id;
    const m = n.transform;
    const solid = n.fillPaints?.find(
      (p) => p.type === "SOLID" && p.visible !== false,
    )?.color;
    const type =
      n.type === "TEXT"
        ? "text"
        : n.type === "ELLIPSE"
          ? "ellipse"
          : n.type === "RECTANGLE"
            ? "rectangle"
            : "frame";
    nodes.push({
      id,
      name: (n.name?.trim() || n.type || "Camada").slice(0, 120),
      pageId,
      type,
      parentId: key(n.parentIndex?.guid),
      x: m?.m02 ?? 0,
      y: m?.m12 ?? 0,
      rotation: m ? (Math.atan2(m.m10, m.m00) * 180) / Math.PI : 0,
      width: Math.max(n.size?.x || 1, 1),
      height: Math.max(n.size?.y || 1, 1),
      radius: n.cornerRadius,
      componentMain: n.type === "SYMBOL" ? true : undefined,
      componentSetId: parent(n)?.isStateGroup
        ? key(n.parentIndex?.guid)
        : undefined,
      variant: parent(n)?.isStateGroup ? n.name : undefined,
      ...(all.get(key(n.symbolData?.symbolID))?.type === "SYMBOL"
        ? {
            componentId: key(n.symbolData.symbolID),
            sourceId: key(n.symbolData.symbolID),
          }
        : {}),
      ...(type === "frame" && ["HORIZONTAL", "VERTICAL"].includes(n.stackMode)
        ? {
            layout: n.stackMode.toLowerCase(),
            gap: Math.max(0, n.stackSpacing ?? 0),
            padding: Math.max(0, n.stackPadding ?? 0),
          }
        : {}),
      effects: (n.effects ?? [])
        .map((e) => {
          const radius = Math.max(0, e.radius ?? 0),
            visible = e.visible !== false;
          if (
            ["BACKGROUND_BLUR", "FOREGROUND_BLUR", "LAYER_BLUR"].includes(
              e.type,
            )
          )
            return {
              type:
                e.type === "BACKGROUND_BLUR" ? "backgroundBlur" : "layerBlur",
              radius,
              visible,
            };
          if (e.type !== "DROP_SHADOW" && e.type !== "INNER_SHADOW") return;
          const c = e.color;
          return {
            type: e.type === "DROP_SHADOW" ? "dropShadow" : "innerShadow",
            blur: radius,
            x: e.offset?.x ?? 0,
            y: e.offset?.y ?? 0,
            spread: e.spread ?? 0,
            visible,
            color: c
              ? hex([c.r * 255, c.g * 255, c.b * 255, (c.a ?? 1) * 255])
              : "#00000040",
          };
        })
        .filter(Boolean),
      opacity: n.opacity,
      visible: n.visible,
      fill: solid
        ? hex([
            solid.r * 255,
            solid.g * 255,
            solid.b * 255,
            (solid.a ?? 1) * 255,
          ])
        : undefined,
      ...(type === "text"
        ? {
            text: n.textData?.characters ?? "",
            fontSize: n.fontSize ?? 16,
            fontFamily: "Inter",
          }
        : {}),
    });
    if (nodes.length > 2000) throw Error("O FIG ultrapassa 2000 camadas");
  }
  const ids = new Set(nodes.filter((n) => n.type === "frame").map((n) => n.id));
  for (const n of nodes) if (!ids.has(n.parentId)) delete n.parentId;
  if (!nodes.length) throw Error("Nenhuma camada compatível encontrada");
  return { schemaVersion: 1, name: "Figma", pages, nodes };
}
if (import.meta.main) {
  try {
    const request = JSON.parse(await Bun.stdin.text());
    const data = Uint8Array.from(Buffer.from(request.data, "base64"));
    const doc =
      request.format === "fig"
        ? figDocument(data)
        : await htmlDocument(
            new TextDecoder().decode(data),
            request.width ?? 1280,
            request.height ?? 900,
          );
    console.log(JSON.stringify(doc));
  } catch (e) {
    console.error((e as Error).message);
    process.exitCode = 1;
  }
}
