import { send } from "./worker-output";
import { parser } from "@lezer/javascript";
import { readdir, readFile, stat, realpath } from "node:fs/promises";
import { relative, join } from "node:path";
const { directory } = await Bun.stdin.json();
const root = await realpath(directory);
const components = [],
  variables = [],
  warnings = [];
const jsx = parser.configure({ dialect: "jsx ts" });
let files = 0,
  bytes = 0;
async function walk(dir: string, depth = 0) {
  if (depth > 12) return;
  for (const item of (await readdir(dir, { withFileTypes: true })).sort(
    (a, b) => a.name.localeCompare(b.name),
  )) {
    if (
      item.name.startsWith(".") ||
      [
        "node_modules",
        "dist",
        "build",
        "out",
        "target",
        "coverage",
        "vendor",
      ].includes(item.name) ||
      item.isSymbolicLink()
    )
      continue;
    const path = join(dir, item.name);
    if (item.isDirectory()) {
      await walk(path, depth + 1);
      continue;
    }
    if (!item.isFile() || !/[.](css|tsx|jsx)$/.test(path)) continue;
    if (++files > 1500 || (bytes += (await stat(path)).size) > 24000000)
      throw Error("Selecione uma pasta menor (até 1500 arquivos e 24 MB)");
    const file = relative(root, path),
      src = await readFile(path, "utf8");
    if (file.endsWith(".css")) {
      for (const [, key, value] of src
        .replace(/\/\*[\s\S]*?\*\//g, "")
        .matchAll(/(--[\w-]+)\s*:\s*([^;{}]{1,180})[;}]/g)) {
        const v = value.trim();
        if (!v.includes("url(")) variables.push({ file, key, value: v });
      }
      continue;
    }
    const tree = jsx.parse(src);
    let invalid = false;
    tree.iterate({
      enter(n) {
        if (n.type.isError) {
          invalid = true;
          return;
        }
        if (!["JSXOpenTag", "JSXSelfClosingTag"].includes(n.name)) return;
        const name = n.node.getChild("JSXIdentifier");
        if (!name) return;
        const tag = src.slice(name.from, name.to);
        const info: any = { file, tag };
        for (const a of n.node.getChildren("JSXAttribute")) {
          const k = a.getChild("JSXIdentifier"),
            v = a.getChild("JSXAttributeValue");
          if (!k || !v) continue;
          const key = src.slice(k.from, k.to);
          if (["variant", "data-imhotep-id", "className", "size"].includes(key))
            info[key] = src.slice(v.from + 1, v.to - 1).slice(0, 300);
        }
        if (/^[A-Z]/.test(tag) || info.className) components.push(info);
      },
    });
    if (invalid) warnings.push(file);
  }
}
await walk(root);
await send({
  files,
  components: components.slice(0, 4000),
  variables: variables.slice(0, 2000),
  warnings,
  truncated: components.length > 4000 || variables.length > 2000,
});
