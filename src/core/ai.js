// Ferramentas de alto nível para agentes: o Imhotep é operado só por IA
// (MCP/CLI), então estas funções traduzem intenção de design em operações
// do documento e devolvem contexto compacto para o agente decidir.
import { layoutDocument } from "../../public/renderer.js";
import { randomUUID } from "node:crypto";

const uid = (kind, i) =>
  `ai-${kind}-${i}-${randomUUID().replaceAll("-", "").slice(0, 8)}`;

function hexToRgb(hex) {
  if (typeof hex !== "string") return null;
  const m = hex.match(/^#([0-9a-f]{3}|[0-9a-f]{6}|[0-9a-f]{8})$/i);
  if (!m) return null;
  let h = m[1];
  if (h.length === 3) h = [...h].map((c) => c + c).join("");
  return [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16) / 255);
}

function luminance([r, g, b]) {
  const f = (c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
  return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b);
}

export function contrastRatio(fg, bg) {
  const a = hexToRgb(fg);
  const b = hexToRgb(bg);
  if (!a || !b) return null;
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

export function describeDocument(doc) {
  const nodes = doc.nodes || [];
  const byId = new Map(nodes.map((n) => [n.id, n]));
  const counts = {};
  for (const n of nodes) counts[n.type] = (counts[n.type] || 0) + 1;
  const frames = nodes
    .filter((n) => n.type === "frame" && !n.parentId)
    .map((f) => ({
      id: f.id,
      name: f.name,
      x: f.x,
      y: f.y,
      width: f.width,
      height: f.height,
      fill: f.fill,
      descendants: nodes.filter((n) => {
        let p = n.parentId;
        while (p) {
          if (p === f.id) return true;
          p = byId.get(p)?.parentId;
        }
        return false;
      }).length,
    }));
  return {
    name: doc.name,
    pages: (doc.pages || []).map((p) => ({ id: p.id, name: p.name })),
    nodeCounts: counts,
    frames,
    texts: nodes
      .filter((n) => n.type === "text")
      .map((n) => ({
        id: n.id,
        name: n.name,
        text: n.text,
        fontSize: n.fontSize,
        fill: n.fill,
        parentId: n.parentId,
      })),
    tokens: doc.tokens || [],
    interactions: (doc.interactions || []).length,
    animations: (doc.animations || []).length,
  };
}

const GENERIC =
  /^(frame|rectangle|ellipse|text|group|retângulo|elipse|texto)\s*\d*$/i;

export function lintDesign(doc) {
  doc = layoutDocument(doc);
  const nodes = doc.nodes || [];
  const byId = new Map(nodes.map((n) => [n.id, n]));
  const issues = [];
  const add = (severity, node, message) =>
    issues.push({ severity, nodeId: node.id, name: node.name, message });

  const ancestorFill = (node) => {
    let p = node.parentId ? byId.get(node.parentId) : null;
    while (p) {
      if (p.fill && p.fill !== "none") return p.fill;
      p = p.parentId ? byId.get(p.parentId) : null;
    }
    return "#FFFFFF";
  };

  for (const n of nodes) {
    if (GENERIC.test((n.name || "").trim()))
      add("info", n, "Nome genérico; nomeie pelo papel no layout.");
    const parent = n.parentId ? byId.get(n.parentId) : null;
    if (
      parent &&
      (n.x < 0 ||
        n.y < 0 ||
        n.x + n.width > parent.width + 0.5 ||
        n.y + n.height > parent.height + 0.5)
    )
      add("warn", n, `Fora dos limites do pai "${parent.name}".`);
    if (n.type === "text") {
      if (!n.text?.trim()) add("warn", n, "Texto vazio.");
      if (n.fontSize && n.fontSize < 10)
        add("warn", n, `Fonte de ${n.fontSize}px, abaixo de 10px legível.`);
      const ratio = contrastRatio(n.fill || "#000000", ancestorFill(n));
      const large =
        (n.fontSize || 16) >= 24 ||
        ((n.fontSize || 16) >= 18.66 && (n.fontWeight || 400) >= 700);
      const minimum = large ? 3 : 4.5;
      if (ratio !== null && ratio < minimum)
        add(
          "error",
          n,
          `Contraste ${ratio.toFixed(2)}:1 abaixo do mínimo WCAG ${minimum}:1.`,
        );
    }
    const looksButton =
      n.type !== "text" &&
      (n.semanticTag === "button" || /button|bot[aã]o/i.test(n.name || ""));
    if (looksButton && n.height < 40)
      add("warn", n, `Alvo de toque de ${n.height}px de altura; use 40px+.`);
  }

  // Sobreposição entre irmãos de texto (frames sobrepostos costumam ser intencionais).
  const siblings = new Map();
  for (const n of nodes.filter((n) => n.type === "text")) {
    const key = n.parentId || "root";
    siblings.set(key, [...(siblings.get(key) || []), n]);
  }
  for (const group of siblings.values())
    for (let i = 0; i < group.length; i++)
      for (let j = i + 1; j < group.length; j++) {
        const a = group[i];
        const b = group[j];
        const overlap =
          a.x < b.x + b.width &&
          b.x < a.x + a.width &&
          a.y < b.y + b.height &&
          b.y < a.y + a.height;
        if (overlap) add("warn", a, `Texto sobreposto a "${b.name}".`);
      }

  return {
    ok: !issues.some((i) => i.severity === "error"),
    counts: {
      error: issues.filter((i) => i.severity === "error").length,
      warn: issues.filter((i) => i.severity === "warn").length,
      info: issues.filter((i) => i.severity === "info").length,
    },
    issues,
  };
}

const textWidth = (text, fontSize) =>
  Math.ceil(String(text).length * fontSize * 0.52);
const linesFor = (text, fontSize, width) =>
  Math.max(1, Math.ceil(textWidth(text, fontSize) / Math.max(width, 1)));

// spec: {name, width, height, background, padding, gap, elements:[{kind, text, height, fill, color, fontSize}]}
// kinds: heading | text | button | input | card | image | divider | spacer
export function buildScreen(spec, doc, depth = 0) {
  if (depth > 20) throw Error("Limite de aninhamento excedido");
  if (!spec || typeof spec !== "object") throw new Error("Spec inválida");
  const tokens = [...(doc?.tokens || [])];
  for (const token of spec.tokens ?? []) {
    const previous = tokens.find((t) => t.id === token.id);
    if (
      previous &&
      (previous.type !== token.type || previous.value !== token.value)
    )
      throw new Error("Token já existente com outro valor: " + token.id);
    if (!previous) tokens.push(token);
  }
  function resolve(value, type, bindings, key) {
    if (typeof value !== "string" || !value.startsWith("$")) return value;
    const token = tokens.find((t) => t.id === value.slice(1));
    if (!token || token.type !== type)
      throw new Error("Token ausente ou incompatível: " + value);
    bindings[key] = token.id;
    return token.value;
  }
  const frameBindings = {};
  const elements = spec.elements;
  if (!Array.isArray(elements) || !elements.length)
    throw new Error("Spec precisa de elements[] não vazio");
  const width = spec.width ?? 390;
  const height = spec.height ?? 844;
  const padding =
    resolve(spec.padding, "number", frameBindings, "padding") ?? 24;
  const gap = resolve(spec.gap, "number", frameBindings, "gap") ?? 16;
  const auto = !!(frameBindings.padding || frameBindings.gap);
  if (auto && elements.some((el) => el.kind === "spacer"))
    throw new Error("Use gap e padding sem spacer no layout automático");
  const contentW = width - padding * 2;
  const roots = (doc?.nodes || []).filter((n) => !n.parentId);
  const x = roots.length
    ? Math.max(...roots.map((n) => n.x + n.width)) + 80
    : 0;
  const frameId = uid("screen", 0);
  const operations = [
    {
      type: "create_node",
      node: {
        id: frameId,
        type: "frame",
        name: spec.name || "Tela",
        x,
        y: 0,
        width,
        height,
        fill:
          resolve(spec.background, "color", frameBindings, "fill") || "#FFFFFF",
        tokenBindings: frameBindings,
        ...(auto ? { layout: "vertical", gap, padding } : {}),
        radius: spec.radius ?? 0,
        clip: true,
      },
    },
  ];
  if (tokens.length > (doc?.tokens?.length ?? 0))
    operations.unshift({
      type: "set_project_data",
      field: "tokens",
      value: tokens,
    });
  let cursor = padding;
  const push = (node) =>
    operations.push({
      type: "create_node",
      node: {
        parentId: frameId,
        ...(auto
          ? { constraints: { horizontal: "stretch", vertical: "top" } }
          : {}),
        ...node,
      },
    });
  const textNode = (
    i,
    name,
    text,
    y,
    fontSize,
    color,
    weight,
    w = contentW,
  ) => ({
    id: uid("text", i),
    type: "text",
    name,
    x: padding,
    y,
    width: w,
    height: Math.ceil(fontSize * 1.3 * linesFor(text, fontSize, w)),
    fill: color,
    text: String(text ?? ""),
    fontSize,
    fontFamily: "Inter",
    fontWeight: weight,
  });

  elements.forEach((el, i) => {
    if (el.componentId) {
      const source = doc.nodes.find(
        (n) => n.componentMain && n.id === el.componentId,
      );
      if (!source) throw new Error("Componente inexistente: " + el.componentId);
      operations.push({
        type: "instantiate_component",
        id: uid("instance", i),
        componentId: source.id,
        parentId: frameId,
        x: padding,
        y: cursor,
      });
      cursor += source.height + gap;
      return;
    }
    const kind = el.kind || "text";
    const box = {},
      labelBindings = {};
    el = {
      ...el,
      fill: resolve(el.fill, "color", box, "fill"),
      color: resolve(el.color, "color", labelBindings, "fill"),
      fontSize: resolve(el.fontSize, "number", labelBindings, "fontSize"),
    };
    const children = el.children ?? el.elements;
    if (children != null) {
      const layout = el.layout ?? (kind === "row" ? "horizontal" : "vertical");
      if (
        !["horizontal", "vertical", "grid"].includes(layout) ||
        !Array.isArray(children) ||
        !children.length
      )
        throw Error("Layout aninhado inválido");
      const bindings = {};
      const pad = resolve(el.padding, "number", bindings, "padding") ?? 0;
      const spacing = resolve(el.gap, "number", bindings, "gap") ?? 8;
      const inner = contentW - 2 * pad;
      const column =
        layout === "horizontal"
          ? (inner - spacing * (children.length - 1)) / children.length
          : inner;
      if (column <= 0) throw Error("Largura insuficiente para as colunas");
      const nested = buildScreen(
        {
          name: el.name || kind,
          width: column + 2 * pad,
          padding: pad,
          gap: spacing,
          background: el.fill,
          elements: children,
        },
        { tokens, nodes: doc?.nodes || [] },
        depth + 1,
      );
      const [root, ...rest] = nested.operations;
      const sizes = rest.flatMap((op) =>
        op.node?.parentId === nested.frameId
          ? [op.node.height]
          : op.type === "instantiate_component" &&
              op.parentId === nested.frameId
            ? [doc.nodes.find((n) => n.id === op.componentId).height]
            : [],
      );
      const height =
        el.height ??
        (layout === "horizontal"
          ? Math.max(1, ...sizes) + 2 * pad
          : nested.contentHeight);
      push({
        ...root.node,
        x: padding,
        y: cursor,
        width: contentW,
        height,
        layout,
        padding: pad,
        gap: spacing,
        fill: el.fill,
        tokenBindings: { ...bindings, ...box },
      });
      operations.push(...rest);
      cursor += height + gap;
      return;
    }
    if (kind === "spacer") {
      cursor += el.height ?? gap;
      return;
    }
    if (kind === "heading" || kind === "text") {
      const fontSize = el.fontSize ?? (kind === "heading" ? 28 : 16);
      const node = textNode(
        i,
        el.name ||
          String(el.text ?? kind).slice(0, 40) ||
          (kind === "heading" ? "Título" : "Texto"),
        el.text,
        cursor,
        fontSize,
        el.color || (kind === "heading" ? "#111827" : "#4B5563"),
        kind === "heading" ? 700 : 400,
      );
      node.tokenBindings = labelBindings;
      push(node);
      cursor += node.height + gap;
      return;
    }
    if (kind === "divider") {
      push({
        id: uid("divider", i),
        tokenBindings: box,
        type: "rectangle",
        name: el.name || "Divisor",
        x: padding,
        y: cursor,
        width: contentW,
        height: 1,
        fill: el.fill || "#E5E7EB",
      });
      cursor += 1 + gap;
      return;
    }
    if (kind === "image") {
      const h = el.height ?? 200;
      push({
        id: uid("image", i),
        tokenBindings: box,
        type: "rectangle",
        name: el.name || "Imagem",
        x: padding,
        y: cursor,
        width: contentW,
        height: h,
        fill: el.fill || "#E5E7EB",
        radius: el.radius ?? 16,
      });
      cursor += h + gap;
      return;
    }
    if (kind === "button" || kind === "input" || kind === "card") {
      const isCard = kind === "card";
      const h = el.height ?? (isCard ? 120 : 52);
      const boxId = uid(kind, i);
      push({
        id: boxId,
        tokenBindings: box,
        type: "frame",
        name:
          el.name || { button: "Botão", input: "Campo", card: "Card" }[kind],
        x: padding,
        y: cursor,
        width: contentW,
        height: h,
        fill:
          el.fill ||
          (kind === "button" ? "#2563EB" : isCard ? "#F9FAFB" : "#FFFFFF"),
        stroke: kind === "input" ? "#D1D5DB" : undefined,
        strokeWidth: kind === "input" ? 1 : undefined,
        radius: el.radius ?? (isCard ? 16 : 12),
        semanticTag: kind === "button" ? "button" : undefined,
      });
      const [title, ...rest] = String(el.text ?? "").split("\n");
      const fontSize = el.fontSize ?? 16;
      const label = textNode(
        i,
        `${el.name || kind} label`,
        title,
        isCard ? cursor + 16 : cursor + Math.round((h - fontSize * 1.3) / 2),
        fontSize,
        el.color ||
          (kind === "button"
            ? "#FFFFFF"
            : kind === "input"
              ? "#6B7280"
              : "#111827"),
        kind === "button" || isCard ? 600 : 400,
        contentW - 32,
      );
      label.tokenBindings = labelBindings;
      label.parentId = boxId;
      label.x =
        isCard || kind === "input"
          ? 16
          : Math.max(
              16,
              Math.round((contentW - textWidth(title, fontSize)) / 2),
            );
      if (kind === "button")
        label.width = Math.min(contentW - 32, textWidth(title, fontSize));
      label.y -= cursor;
      operations.push({ type: "create_node", node: label });
      if (isCard && rest.length) {
        const body = textNode(
          i + 1000,
          "Card texto",
          rest.join("\n"),
          16 + fontSize * 1.3 + 6,
          14,
          "#4B5563",
          400,
          contentW - 32,
        );
        body.parentId = boxId;
        body.x = 16;
        operations.push({ type: "create_node", node: body });
      }
      if (el.component)
        operations.push({
          type: "create_component",
          id: boxId,
          variant: el.variant,
        });
      cursor += h + gap;
      return;
    }
    throw new Error(`Kind de elemento não suportado: ${kind}`);
  });

  return { frameId, operations, contentHeight: cursor - gap + padding };
}
