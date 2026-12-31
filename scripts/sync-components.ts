import { send } from "./worker-output";
import { parser } from "@lezer/javascript";
import type { SyntaxNode } from "@lezer/common";
const { source, instances, direction } = await Bun.stdin.json();
const tree = parser.configure({ dialect: "jsx ts" }).parse(source);
const changes = [],
  seen = new Set(),
  replacements = [];
const text = (n: SyntaxNode) => source.slice(n.from, n.to);
const aliases = new Map<string, string>();
tree.iterate({
  enter(n) {
    if (
      n.name === "VariableDefinition" &&
      n.node.parent?.name === "ImportGroup" &&
      n.node.prevSibling?.name === "as"
    ) {
      const original = n.node.prevSibling.prevSibling;
      if (original?.name === "VariableName")
        aliases.set(text(n.node), text(original));
    }
  },
});
function axes(v: string) {
  const result = new Map<string, string>();
  if (!v.includes("=")) return result.set("variant", v);
  for (const pair of v.split(",")) {
    const m = /^\s*([a-zA-Z][\w-]*)\s*=\s*([\w.-]+)\s*$/.exec(pair);
    if (
      !m ||
      result.has(m[1]) ||
      !["size", "variant", "tone", "intent", "color", "state"].includes(m[1])
    )
      throw Error("Eixo de variante inválido: " + pair);
    result.set(m[1], m[2]);
  }
  return result;
}
tree.iterate({
  enter(node) {
    if (node.type.isError) throw Error("TSX inválido");
    if (!["JSXSelfClosingTag", "JSXOpenTag"].includes(node.name)) return;
    const tag =
      node.node.getChild("JSXIdentifier") ??
      node.node.getChild("JSXMemberExpression");
    if (!tag) return;
    const name = aliases.get(text(tag)) ?? text(tag).split(".").at(-1)!;
    if (!/^[A-Z]/.test(name)) return;
    const attrs = new Map<string, SyntaxNode>();
    for (const a of node.node.getChildren("JSXAttribute")) {
      const key = a.getChild("JSXIdentifier");
      if (!key) throw Error("Spread não suportado");
      if (attrs.has(text(key))) throw Error("Atributo duplicado");
      attrs.set(text(key), a);
    }
    if (
      !attrs.has("data-imhotep-id") &&
      !["variant", "size", "tone", "intent", "state", "color"].some((key) =>
        attrs.has(key),
      )
    )
      return;
    function range(key: string) {
      const attr = attrs.get(key);
      const expr = attr?.getChild("JSXEscape");
      const v =
        attr?.getChild("JSXAttributeValue") ??
        (expr?.getChild("String") &&
        expr.firstChild?.nextSibling?.name === "String" &&
        expr.firstChild.nextSibling.nextSibling?.name === "}"
          ? expr.getChild("String")
          : null);
      if (!v) throw Error(key + " precisa ser literal");
      return v;
    }
    function literal(key: string) {
      return text(range(key)).slice(1, -1);
    }
    const id = attrs.has("data-imhotep-id") ? literal("data-imhotep-id") : null;
    const found = instances.filter((i: any) =>
      id ? i.id === id : i.name === name,
    );
    if (!found.length && !id) return;
    if (found.length !== 1 || seen.has(found[0].id))
      throw Error(
        "Vínculo ambíguo de " + name + ". Use data-imhotep-id único.",
      );
    const inst = found[0];
    seen.add(inst.id);
    const current = axes(inst.variant);
    if (!id && ![...current.keys()].some((k) => attrs.has(k))) {
      seen.delete(inst.id);
      return;
    }
    const values = new Map([...current.keys()].map((k) => [k, literal(k)]));
    const value =
      current.size === 1 && current.has("variant")
        ? values.get("variant")
        : [...values].map(([k, v]) => k + "=" + v).join(",");
    if (direction === "out") {
      for (const [key, target] of current) {
        const v = range(key);
        if (!target || /[<>&"'\r\n\\]/.test(target))
          throw Error("Nome de variante incompatível");
        if (values.get(key) === target) continue;
        changes.push({
          id: inst.id,
          name,
          key,
          from: values.get(key),
          to: target,
        });
        replacements.push({ start: v.from + 1, end: v.to - 1, value: target });
      }
    } else {
      const matches = inst.options.filter((o: any) => {
        if (!o.variant) return false;
        const opt = axes(o.variant);
        return (
          opt.size === values.size &&
          [...opt].every(([k, v]) => values.get(k) === v)
        );
      });
      if (matches.length !== 1)
        throw Error("Variante ausente ou ambígua: " + value);
      if (inst.component !== matches[0].id)
        changes.push({
          id: inst.id,
          name,
          from: inst.variant,
          to: value,
          componentId: matches[0].id,
        });
    }
  },
});
if (!seen.size) throw Error("Nenhum componente vinculado com variant literal");
let output = source;
for (const r of replacements.reverse())
  output = output.slice(0, r.start) + r.value + output.slice(r.end);
await send({
  matched: seen.size,
  changes,
  output: direction === "out" ? output : undefined,
});
