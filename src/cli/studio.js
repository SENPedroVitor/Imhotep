import { readFile, writeFile } from "node:fs/promises";
import { randomUUID } from "node:crypto";
import { request } from "./client.js";
import {
  compareDocs,
  figmaDocument,
  importLibrary,
  loadDocument,
  saveDocument,
} from "../core/files.js";
import { diffImage } from "../core/compare.js";
import { plan } from "../core/studio.js";

export const commands = [
  "save",
  "open",
  "diff",
  "library",
  "studio",
  "op",
  "plan",
  "figma",
  "import",
  "scan",
  "plugin",
  "work",
  "dev",
  "review",
];
export async function run(command, key, args) {
  const [first, second, third] = args;
  if (command === "open" || command === "figma") {
    const document =
      command === "open"
        ? await loadDocument(key)
        : figmaDocument(JSON.parse(await readFile(key, "utf8")));
    const { id } = await request("/api/projects", {
      name: document.name,
      document,
    });
    return { id, name: document.name };
  }
  if (command === "diff") {
    const a = await loadDocument(key),
      b = await loadDocument(first);
    const result = compareDocs(a, b);
    if (second) {
      const { count, png } = await diffImage(a, b, third);
      await writeFile(second, png);
      result.changedPixels = count;
    }
    return result;
  }
  if (command === "scan") return (await import("../core/source.js")).scan(key);
  const path = "/api/projects/" + encodeURIComponent(key);
  const { document, revision } = await request(path);
  if (command === "work")
    return (await import("./worker.js")).work(
      path,
      { document, revision },
      first,
      second,
    );
  if (command === "save") return saveDocument(document, first);
  if (command === "studio") return { revision, ...document.studio };
  if (command === "review")
    return request(path + "/compare?from=" + encodeURIComponent(first));
  if (command === "dev") {
    const node = document.nodes.find((n) => n.id === first);
    if (!node) throw new Error("Selecione um nó");
    return {
      node,
      connection: document.studio?.links?.find(
        (l) => l.id === node.id || l.id === node.componentId,
      ),
      tokens: document.tokens.filter((t) =>
        Object.values(node.tokenBindings || {}).includes(t.id),
      ),
    };
  }
  let operations;
  if (command === "plugin") {
    const { pathToFileURL } = await import("node:url");
    const plugin = await import(pathToFileURL(first).href);
    operations = await plugin.default(
      structuredClone(document),
      second ? JSON.parse(second) : {},
    );
    if (!Array.isArray(operations) || !operations.length)
      throw Error("O plugin deve retornar operações");
  }
  if (command === "library")
    operations = importLibrary(await loadDocument(first), document);
  if (command === "op") {
    const op = JSON.parse(first);
    operations = Array.isArray(op) ? op : [op];
  }
  if (command === "plan")
    operations = plan(first, args.slice(1).join(" "), randomUUID());
  if (command === "import")
    operations = await (
      await import("../core/source.js")
    ).importSource(first, document, second, third);
  const result = await request(path + "/operations", {
    baseRevision: revision,
    author: process.env.IMHOTEP_AUTHOR || "cli",
    operationId: randomUUID(),
    operations,
  });
  return {
    revision: result.revision,
    ids: operations.map((o) => o.node?.id || o.id).filter(Boolean),
  };
}
