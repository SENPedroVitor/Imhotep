import { assert } from "./document.js";
const label = (value, max = 100) =>
  typeof value === "string" && value.trim() && value.length <= max;
const validId = (id) => typeof id === "string" && /^[\w-]{1,100}$/.test(id);
export const studioActions = [
  "comment",
  "resolve_comment",
  "task",
  "claim_task",
  "submit_task",
  "review_task",
  "define_theme",
  "use_theme",
  "connect_code",
];
function checkTheme(doc, theme) {
  assert(
    theme &&
      validId(theme.id) &&
      theme.values &&
      typeof theme.values === "object" &&
      !Array.isArray(theme.values),
    "Tema inválido",
  );
  for (const [id, v] of Object.entries(theme.values)) {
    const token = doc.tokens.find((t) => t.id === id);
    assert(
      token &&
        (token.type === "number"
          ? Number.isFinite(v) && v >= 0 && v <= 2000
          : token.type === "color"
            ? typeof v === "string" &&
              /^#(?:[a-f0-9]{3}|[a-f0-9]{4}|[a-f0-9]{6}|[a-f0-9]{8})$/i.test(v)
            : typeof v === "string" && v.length <= 200),
      "Valor inválido para " + id,
    );
  }
}
function checkLink(link) {
  assert(
    link &&
      validId(link.id) &&
      typeof link.name === "string" &&
      /^[A-Z][A-Za-z0-9_]*$/.test(link.name) &&
      label(link.from, 240) &&
      /^[a-zA-Z0-9@_./-]+$/.test(link.from) &&
      !link.from.startsWith("/"),
    "Conexão React inválida",
  );
  assert(
    link.props == null ||
      (typeof link.props === "object" &&
        !Array.isArray(link.props) &&
        JSON.stringify(link.props).length < 4096),
    "Propriedades inválidas",
  );
}
export function validateStudio(doc) {
  const s = doc.studio;
  if (s === undefined) return;
  assert(
    s && typeof s === "object" && !Array.isArray(s),
    "Metadados inválidos",
  );
  for (const key of ["tasks", "comments", "themes", "links"]) {
    const list = (s[key] ??= []);
    assert(
      Array.isArray(list) &&
        list.length <= 500 &&
        list.every((x) => x && validId(x.id)) &&
        new Set(list.map((x) => x.id)).size === list.length,
      "Lista inválida: " + key,
    );
  }
  for (const t of s.themes) checkTheme(doc, t);
  for (const c of [...s.comments, ...s.tasks]) {
    assert(
      label(c.text, 3000) &&
        label(c.author) &&
        (!c.nodeId || doc.nodes.some((n) => n.id === c.nodeId)),
      "Referência ou mensagem inválida",
    );
  }
  for (const t of s.tasks)
    assert(
      ["open", "working", "review", "done"].includes(t.status) &&
        label(t.role) &&
        (!t.dependsOn ||
          s.tasks.some((d) => d.id === t.dependsOn && d.id !== t.id)),
      "Tarefa inválida",
    );
  for (const l of s.links) {
    checkLink(l);
    assert(
      doc.nodes.some((n) => n.id === l.id && n.type === "frame"),
      "Componente não encontrado",
    );
  }
}
export function studioOperation(doc, op) {
  if (!studioActions.includes(op.type)) return false;
  const s = (doc.studio ??= {});
  for (const k of ["tasks", "comments", "themes", "links"]) s[k] ??= [];
  const author = op.author || "local";
  if (op.type === "comment" || op.type === "task") {
    const item = { id: op.id, nodeId: op.nodeId, text: op.text, author };
    if (op.type === "comment") s.comments.push({ ...item, resolved: false });
    else
      s.tasks.push({
        ...item,
        role: op.role || "designer",
        dependsOn: op.dependsOn,
        status: "open",
      });
  } else if (op.type === "resolve_comment") {
    const c = s.comments.find((c) => c.id === op.id);
    assert(c, "Comentário ausente");
    c.resolved = op.resolved !== false;
  } else if (op.type === "define_theme") {
    const theme = { id: op.id, values: op.values };
    checkTheme(doc, theme);
    if (!s.themes.length)
      s.themes.push({
        id: "default",
        values: Object.fromEntries(doc.tokens.map((t) => [t.id, t.value])),
      });
    assert(op.id !== "default", "Nome de tema reservado");
    s.themes = s.themes.filter((t) => t.id !== op.id);
    s.themes.push(theme);
  } else if (op.type === "use_theme") {
    const theme = s.themes.find((t) => t.id === op.id);
    assert(theme, "Tema inexistente");
    const values = {
      ...s.themes.find((t) => t.id === "default")?.values,
      ...theme.values,
    };
    for (const token of doc.tokens)
      if (Object.hasOwn(values, token.id)) token.value = values[token.id];
    s.activeTheme = op.id;
  } else if (op.type === "connect_code") {
    const link = {
      id: op.id,
      name: op.name,
      from: op.from,
      props: op.props,
      default: !!op.default,
    };
    checkLink(link);
    s.links = s.links.filter((l) => l.id !== op.id);
    s.links.push(link);
  } else {
    const t = s.tasks.find((t) => t.id === op.id);
    assert(t, "Tarefa inexistente");
    if (op.type === "claim_task") {
      assert(
        t.status === "open" &&
          (!t.dependsOn ||
            s.tasks.find((d) => d.id === t.dependsOn)?.status === "done"),
        "Tarefa indisponível",
        409,
      );
      t.worker = author;
      t.status = "working";
    } else if (op.type === "submit_task") {
      assert(
        t.worker === author && t.status === "working" && label(op.result, 3000),
        "Entrega inválida",
        409,
      );
      t.result = op.result;
      t.status = "review";
    } else {
      assert(
        t.status === "review" &&
          author !== t.worker &&
          typeof op.approve === "boolean",
        "Outro autor deve revisar",
        409,
      );
      t.status = op.approve ? "done" : "working";
      t.reviewer = author;
    }
  }
  return true;
}
export function plan(nodeId, brief, prefix) {
  const roles = ["designer", "developer", "reviewer"];
  return roles.map((role, i) => ({
    type: "task",
    role,
    id: prefix + "-" + i,
    nodeId,
    dependsOn: i ? prefix + "-" + (i - 1) : undefined,
    text:
      ["Desenhar", "Implementar", "Validar responsividade e acessibilidade"][
        i
      ] +
      " — " +
      brief,
  }));
}
