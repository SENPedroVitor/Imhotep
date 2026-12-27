import { parser } from "@lezer/javascript";
import { createStreamingJSXParser } from "../vendor/open-pencil/streaming";

const syntax = parser.configure({ dialect: "jsx", top: "SingleExpression" });
const supported = new Set([
  "x",
  "y",
  "width",
  "height",
  "name",
  "text",
  "fill",
  "radius",
  "layout",
  "responsive",
  "mobileGap",
  "mobilePadding",
  "gap",
  "padding",
  "fontFamily",
  "fontSize",
  "fontWeight",
  "color",
  "preset",
  "placeholder",
  "field",
  "inputType",
  "required",
  "label",
  "tabletGap",
  "tabletPadding",
  "tabletFontSize",
  "mobileFontSize",
  "stackAt",
]);
const tags = new Map([
  ["form", "form"],
  ["card", "article"],
  ["button", "button"],
  ["input", "input"],
  ["navigation", "nav"],
]);

export function project({
  chunks,
  commit = false,
}: {
  chunks: string[];
  commit?: boolean;
}) {
  if (
    !Array.isArray(chunks) ||
    !chunks.length ||
    chunks.length > 64 ||
    chunks.some((part) => typeof part !== "string") ||
    chunks.join("").length > 128000
  )
    throw Error("Envie de 1 a 64 trechos JSX, até 128000 caracteres");
  const stream = createStreamingJSXParser();
  let snapshot = stream.append(chunks[0]);
  for (const chunk of chunks.slice(1)) snapshot = stream.append(chunk);
  const { tree, pending } = snapshot;
  if (!tree) throw Error("Comece por <Frame ...>");
  if (commit) {
    const source = chunks.join("");
    const parsed = syntax.parse(source);
    const root = parsed.topNode;
    let invalid = false;
    parsed.iterate({
      enter(n) {
        if (n.type.isError) invalid = true;
        if (n.name === "JSXElement") {
          const open = n.node.firstChild,
            close = n.node.lastChild;
          if (open?.name === "JSXOpenTag") {
            const tag = (node: typeof open) => {
              const id = node?.firstChild?.nextSibling;
              return id ? source.slice(id.from, id.to) : null;
            };
            if (close?.name !== "JSXCloseTag" || tag(open) !== tag(close))
              invalid = true;
          }
        }
      },
    });
    if (
      invalid ||
      pending.length ||
      root.firstChild?.name !== "JSXElement" ||
      root.firstChild.nextSibling
    )
      throw Error("JSX incompleto ou não suportado");
  }
  const nodes: Record<string, unknown>[] = [];
  function visit(el: NonNullable<typeof tree>, parent?: number, depth = 0) {
    if (depth > 48 || nodes.length >= 512)
      throw Error("Limite de 512 camadas e 48 níveis");
    const { props: p, type, children, sourceStart } = el;
    if (
      !["frame", "text", "rectangle", "ellipse", "avatar"].includes(type) &&
      !tags.has(type)
    )
      throw Error("Elemento inválido: " + type);
    for (const [k, v] of Object.entries(p)) {
      if (!supported.has(k) || !["number", "string"].includes(typeof v))
        throw Error("Propriedade inválida: " + k);
    }
    if (
      p.responsive != null &&
      !["stack", "fluid"].includes(String(p.responsive))
    )
      throw Error("responsive deve ser stack ou fluid");
    if (
      p.stackAt != null &&
      (p.responsive !== "stack" ||
        !Number.isInteger(p.stackAt) ||
        Number(p.stackAt) < 240 ||
        Number(p.stackAt) > 1920)
    )
      throw Error("stackAt exige stack e largura inteira de 240 a 1920");
    if (
      p.inputType != null &&
      !["text", "email", "tel", "url", "number", "password", "search"].includes(
        String(p.inputType),
      )
    )
      throw Error("Tipo de campo inválido");
    if (p.required != null && ![0, 1].includes(Number(p.required)))
      throw Error("required deve ser 0 ou 1");
    if (type === "form" && parent != null) {
      let ancestor: number | undefined = parent;
      while (ancestor != null) {
        const n = nodes.find((n) => n.key === ancestor);
        if (n?.semanticTag === "form") throw Error("Não aninhe formulários");
        ancestor = n?.parent as number | undefined;
      }
    }
    const custom = [
      "tabletGap",
      "tabletPadding",
      "tabletFontSize",
      "mobileFontSize",
      "mobileGap",
      "mobilePadding",
    ];
    for (const key of custom)
      if (p[key] != null && (typeof p[key] !== "number" || Number(p[key]) < 0))
        throw Error(key + " deve ser positivo");
    const adaptive = p.responsive != null || custom.some((k) => p[k] != null);
    const kind = tags.has(type) ? "frame" : type;
    const content =
      children.filter((v) => typeof v === "string").join("") ||
      p.text ||
      p.placeholder;
    const name = p.name ?? type;
    const node = {
      key: sourceStart,
      parent,
      type: kind,
      name,
      autoPosition: parent == null && p.x == null && p.y == null,
      x: p.x ?? 0,
      y: p.y ?? 0,
      width: p.width ?? (parent == null ? 390 : 240),
      height: p.height ?? (parent == null ? 680 : 48),
      radius: p.radius,
      fill: p.fill,
      semanticTag: tags.get(type),
      layout: p.layout,
      gap: p.gap,
      padding: p.padding,
      fontFamily: p.fontFamily,
      fontSize: p.fontSize,
      fontWeight: p.fontWeight,
      text: kind === "text" ? (content ?? "") : undefined,
      preset: kind === "avatar" ? (p.preset ?? "cloud") : undefined,
      semantic:
        tags.has(type) || adaptive
          ? {
              component: tags.has(type)
                ? type[0].toUpperCase() + type.slice(1)
                : undefined,
              layout: adaptive
                ? {
                    responsive: true,
                    stackAt: p.stackAt,
                    tablet: {
                      gap: p.tabletGap != null ? p.tabletGap + "px" : undefined,
                      padding:
                        p.tabletPadding != null
                          ? p.tabletPadding + "px"
                          : undefined,
                      fontSize:
                        p.tabletFontSize != null
                          ? p.tabletFontSize + "px"
                          : undefined,
                    },
                    mobile: {
                      fontSize:
                        p.mobileFontSize != null
                          ? p.mobileFontSize + "px"
                          : undefined,
                      flexDirection:
                        p.responsive === "stack" ? "column" : undefined,
                      gap: p.mobileGap != null ? p.mobileGap + "px" : undefined,
                      padding:
                        p.mobilePadding != null
                          ? p.mobilePadding + "px"
                          : undefined,
                    },
                  }
                : undefined,
              slots: type === "button" ? { children: content } : {},
              props:
                type === "input"
                  ? {
                      placeholder: content,
                      name: p.field,
                      type: p.inputType,
                      required: Number(p.required) === 1,
                      "aria-label": p.label,
                    }
                  : {},
            }
          : undefined,
    };
    if (kind === "avatar") node.height = node.width;
    nodes.push(node);
    if (kind !== "text" && content) {
      if (!["button", "input"].includes(type))
        throw Error("Coloque o texto dentro de <Text>");
      nodes.push({
        key: "label" + sourceStart,
        parent: sourceStart,
        type: "text",
        name: "Rótulo",
        slotName: type === "input" ? "placeholder" : "children",
        text: content,
        x: 10,
        y: 8,
        width: Math.max(1, Number(node.width) - 20),
        height: Math.max(1, Number(node.height) - 16),
        fill: p.color ?? "#141413",
        fontSize: p.fontSize ?? 16,
      });
    }
    for (const child of children) {
      if (typeof child === "string") continue;
      if (kind !== "frame" || type === "input")
        throw Error("Somente contêineres aceitam camadas");
      visit(child, sourceStart, depth + 1);
    }
  }
  if (tree.type !== "frame") throw Error("O elemento raiz precisa ser Frame");
  visit(tree);
  if (nodes.length > 512) throw Error("Limite de camadas excedido");
  return { nodes, pending };
}
if (import.meta.main) {
  try {
    console.log(JSON.stringify(project(JSON.parse(await Bun.stdin.text()))));
  } catch (error) {
    console.error((error as Error).message);
    process.exitCode = 1;
  }
}
