import { readFile, readdir } from "node:fs/promises";
import { resolve, relative, extname, join } from "node:path";
import { parse } from "@babel/parser";
import { assert, id, applyOperations } from "./document.js";
import { escapeXml } from "../../public/renderer.js";
import { BrowserTab } from "../../scripts/browser.mjs";

function ast(source) {
  return parse(source, { sourceType: "module", plugins: ["jsx", "typescript"] })
    .program.body;
}
export async function scan(folder) {
  const root = resolve(folder),
    components = [];
  async function walk(dir) {
    for (const entry of await readdir(dir, { withFileTypes: true })) {
      if (
        entry.name.startsWith(".") ||
        ["node_modules", "target", "build", "dist"].includes(entry.name)
      )
        continue;
      const file = join(dir, entry.name);
      if (entry.isDirectory()) await walk(file);
      else if (entry.isFile() && /\.[jt]sx?$/.test(entry.name)) {
        const path = relative(root, file).replaceAll("\\", "/");
        const add = (name, def = false) => {
          if (/^[A-Z]/.test(name || ""))
            components.push({
              name,
              default: def,
              from: "./" + path.replace(/\.[jt]sx?$/, ""),
            });
        };
        for (const n of ast(await readFile(file, "utf8"))) {
          if (
            !["ExportDefaultDeclaration", "ExportNamedDeclaration"].includes(
              n.type,
            )
          )
            continue;
          const d = n.declaration;
          add(d?.id?.name || d?.name, n.type === "ExportDefaultDeclaration");
          for (const v of d?.declarations || []) add(v.id.name);
          for (const v of n.specifiers || []) add(v.exported.name);
        }
      }
    }
  }
  await walk(root);
  return components;
}
function literal(node) {
  if (!node) return "";
  if (["BooleanLiteral", "NumericLiteral", "StringLiteral"].includes(node.type))
    return node.value;
  if (node.type === "ObjectExpression")
    return Object.fromEntries(
      node.properties
        .filter((p) => p.type === "ObjectProperty" && !p.computed)
        .map((p) => [p.key.name || p.key.value, literal(p.value)]),
    );
  return "";
}
export function staticJsx(source) {
  const program = ast(source);
  const output = (d) => {
    if (d?.type === "VariableDeclaration")
      return output(d.declarations[0]?.init);
    if (d?.type === "JSXElement" || d?.type === "JSXFragment") return d;
    if (d?.body?.type === "BlockStatement")
      return d.body.body.find((n) => n.type === "ReturnStatement")?.argument;
    return d?.body;
  };
  const root = program
    .slice()
    .sort(
      (a, b) =>
        Number(b.type === "ExportDefaultDeclaration") -
        Number(a.type === "ExportDefaultDeclaration"),
    )
    .map((n) => output(n.declaration || n))
    .find((n) => n?.type?.startsWith("JSX"));
  assert(root, "Nenhuma árvore JSX estática");
  function render(n) {
    if (n.type === "JSXText") return escapeXml(n.value);
    if (n.type === "JSXExpressionContainer")
      return escapeXml(literal(n.expression));
    if (n.type === "JSXFragment") return n.children.map(render).join("");
    if (n.type !== "JSXElement") return "";
    const name = n.openingElement.name.name || "div";
    const tag =
      /^(div|main|article|section|header|footer|nav|button|span|p|h[1-6]|ul|li|label|strong|style)$/.test(
        name,
      )
        ? name
        : "div";
    const attrs = [];
    for (const a of n.openingElement.attributes) {
      const key = a.name?.name;
      if (!["id", "className", "style", "data-node-id"].includes(key)) continue;
      let val = literal(a.value?.expression || a.value);
      if (key === "style" && typeof val === "object")
        val = Object.entries(val)
          .map(
            ([k, v]) =>
              k.replace(/[A-Z]/g, (m) => "-" + m.toLowerCase()) +
              ":" +
              v +
              (typeof v === "number" &&
              ![
                "opacity",
                "fontWeight",
                "zIndex",
                "lineHeight",
                "flex",
                "flexGrow",
                "flexShrink",
              ].includes(k)
                ? "px"
                : ""),
          )
          .join(";");
      attrs.push(
        (key === "className" ? "class" : key) + '="' + escapeXml(val) + '"',
      );
    }
    return (
      "<" +
      tag +
      ' data-component="' +
      escapeXml(name) +
      '" ' +
      attrs.join(" ") +
      ">" +
      n.children.map(render).join("") +
      "</" +
      tag +
      ">"
    );
  }
  return render(root);
}
// Runs in a Chromium page. Only measured geometry, paint and visible text leave the DOM.
function measure({ selector, x, y }) {
  const el = selector
    ? document.querySelector(selector)
    : x != null
      ? document.elementFromPoint(x, y)
      : document.body;
  if (!el) throw Error("Elemento não encontrado");
  const items = [];
  const ctx = document.createElement("canvas").getContext("2d");
  function color(css) {
    ctx.clearRect(0, 0, 1, 1);
    ctx.fillStyle = css;
    ctx.fillRect(0, 0, 1, 1);
    const rgba = Array.from(ctx.getImageData(0, 0, 1, 1).data);
    return rgba[3]
      ? "#" + rgba.map((v) => v.toString(16).padStart(2, "0")).join("")
      : "none";
  }
  function visit(e, parent, origin) {
    if (e.matches("script,style,link,meta,noscript,iframe,template,[hidden]"))
      return;
    const rect = e.getBoundingClientRect(),
      style = getComputedStyle(e);
    if (
      style.visibility !== "visible" ||
      style.display === "none" ||
      !rect.width ||
      !rect.height
    )
      return;
    const tag = e.localName,
      idx = items.length;
    const node = {
      parent,
      type: "frame",
      name: (e.getAttribute("data-component") || e.id || tag).slice(0, 120),
      x: rect.left - (origin?.left ?? rect.left),
      y: rect.top - (origin?.top ?? rect.top),
      width: rect.width,
      height: rect.height,
      radius: parseFloat(style.borderTopLeftRadius) || 0,
      fill: color(style.backgroundColor),
      opacity: Number(style.opacity),
      clip: style.overflow === "hidden",
    };
    if (parseFloat(style.borderTopWidth)) {
      node.stroke = color(style.borderTopColor);
      node.strokeWidth = parseFloat(style.borderTopWidth);
    }
    if (
      [
        "button",
        "main",
        "div",
        "article",
        "section",
        "h1",
        "h2",
        "h3",
        "nav",
        "header",
        "footer",
        "span",
        "p",
      ].includes(tag)
    )
      node.semanticTag = tag;
    items.push(node);
    if (items.length > 195)
      throw Error("Escolha uma seção menor (até 195 camadas)");
    for (const child of e.childNodes) {
      if (child.nodeType === 1) visit(child, idx, rect);
      if (
        child.nodeType !== 3 ||
        !child.textContent.trim() ||
        ["textarea", "option"].includes(tag) ||
        e.isContentEditable
      )
        continue;
      const range = document.createRange();
      range.selectNodeContents(child);
      const b = range.getBoundingClientRect();
      if (!b.width || !b.height) continue;
      const text = child.textContent
        .trim()
        .replace(/\s+/g, " ")
        .slice(0, 10000);
      items.push({
        type: "text",
        parent: idx,
        x: b.left - rect.left,
        y: b.top - rect.top,
        width: Math.ceil(b.width),
        height: b.height,
        name: text.slice(0, 48),
        text,
        fontFamily: "Inter",
        fontWeight: Math.min(
          700,
          Math.max(400, Math.round(Number(style.fontWeight) / 100) * 100),
        ),
        fontSize: parseFloat(style.fontSize),
        fill: color(style.color),
      });
    }
  }
  visit(el, null);
  return items;
}
export async function capture(page, doc, options = {}) {
  const items = await page.evaluate(measure, options);
  assert(
    items.length && items.length <= 200,
    "Capture de 1 a 200 camadas visíveis",
  );
  const ids = items.map(() => id());
  const operations = items.map(({ parent, ...n }, i) => {
    const node = {
      ...n,
      id: ids[i],
      pageId: options.pageId || doc.pages[0].id,
    };
    if (i === 0) {
      node.x =
        Math.max(
          0,
          ...doc.nodes.filter((n) => !n.parentId).map((n) => n.x + n.width),
        ) + 64;
      node.y = 0;
    } else node.parentId = ids[parent];
    return { type: "create_node", node };
  });
  applyOperations(doc, operations);
  return operations;
}
export async function importSource(file, document, selector, width = 1280) {
  const source = await readFile(file, "utf8");
  const html = [".jsx", ".tsx"].includes(extname(file))
    ? staticJsx(source)
    : source;
  const tab = new BrowserTab();
  try {
    await tab.handle({ cmd: "refresh", w: Number(width), h: 900 });
    await tab.page.route("**/*", (route) => route.abort());
    await tab.page.setContent(
      "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none';style-src 'unsafe-inline';font-src data:;img-src data:\"><style>body{margin:0}</style>" +
        html,
    );
    return await capture(tab.page, document, {
      selector: selector || undefined,
    });
  } finally {
    await tab.close();
  }
}
