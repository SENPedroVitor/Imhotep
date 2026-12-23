import { readFile, writeFile, rename, mkdir, rm } from "node:fs/promises";
import { dirname } from "node:path";
import { validateDocument, assert, id } from "./document.js";
import { changedIds } from "./agents.js";

export function encode(document) {
  const doc = validateDocument(structuredClone(document));
  return (
    JSON.stringify(
      { format: "imhotep", version: 1, document: doc },
      (_, v) =>
        v && typeof v === "object" && !Array.isArray(v)
          ? Object.fromEntries(
              Object.keys(v)
                .sort()
                .map((k) => [k, v[k]]),
            )
          : v,
      2,
    ) + "\n"
  );
}
export function decode(data) {
  const f = JSON.parse(data);
  assert(
    f?.format === "imhotep" && f.version === 1,
    "Formato .imhotep inválido",
  );
  return validateDocument(f.document);
}
export async function saveDocument(document, file) {
  assert(file?.endsWith(".imhotep"), "Use a extensão .imhotep");
  await mkdir(dirname(file), { recursive: true });
  const tmp = file + "." + id() + ".tmp";
  try {
    await writeFile(tmp, encode(document), { flag: "wx" });
    await rename(tmp, file);
  } finally {
    await rm(tmp, { force: true });
  }
  return { file };
}
export async function loadDocument(file) {
  return decode(await readFile(file, "utf8"));
}
export function compareDocs(a, b) {
  a = decode(encode(a));
  b = decode(encode(b));
  const result = { added: [], removed: [], changed: [], fields: [] };
  for (const key of changedIds(a, b)) {
    if (key.startsWith("project:")) {
      result.fields.push(key.slice(8));
      continue;
    }
    const x = a.nodes.find((n) => n.id === key),
      y = b.nodes.find((n) => n.id === key);
    if (!x) result.added.push(key);
    else if (!y) result.removed.push(key);
    else
      result.changed.push({
        id: key,
        properties: [...new Set([...Object.keys(x), ...Object.keys(y)])].filter(
          (k) => JSON.stringify(x[k]) !== JSON.stringify(y[k]),
        ),
      });
  }
  result.orderChanged =
    a.nodes.map((n) => n.id).join(",") !== b.nodes.map((n) => n.id).join(",");
  return result;
}
export function importLibrary(source, target) {
  const nodes = source.nodes.filter((n) => n.componentMain);
  assert(nodes.length, "Biblioteca sem componentes");
  const ids = new Set(nodes.map((n) => n.id));
  for (let i = 0; i < source.nodes.length; i++) {
    const size = ids.size;
    for (const n of source.nodes) if (ids.has(n.parentId)) ids.add(n.id);
    if (size === ids.size) break;
  }
  const map = new Map([...ids].map((old) => [old, id()]));
  const sets = new Map();
  for (const n of nodes)
    if (n.componentSetId && !sets.has(n.componentSetId))
      sets.set(n.componentSetId, map.get(n.componentSetId) || id());
  const tokens = [...target.tokens];
  for (const t of source.tokens) {
    const old = tokens.find((o) => o.id === t.id);
    assert(!old || old.type === t.type, "Token incompatível: " + t.id);
    if (!old) tokens.push(t);
  }
  const ops = [{ type: "set_project_data", field: "tokens", value: tokens }];
  let x = Math.max(0, ...target.nodes.map((n) => n.x + n.width)) + 60;
  const left = source.nodes.filter((n) => ids.has(n.id));
  while (left.length) {
    const i = left.findIndex((n) => !left.some((p) => p.id === n.parentId));
    assert(i >= 0, "Ciclo inválido");
    const [n] = left.splice(i, 1);
    const node = { ...n, id: map.get(n.id), pageId: target.pages[0].id };
    for (const k of ["parentId", "componentId", "sourceId", "componentSetId"]) {
      if (map.has(n[k])) node[k] = map.get(n[k]);
      else delete node[k];
    }
    if (sets.has(n.componentSetId))
      node.componentSetId = sets.get(n.componentSetId);
    if (!node.parentId) {
      node.x = x;
      node.y = 0;
      x += node.width + 60;
    }
    ops.push({ type: "create_node", node });
  }
  return ops;
}
export function figmaDocument(file) {
  const root = file.document || file;
  const doc = {
    schemaVersion: 1,
    name: file.name || "Figma",
    pages: [],
    nodes: [],
  };
  const pages = root.type === "DOCUMENT" ? root.children : [root];
  for (const p of pages) {
    const pageId = id();
    doc.pages.push({ name: p.name || "Página", id: pageId });
    const roots = p.type === "CANVAS" ? p.children : [p];
    const origin = roots.find((n) => n.absoluteBoundingBox)
      ?.absoluteBoundingBox || { x: 0, y: 0 };
    function visit(n, parentId, parent) {
      const box = n.absoluteBoundingBox;
      if (n.visible === false || !box || box.width <= 0 || box.height <= 0)
        return;
      const paint = n.fills?.find(
        (f) => f.visible !== false && f.type === "SOLID",
      );
      const fill = paint
        ? "#" +
          [paint.color.r, paint.color.g, paint.color.b, paint.opacity ?? 1]
            .map((c) =>
              Math.round(c * 255)
                .toString(16)
                .padStart(2, "0"),
            )
            .join("")
        : "none";
      const type =
        !parentId || n.children
          ? "frame"
          : n.type === "TEXT"
            ? "text"
            : n.type === "ELLIPSE"
              ? "ellipse"
              : "rectangle";
      const node = {
        id: id(),
        name: n.name || type,
        pageId,
        type,
        x: box.x - parent.x,
        y: box.y - parent.y,
        width: box.width,
        height: box.height,
        fill,
        radius: n.cornerRadius || 0,
        ...(parentId ? { parentId } : {}),
      };
      if (type === "text")
        Object.assign(node, {
          text: n.characters || "",
          fontFamily: "Inter",
          fontSize: n.style?.fontSize || 16,
        });
      if (n.type === "COMPONENT")
        Object.assign(node, { componentMain: true, componentId: node.id });
      doc.nodes.push(node);
      for (const c of n.children || []) visit(c, node.id, box);
    }
    for (const n of roots) visit(n, null, origin);
  }
  assert(doc.nodes.length, "JSON sem frames com absoluteBoundingBox");
  return validateDocument(doc);
}
