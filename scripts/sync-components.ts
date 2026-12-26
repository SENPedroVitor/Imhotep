import { send } from "./worker-output";
import { parser } from "@lezer/javascript";
import type { SyntaxNode } from "@lezer/common";
const { source, instances, direction } = await Bun.stdin.json();
const tree = parser.configure({ dialect: "jsx ts" }).parse(source);
const changes = [],
  seen = new Set(),
  replacements = [];
const text = (n: SyntaxNode) => source.slice(n.from, n.to);
tree.iterate({
  enter(node) {
    if (node.type.isError) throw Error("TSX inválido");
    if (!["JSXSelfClosingTag", "JSXOpenTag"].includes(node.name)) return;
    const tag = node.node.getChild("JSXIdentifier");
    if (!tag) return;
    const name = text(tag);
    if (!/^[A-Z]/.test(name)) return;
    const attrs = new Map<string, SyntaxNode>();
    for (const a of node.node.getChildren("JSXAttribute")) {
      const key = a.getChild("JSXIdentifier");
      if (!key) throw Error("Spread não suportado");
      if (attrs.has(text(key))) throw Error("Atributo duplicado");
      attrs.set(text(key), a);
    }
    if (!attrs.has("variant")) return;
    function literal(key: string) {
      const v = attrs.get(key)?.getChild("JSXAttributeValue");
      if (!v) throw Error(key + " precisa ser literal");
      return text(v).slice(1, -1);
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
    const value = literal("variant");
    if (direction === "out") {
      const v = attrs.get("variant")!.getChild("JSXAttributeValue")!;
      if (!inst.variant || /[<>&"'\r\n]/.test(inst.variant))
        throw Error("Nome de variante incompatível");
      if (value !== inst.variant)
        changes.push({ id: inst.id, name, from: value, to: inst.variant });
      replacements.push({
        start: v.from + 1,
        end: v.to - 1,
        value: inst.variant,
      });
    } else {
      const matches = inst.options.filter((o: any) => o.variant === value);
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
