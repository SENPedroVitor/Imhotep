// Ferramentas de alto nível para agentes: o Imhotep é operado só por IA
// (MCP/CLI), então estas funções traduzem intenção de design em operações
// do documento e devolvem contexto compacto para o agente decidir.
import { layoutDocument } from "../../public/renderer.js";
import { randomUUID } from "node:crypto";

const uid = (kind, i) =>
  `ai-${kind}-${i}-${randomUUID().replaceAll("-", "").slice(0, 8)}`;

function solidHex(hex) {
  if (typeof hex !== "string") return null;
  const m = hex.match(/^#([0-9a-f]{3,4}|[0-9a-f]{6}|[0-9a-f]{8})$/i);
  if (!m) return null;
  let h = m[1].toLowerCase();
  if (h.length <= 4) h = [...h].map((c) => c + c).join("");
  if (h.length === 8 && h.slice(6) !== "ff") return null;
  return "#" + h.slice(0, 6);
}

function hexToRgb(hex) {
  const h = solidHex(hex);
  return h ? [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255) : null;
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

// Match sceneMarkup's recursive paint order, not the flat node array.
// Only certify contrast against a provably uniform, opaque background.
// Mixed/partial layers, alpha, transforms and images need visual review.
function paintScopes(nodes) {
  const children = new Map();
  for (const n of nodes) {
    const key = n.parentId ?? null;
    if (!children.has(key)) children.set(key, []);
    children.get(key).push(n);
  }
  const scopes = new Map(),
    entries = new Map();
  function walk(n, parent, scope, root) {
    const [a, b, c, d, e, f] = parent?.matrix ?? [1, 0, 0, 1, 0, 0];
    const t = ((n.rotation ?? 0) * Math.PI) / 180;
    const ct = Math.cos(t),
      st = Math.sin(t);
    const tx = n.x + n.width / 2 - (ct * n.width) / 2 + (st * n.height) / 2;
    const ty = n.y + n.height / 2 - (st * n.width) / 2 - (ct * n.height) / 2;
    const matrix = [
      a * ct + c * st,
      b * ct + d * st,
      -a * st + c * ct,
      -b * st + d * ct,
      a * tx + c * ty + e,
      b * tx + d * ty + f,
    ];
    const points = [
      [0, 0],
      [n.width, 0],
      [0, n.height],
      [n.width, n.height],
    ].map(([x, y]) => [
      matrix[0] * x + matrix[2] * y + matrix[4],
      matrix[1] * x + matrix[3] * y + matrix[5],
    ]);
    const box = {
      x1: Math.min(...points.map((p) => p[0])),
      y1: Math.min(...points.map((p) => p[1])),
      x2: Math.max(...points.map((p) => p[0])),
      y2: Math.max(...points.map((p) => p[1])),
    };
    const axis = (!parent || parent.axis) && (n.rotation ?? 0) % 360 === 0;
    const opacity = (parent?.opacity ?? 1) * (n.opacity ?? 1);
    const entry = {
      n,
      matrix,
      box,
      axis,
      opacity,
      clips: [...(parent?.clips ?? []), ...(parent?.n.clip ? [parent] : [])],
      scope,
      root: root ?? null,
    };
    if (!parent && n.type === "frame") entry.root = entry;
    entries.set(n.id, entry);
    if (!scopes.has(scope)) scopes.set(scope, []);
    const list = scopes.get(scope);
    entry.index = list.length;
    list.push(entry);
    for (const child of children.get(n.id) ?? [])
      walk(child, entry, scope, entry.root);
  }
  for (const n of children.get(null) ?? [])
    walk(
      n,
      null,
      n.type === "frame" ? n.id : "page:" + (n.pageId ?? "page-1"),
      null,
    );
  return { scopes, entries };
}
const intersection = (a, b) => {
  const box = {
    x1: Math.max(a.x1, b.x1),
    y1: Math.max(a.y1, b.y1),
    x2: Math.min(a.x2, b.x2),
    y2: Math.min(a.y2, b.y2),
  };
  return box.x1 < box.x2 && box.y1 < box.y2 ? box : null;
};
function coversRounded(outer, inner, radius = 0, inset = 0) {
  const a = {
    x1: outer.x1 + inset,
    y1: outer.y1 + inset,
    x2: outer.x2 - inset,
    y2: outer.y2 - inset,
  };
  if (
    inner.x1 < a.x1 - 1e-6 ||
    inner.y1 < a.y1 - 1e-6 ||
    inner.x2 > a.x2 + 1e-6 ||
    inner.y2 > a.y2 + 1e-6
  )
    return false;
  const r = Math.max(
    0,
    Math.min(radius - inset, (a.x2 - a.x1) / 2, (a.y2 - a.y1) / 2),
  );
  if (!r) return true;
  return [
    [inner.x1, inner.y1],
    [inner.x2, inner.y1],
    [inner.x1, inner.y2],
    [inner.x2, inner.y2],
  ].every(([x, y]) => {
    const cx = Math.min(Math.max(x, a.x1 + r), a.x2 - r),
      cy = Math.min(Math.max(y, a.y1 + r), a.y2 - r);
    return (cx - x) ** 2 + (cy - y) ** 2 <= r * r + 1e-6;
  });
}
function effectiveBackground(entry, list) {
  if (
    !entry.axis ||
    entry.opacity !== 1 ||
    !solidHex(entry.n.fill ?? "#242735")
  )
    return null;
  // A frame export is clipped to its viewport. An out-of-bounds text is still
  // reported separately, but its visible portion can be checked.
  let area = entry.root ? intersection(entry.box, entry.root.box) : entry.box;
  if (!area) return null;
  for (const clip of entry.clips) {
    if (!clip.axis) return null;
    area = intersection(area, clip.box);
    if (!area || !coversRounded(clip.box, area, clip.n.radius ?? 0))
      return null;
  }
  const partial = [];
  for (let i = entry.index - 1; i >= 0; i--) {
    const prev = list[i],
      n = prev.n;
    if (prev.opacity === 0) continue;
    const stroke =
      n.stroke && n.stroke !== "none" ? (n.strokeWidth ?? 0) / 2 : 0;
    const box = {
      x1: prev.box.x1 - stroke,
      y1: prev.box.y1 - stroke,
      x2: prev.box.x2 + stroke,
      y2: prev.box.y2 + stroke,
    };
    if (!intersection(box, area)) continue;
    if (prev.clips.some((c) => !intersection(c.box, area))) continue;
    const rect = n.type === "frame" || n.type === "rectangle";
    if (rect && n.fill === "none" && !stroke) continue;
    const fill = rect ? solidHex(n.fill ?? "#FFFFFF") : null;
    if (!fill || !prev.axis || prev.opacity !== 1) return null;
    const clipCovers = prev.clips.every(
      (c) => c.axis && coversRounded(c.box, area, c.n.radius ?? 0),
    );
    if (clipCovers && coversRounded(prev.box, area, n.radius ?? 0, stroke))
      return partial.every((color) => color === fill) ? fill : null;
    // A partial solid layer may still be uniform if every visible paint has
    // exactly the same fill; strokes and complex clips cannot be assumed.
    if (stroke || prev.clips.some((c) => !c.axis)) return null;
    partial.push(fill);
  }
  return null;
}

export function lintDesign(doc) {
  doc = layoutDocument(doc);
  const nodes = doc.nodes || [];
  const byId = new Map(nodes.map((n) => [n.id, n]));
  const issues = [];
  const add = (severity, node, message) =>
    issues.push({ severity, nodeId: node.id, name: node.name, message });

  const paint = paintScopes(nodes);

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
      const entry = paint.entries.get(n.id);
      const bg = effectiveBackground(entry, paint.scopes.get(entry.scope));
      const ratio = bg ? contrastRatio(n.fill ?? "#242735", bg) : null;
      if (ratio === null)
        add(
          "warn",
          n,
          "Contraste não verificável automaticamente: fundo não uniforme, transparente ou dependente de sobreposição/transformação. Confira no render.",
        );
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
    const key = n.parentId || "root:" + (n.pageId ?? "page-1");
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
function buildLegacyScreen(spec, doc) {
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
  const pageId = spec.pageId ?? doc?.pages?.[0]?.id ?? "page-1";
  if (doc?.pages?.length && !doc.pages.some((p) => p.id === pageId))
    throw new Error("Página não encontrada: " + pageId);
  const roots = (doc?.nodes || []).filter(
    (n) =>
      !n.parentId && (n.pageId ?? doc?.pages?.[0]?.id ?? "page-1") === pageId,
  );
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
        pageId,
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

// Compound screen specs are compiled into the same editable frame/shape/text
// nodes as the legacy builder. Keep the primitive builder as the single source
// of button, card, typography, token and component behaviour.
const COMPOUND = new Set(["row", "column", "grid", "table"]);

export function buildScreen(spec, doc) {
  if (!spec?.elements?.some?.((el) => COMPOUND.has(el?.kind)))
    return buildLegacyScreen(spec, doc);
  const pageId = spec.pageId ?? doc?.pages?.[0]?.id ?? "page-1";
  if (doc?.pages?.length && !doc.pages.some((p) => p.id === pageId))
    throw new Error("Página não encontrada: " + pageId);
  const tokens = [...(doc?.tokens ?? [])];
  for (const token of spec.tokens ?? []) {
    const old = tokens.find((t) => t.id === token.id);
    if (old && (old.type !== token.type || old.value !== token.value))
      throw new Error("Token já existente com outro valor: " + token.id);
    if (!old) tokens.push(token);
  }
  const source = { ...doc, tokens, nodes: doc?.nodes ?? [] };
  const operations = [];
  if (tokens.length !== (doc?.tokens?.length ?? 0))
    operations.push({
      type: "set_project_data",
      field: "tokens",
      value: tokens,
    });

  function emit(op) {
    if (operations.length >= 200)
      throw new Error(
        "Tela composta excede 200 operações. Divida o design em componentes ou telas menores.",
      );
    operations.push(op);
  }
  const finite = (value, label, min = 0, max = 20000) => {
    if (!Number.isFinite(value) || value < min || value > max)
      throw new Error(label + " inválido");
    return value;
  };
  function resolve(value, type, bindings, key, fallback) {
    if (value == null) return fallback;
    if (typeof value !== "string" || !value.startsWith("$")) return value;
    const token = tokens.find((t) => t.id === value.slice(1));
    if (!token || token.type !== type)
      throw new Error("Token ausente ou incompatível: " + value);
    bindings[key] = token.id;
    return token.value;
  }

  function tableRows(el) {
    const headers = el.headers ?? [];
    const rows = el.rows ?? [];
    if (
      !Array.isArray(headers) ||
      !headers.length ||
      headers.length > 24 ||
      !Array.isArray(rows) ||
      !rows.length ||
      rows.length > 100 ||
      !rows.every((row) => Array.isArray(row) && row.length === headers.length)
    )
      throw new Error(
        "Tabela exige headers[] e rows[] não vazios, todas as linhas com o mesmo número de colunas.",
      );
    const values = [...headers, ...rows.flat()];
    if (!values.every((v) => typeof v === "string" || typeof v === "number"))
      throw new Error("Célula da tabela deve conter texto ou número.");
    if (
      el.columnWidths &&
      (!Array.isArray(el.columnWidths) ||
        el.columnWidths.length !== headers.length)
    )
      throw new Error(
        "columnWidths deve corresponder a headers; use null para largura flexível.",
      );
    return [headers, ...rows].map((row, i) => ({
      kind: "row",
      name: i === 0 ? "Cabeçalho da tabela" : "Linha " + i,
      gap: 8,
      padding: 10,
      minHeight: el.rowHeight ?? 42,
      fill:
        i === 0 ? (el.headerFill ?? "#E5E7EB") : i % 2 ? "#FFFFFF" : "#F9FAFB",
      elements: row.map((v, j) => ({
        kind: "text",
        name: headers[j] + " · " + (i === 0 ? "cabeçalho" : "linha " + i),
        text: String(v),
        color: el.color ?? "#111827",
        fontSize: el.fontSize ?? 13,
        ...(el.columnWidths?.[j] == null ? {} : { width: el.columnWidths[j] }),
      })),
    }));
  }

  function make(el, w, parentId, x, y, depth = 0, index = 0) {
    if (!el || typeof el !== "object" || Array.isArray(el) || depth > 10)
      throw new Error(
        "Elemento inválido ou grupos aninhados demais (máximo 10).",
      );
    finite(w, "Largura disponível", 1);
    const kind = el.kind ?? "text";
    if (!COMPOUND.has(kind)) {
      if (el.componentId) {
        const component = source.nodes.find(
          (n) => n.componentMain && n.id === el.componentId,
        );
        if (component && component.width > w)
          throw new Error(
            "O componente " +
              component.name +
              " excede a largura disponível (" +
              w +
              "px).",
          );
      }
      if (kind === "spacer") {
        const h = finite(el.height ?? 16, "Altura do spacer", 1);
        emit({
          type: "create_node",
          node: {
            id: uid("space", index),
            type: "rectangle",
            name: "Espaço",
            parentId,
            pageId,
            x,
            y,
            width: w,
            height: h,
            fill: "none",
          },
        });
        return h;
      }
      if (["button", "input", "card"].includes(kind) && w <= 32)
        throw new Error(
          "Largura insuficiente para " + kind + " (mínimo 33px).",
        );
      const primitive = buildLegacyScreen(
        { width: w, height: 844, padding: 0, gap: 0, pageId, elements: [el] },
        source,
      );
      for (const op of primitive.operations.slice(1)) {
        if (op.type === "create_node" && op.node.parentId === primitive.frameId)
          Object.assign(op.node, { parentId, pageId, x, y });
        else if (
          op.type === "instantiate_component" &&
          op.parentId === primitive.frameId
        )
          Object.assign(op, { parentId, pageId, x, y });
        emit(op);
      }
      return finite(primitive.contentHeight, "Altura do elemento", 1);
    }
    const group =
      kind === "table"
        ? { ...el, kind: "column", elements: tableRows(el), gap: el.gap ?? 2 }
        : el;
    const children = group.elements;
    if (!Array.isArray(children) || !children.length)
      throw new Error(kind + " precisa de elements[] não vazio");
    const bindings = {};
    const p = finite(
      resolve(group.padding, "number", bindings, "padding", 0),
      "padding",
      0,
      2000,
    );
    const g = finite(
      resolve(group.gap, "number", bindings, "gap", 12),
      "gap",
      0,
      2000,
    );
    const inner = finite(w - p * 2, "Largura após padding", 1);
    const row = group.kind === "row";
    const grid = group.kind === "grid";
    const cols = grid ? finite(group.columns ?? 2, "Colunas", 1, 24) : 1;
    if (!Number.isInteger(cols))
      throw new Error("Colunas precisam ser inteiras");
    // Widths are equal in grids. In a row, fixed widths consume their portion
    // first, and unspecified children share the rest (no renderer mutation).
    const fixed = row
      ? children.map((child) => {
          const component = child.componentId
            ? source.nodes.find(
                (n) => n.componentMain && n.id === child.componentId,
              )
            : null;
          if (
            component &&
            child.width != null &&
            child.width !== component.width
          )
            throw new Error(
              "A largura de instâncias em row é a do componente; ajuste o componente original se necessário.",
            );
          const v = child.width ?? component?.width;
          return v == null ? null : finite(v, "Largura da coluna", 1);
        })
      : [];
    const fixedSum = fixed.reduce((sum, v) => sum + (v ?? 0), 0);
    const flexible = fixed.filter((v) => v === null).length;
    const rowFree = row ? inner - g * (children.length - 1) - fixedSum : 0;
    if (row && (rowFree < 0 || (flexible && rowFree / flexible < 1)))
      throw new Error("Elementos da linha excedem a largura disponível.");
    const cellW = grid
      ? finite((inner - g * (cols - 1)) / cols, "Largura da célula", 1)
      : inner;
    const id = uid(kind, index);
    const frame = {
      id,
      type: "frame",
      name:
        group.name ||
        { row: "Linha", column: "Coluna", grid: "Grade", table: "Tabela" }[
          kind
        ],
      parentId,
      pageId,
      x,
      y,
      width: w,
      height: 1,
      fill: resolve(
        group.fill ?? group.background,
        "color",
        bindings,
        "fill",
        "none",
      ),
      tokenBindings: bindings,
      radius: group.radius ?? 0,
      layout: row ? "horizontal" : grid ? "grid" : "vertical",
      gap: g,
      padding: p,
      ...(grid ? { columns: cols } : {}),
    };
    if (group.semanticTag) frame.semanticTag = group.semanticTag;
    emit({ type: "create_node", node: frame });
    let top = p,
      maxH = 0,
      left = p;
    children.forEach((child, i) => {
      const cw = row ? (fixed[i] ?? rowFree / flexible) : cellW;
      const cx = row ? left : grid ? p + (i % cols) * (cw + g) : p;
      const childY = row ? p : top;
      const h = make(child, cw, id, cx, childY, depth + 1, i);
      if (row || grid) {
        maxH = Math.max(maxH, h);
        if (row) left += cw + g;
        if (grid && ((i + 1) % cols === 0 || i === children.length - 1)) {
          top += maxH + g;
          maxH = 0;
        }
      } else top += h + g;
    });
    const needed = row ? p * 2 + maxH : top - g + p;
    const explicit = finite(
      group.height ?? group.minHeight ?? 0,
      "Altura do grupo",
    );
    if (group.height !== undefined && explicit < needed)
      throw new Error(
        "Altura de " +
          frame.name +
          " insuficiente: precisa de " +
          Math.ceil(needed) +
          "px.",
      );
    frame.height = finite(Math.max(needed, explicit), "Altura do grupo", 1);
    if (group.component)
      emit({ type: "create_component", id, variant: group.variant });
    return frame.height;
  }

  const frameId = uid("screen", 0);
  const width = finite(spec.width ?? 390, "Largura da tela", 1);
  const rootBindings = {};
  const padding = finite(
    resolve(spec.padding, "number", rootBindings, "padding", 24),
    "padding",
    0,
    2000,
  );
  const gap = finite(
    resolve(spec.gap, "number", rootBindings, "gap", 16),
    "gap",
    0,
    2000,
  );
  const existing = (doc?.nodes ?? []).filter(
    (n) =>
      !n.parentId && (n.pageId ?? doc?.pages?.[0]?.id ?? "page-1") === pageId,
  );
  const x = existing.length
    ? Math.max(...existing.map((n) => n.x + n.width)) + 80
    : 0;
  const root = {
    id: frameId,
    type: "frame",
    name: spec.name || "Tela",
    pageId,
    x,
    y: 0,
    width,
    height: 1,
    fill: resolve(spec.background, "color", rootBindings, "fill", "#FFFFFF"),
    tokenBindings: rootBindings,
    radius: spec.radius ?? 0,
    clip: true,
    layout: "vertical",
    gap,
    padding,
  };
  emit({ type: "create_node", node: root });
  let cursor = padding;
  for (const [i, el] of spec.elements.entries())
    cursor +=
      make(el, width - padding * 2, frameId, padding, cursor, 0, i) + gap;
  const contentHeight = cursor - gap + padding;
  if (spec.height !== undefined && spec.height < contentHeight)
    throw new Error(
      "Altura da tela insuficiente: precisa de " +
        Math.ceil(contentHeight) +
        "px.",
    );
  root.height = finite(
    spec.height ?? Math.max(844, contentHeight),
    "Altura da tela",
    1,
  );
  return { frameId, operations, contentHeight };
}
