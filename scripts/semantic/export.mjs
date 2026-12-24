import { parse } from "@babel/parser";
import {
  readFileSync as read,
  existsSync,
  realpathSync,
  lstatSync,
  writeFileSync,
  mkdirSync,
  mkdtempSync,
  rmSync,
} from "node:fs";
import { join, sep } from "node:path";
import { tmpdir } from "node:os";
import { format } from "prettier";
import { spawnSync } from "node:child_process";
const q = JSON.stringify;
const check = (ok, msg) => {
  if (!ok) throw Error(msg);
};
const name = (s) => /^[A-Z][A-Za-z0-9]*$/.test(s);
const [file, repo, mode] = process.argv.slice(2);
check(
  file && repo,
  "Use bun scripts/semantic/export.mjs desenho.imhotep projeto [--write]",
);
const root = realpathSync(repo);
function local(path) {
  const f = realpathSync(join(root, path));
  check(f.startsWith(root + sep), "Arquivo fora do projeto");
  return read(f, "utf8");
}
const config = JSON.parse(local("imhotep.json"));
// Only inspect paths explicitly granted by this project's manifest. Never evaluate them.
const catalog = new Map();
for (const path of config.sources) {
  check(
    /^([a-zA-Z0-9_-]+\/)*[a-zA-Z0-9_-]+\.tsx$/.test(path),
    "Fonte inválida",
  );
  const ast = parse(local(path), {
    sourceType: "module",
    plugins: ["typescript", "jsx"],
  });
  for (const item of ast.program.body) {
    if (item.type !== "ExportNamedDeclaration") continue;
    const d = item.declaration;
    const ids =
      d?.type === "VariableDeclaration"
        ? d.declarations.map((x) => x.id.name)
        : [d?.id?.name];
    for (const id of ids.filter(Boolean).filter(name)) {
      if (
        ![
          "VariableDeclaration",
          "FunctionDeclaration",
          "ClassDeclaration",
        ].includes(d.type)
      )
        continue;
      catalog.set(id, [...(catalog.get(id) ?? []), path]);
    }
  }
}
const tmp = mkdtempSync(join(tmpdir(), "imhotep-"));
try {
  const run = spawnSync(
    process.env.IMHOTEP_BIN || "imhotep",
    ["--data-dir", tmp, "cli", "semantic", realpathSync(file)],
    { encoding: "utf8", maxBuffer: 64000000 },
  );
  check(run.status === 0, run.error || run.stderr);
  const { document: doc, tracks, avatars, events } = JSON.parse(run.stdout);
  const nodes = doc.nodes;
  const byId = new Map(nodes.map((n) => [n.id, n]));
  const files = new Map(),
    imports = new Map(),
    handlers = new Set(),
    fallback = new Map();
  const css = [
    ".ih-root,.ih-root *{box-sizing:border-box;text-rendering:geometricPrecision;font-optical-sizing:none}.ih-root{font-family:Inter,system-ui,sans-serif;color:#202320}.ih-root :where(h1,h2,h3,p){margin:0}.ih-root table{border-collapse:collapse;table-layout:fixed}.ih-root button{cursor:pointer}.ih-root button:disabled{cursor:default}",
  ];
  const safe = (v) => {
    check(
      /^[\w #%,.()'\/-]+$/.test(String(v)) &&
        !/url|image-set|expression/i.test(v),
      "Valor CSS inválido",
    );
    return v;
  };
  const token = new Map();
  for (const [i, t] of doc.tokens.entries()) {
    const value = t.modes?.[doc.activeMode] ?? t.value;
    const key = "--ih-" + i;
    token.set(t.id, "var(" + key + ")");
    css.push(
      ".ih-root{" +
        key +
        ":" +
        safe(value) +
        (typeof value === "number" ? "px" : "") +
        "}",
    );
  }
  function rules(obj) {
    return Object.entries(obj)
      .map(([k, v]) => {
        check(/^[a-z][a-zA-Z]+$/.test(k), "Propriedade inválida");
        return (
          k.replace(/[A-Z]/g, (x) => "-" + x.toLowerCase()) + ":" + safe(v)
        );
      })
      .join(";");
  }
  function render(n, parent) {
    if (n.visible === false) return "";
    const id = nodes.indexOf(n),
      cls = "ih-" + id,
      sel = ".ih-root ." + cls;
    const main = n.componentId
      ? nodes.find(
          (v) =>
            v.componentMain &&
            (v.id === n.componentId || v.componentId === n.componentId),
        )?.semantic
      : null;
    const s = {
        ...main,
        ...n.semantic,
        props: { ...main?.props, ...n.semantic?.props },
        slots: { ...main?.slots, ...n.semantic?.slots },
        events: { ...main?.events, ...n.semantic?.events },
      },
      layout = s.layout ?? {};
    const base = n.semanticTag ?? (n.type === "text" ? "span" : "div");
    if (
      n.effects?.length ||
      n.fills?.length ||
      n.isMask ||
      ["path", "image", "icon", "star", "polygon"].includes(n.type)
    )
      console.error("Revisar fidelidade da camada", n.id, n.type);
    const component = s.component;
    let tag = n.avatar ? "Mascot" : base;
    if (component && !n.avatar) {
      check(
        typeof component === "string" &&
          name(component) &&
          !["React", "Mascot", "Screen"].includes(component),
        "Nome inválido",
      );
      const source = Object.hasOwn(config.bindings ?? {}, component)
        ? config.bindings[component]
        : null;
      if (source) {
        check(
          catalog.get(component)?.includes(source),
          "Export não encontrado: " + component,
        );
        imports.set(component, source);
        tag = "Product" + component;
      } else {
        console.error("Sugestão para", component, catalog.get(component) ?? []);
        tag = "Local" + component;
        check(
          !fallback.has(tag) || fallback.get(tag) === base,
          "Contrato incompatível",
        );
        fallback.set(tag, base);
      }
    }
    const nativeTable = ["table", "thead", "tbody", "tr", "td", "th"].includes(
      base,
    );
    const style = { position: "relative", minWidth: "0" };
    const px = (k) =>
      token.get(n.tokenBindings?.[k]) ??
      (n[k] != null ? n[k] + "px" : undefined);
    const free =
      parent && (!parent.layout || parent.layout === "none") && !nativeTable;
    if (free)
      Object.assign(style, {
        position: "absolute",
        left: n.x + "px",
        top: n.y + "px",
      });
    style.width =
      !parent || parent.layout === "vertical" || parent.layout === "grid"
        ? "100%"
        : n.width + "px";
    if (["td", "th", "tr", "tbody", "thead"].includes(base)) delete style.width;
    if (free && n.constraints) {
      for (const [axis, start, end, size, position] of [
        ["horizontal", "left", "right", "width", "x"],
        ["vertical", "top", "bottom", "height", "y"],
      ]) {
        const kind = n.constraints[axis],
          distance = parent[size] - n[position] - n[size];
        if (kind === end) {
          delete style[start];
          style[end] = distance + "px";
        }
        if (kind === "stretch") {
          delete style[size];
          style[end] = distance + "px";
        }
        if (kind === "center")
          style[start] =
            "calc(50% + " + (n[position] - parent[size] / 2) + "px)";
        if (kind === "scale" && parent[size] > 0) {
          style[start] = (100 * n[position]) / parent[size] + "%";
          style[size] = (100 * n[size]) / parent[size] + "%";
        }
      }
    }
    if (!parent) style.maxWidth = n.width + "px";
    if (!["thead", "tbody", "tr"].includes(base))
      style.minHeight = n.height + "px";
    if (base === "button" && !s.props?.type) s.props.type = "button";
    if (n.avatar) {
      style.flexShrink = "0";
      style.width = n.width + "px";
      style.height = n.height + "px";
    }
    if (!nativeTable && n.layout === "grid") {
      style.display = "grid";
      style.gridTemplateColumns =
        "repeat(" + (n.columns || 1) + ",minmax(0,1fr))";
    }
    if (!nativeTable && ["vertical", "horizontal"].includes(n.layout)) {
      style.display = "flex";
      style.flexDirection = n.layout === "horizontal" ? "row" : "column";
      style.flexWrap = n.wrap ? "wrap" : "nowrap";
    }
    if (n.clip) style.overflow = "hidden";
    if (n.type !== "text" && !n.avatar)
      style.backgroundColor =
        token.get(n.tokenBindings?.fill) ?? n.fill ?? "transparent";
    if (n.type === "text")
      style.color = token.get(n.tokenBindings?.fill) ?? n.fill ?? "inherit";
    if (n.radius != null) style.borderRadius = px("radius");
    if (n.stroke) style.border = (n.strokeWidth || 1) + "px solid " + n.stroke;
    else if (["button", "input"].includes(base)) style.border = "0";
    if (n.fontSize) style.fontSize = px("fontSize");
    if (n.type === "text" && !nativeTable) {
      style.lineHeight = n.fontFamily === "Newsreader" ? "1.61" : "1.4";
      if (
        n.text &&
        !n.text.includes("\n") &&
        n.height < n.fontSize * Number(style.lineHeight)
      )
        style.height = n.height + "px";
    }
    if (base === "button" && parent?.layout === "horizontal")
      style.flexShrink = "0";
    if (base === "input") {
      const hint = nodes.find(
        (c) => c.parentId === n.id && c.slotName === "placeholder",
      );
      if (hint?.fill)
        css.push(
          sel + "::placeholder{opacity:1;color:" + safe(hint.fill) + "}",
        );
    }
    if (n.fontWeight) style.fontWeight = n.fontWeight;
    if (n.fontFamily) style.fontFamily = n.fontFamily;
    if (n.padding != null) style.padding = px("padding");
    if (n.gap != null) style.gap = px("gap");
    if (n.opacity != null) style.opacity = n.opacity;
    if (n.rotation) style.rotate = n.rotation + "deg";
    if (n.tokenBindings?.elevation)
      style.boxShadow = token.get(n.tokenBindings.elevation);
    const { mobile, tablet, ...normal } = layout;
    css.push(sel + "{" + rules({ ...style, ...normal }) + "}");
    for (const [w, o] of [
      [960, tablet],
      [600, mobile],
    ])
      if (o)
        css.push(
          "@media(max-width:" + w + "px){" + sel + "{" + rules(o) + "}}",
        );
    for (const [key, v] of Object.entries(s.states ?? {})) {
      const pseudo = new Map(
        Object.entries({
          hover: ":hover",
          focus: ":focus-visible",
          pressed: ":active",
          disabled: ":disabled",
          loading: '[aria-busy="true"]',
          error: '[aria-invalid="true"]',
        }),
      ).get(key);
      check(pseudo, "Estado inválido");
      css.push(sel + pseudo + "{" + rules(v) + "}");
    }
    const props = { ...s.variants?.[n.variant], ...s.props };
    const slots = { ...s.slots };
    const text = slots.children ?? n.text;
    delete slots.children;
    Object.assign(props, slots);
    for (const key of Object.keys(props)) {
      check(
        /^[a-zA-Z][\w-]*$/.test(key) &&
          !/^(on|dangerously|ref|style|src|href|action|formAction|children|className)/i.test(
            key,
          ) &&
          ["string", "number", "boolean"].includes(typeof props[key]),
        "Prop inválida: " + key,
      );
    }
    let attrs =
      " className=" +
      q(cls) +
      " data-layer={" +
      q(n.id) +
      "} {..." +
      q(props) +
      "}";
    for (const [event, handler] of Object.entries(s.events ?? {})) {
      check(
        typeof handler === "string" &&
          /^on(Click|Submit|Change|Focus|Blur|Input|KeyDown)$/.test(event) &&
          /^[a-zA-Z]\w*$/.test(handler),
        "Evento inválido",
      );
      handlers.add(handler);
      attrs += " " + event + "={handlers[" + q(handler) + "]}";
    }
    if (n.avatar)
      attrs +=
        " layer={" +
        q(n.id) +
        "} state={" +
        (s.agent ? "state" : q(n.avatar.state)) +
        "} alt={" +
        q(n.name) +
        "}";
    const children = nodes
      .filter(
        (c) =>
          c.parentId === n.id &&
          !(
            c.slotName &&
            (Object.hasOwn(s.slots ?? {}, c.slotName) ||
              Object.hasOwn(props, c.slotName))
          ),
      )
      .map((c) => render(c, n))
      .join("");
    if (n.avatar || base === "input") return "<" + tag + attrs + " />";
    return (
      "<" +
      tag +
      attrs +
      ">" +
      (text ? "{" + q(text) + "}" : "") +
      children +
      "</" +
      tag +
      ">"
    );
  }
  const body = nodes
    .filter((n) => !n.parentId)
    .map((n) => render(n))
    .join("");
  const code = [
    'import * as React from "react";import {useSession,Mascot} from "./runtime";import "./styles.css";',
    ...[...imports].map(
      ([id, p]) =>
        "import {" +
        id +
        " as Product" +
        id +
        '} from "../' +
        p.slice(0, -4) +
        '";',
    ),
    ...[...fallback].map(
      ([id, base]) =>
        "export function " +
        id +
        '(props:React.ComponentProps<"' +
        base +
        '">){return <' +
        base +
        " {...props}/>;}",
    ),
    "export type Handlers={" +
      [...handlers]
        .map((k) => k + ":(e:React.SyntheticEvent)=>void")
        .join(";") +
      "};",
    'export function Screen({bus,handlers}:{bus?:Parameters<typeof useSession>[0],handlers:Handlers}){const {root,state}=useSession(bus);return <div ref={root} className="ih-root">' +
      body +
      "</div>}",
  ].join("\n");
  files.set("Screen.tsx", await format(code, { parser: "typescript" }));
  files.set("styles.css", await format(css.join("\n"), { parser: "css" }));
  files.set("runtime.tsx", read(join(import.meta.dir, "runtime.tsx"), "utf8"));
  const motion = tracks.map((t) => {
    const node = byId.get(t.id),
      m = node.semantic?.motion ?? {};
    return {
      id: t.id,
      ms: t.ms,
      trigger: m.trigger ?? "enter",
      delay: m.delay ?? 0,
      repeat: m.repeat ? Math.max(1, m.repeat) : t.loop ? 0 : 1,
      frames: t.frames.map((f) => {
        const out = {};
        if (f.x != null || f.y != null)
          out.translate = (f.x ?? 0) + "px " + (f.y ?? 0) + "px";
        if (f.rotation != null) out.rotate = f.rotation + "deg";
        if (f.scale != null) out.scale = String(f.scale);
        if (f.opacity != null) out.opacity = f.opacity;
        for (const k of ["width", "height"])
          if (f[k] != null) out[k] = f[k] + "px";
        if (f.fill)
          out[node.type === "text" ? "color" : "backgroundColor"] = f.fill;
        if (f.stroke) out.borderColor = f.stroke;
        return out;
      }),
    };
  });
  files.set(
    "motion.ts",
    "export const events:[string,string][]=" +
      q(events) +
      "\nexport const avatars=" +
      q(avatars) +
      "\nexport const tracks=" +
      q(motion) +
      "\n",
  );
  for (const [i, n] of nodes.entries())
    if (n.avatar) {
      files.set("avatar-" + i + ".json", q(n.avatar, null, 2));
      files.set("avatar-" + i + ".svg", avatars[n.id][n.avatar.state]);
    }
  const dest = join(root, "imhotep-generated");
  const exists = (p) => {
    try {
      check(!lstatSync(p).isSymbolicLink(), "Link não permitido");
      return true;
    } catch (e) {
      if (e.code === "ENOENT") return false;
      throw e;
    }
  };
  const manifest = join(dest, "manifest.json");
  const old =
    exists(dest) && exists(manifest)
      ? JSON.parse(local("imhotep-generated/manifest.json"))
      : {};
  const hash = (s) => new Bun.CryptoHasher("sha256").update(s).digest("hex");
  const versions = {};
  for (const [key, value] of files) {
    const path = join(dest, key);
    const prev = exists(path) ? read(path, "utf8") : null;
    versions[key] = hash(value);
    if (prev === value) continue;
    check(
      prev === null || hash(prev) === old[key],
      "Edição manual preservada: " + key,
    );
    writeFileSync(join(tmp, key), value);
    const diff = spawnSync(
      "git",
      [
        "diff",
        "--no-index",
        "--no-color",
        "--",
        prev === null ? "/dev/null" : path,
        join(tmp, key),
      ],
      { encoding: "utf8", maxBuffer: 64000000 },
    );
    check(diff.status === 1, diff.stderr || "Instale Git para revisar o diff");
    console.log(
      diff.stdout
        .replaceAll(join(tmp, key), "imhotep-generated/" + key)
        .replaceAll(path, "imhotep-generated/" + key),
    );
  }
  if (mode === "--write") {
    mkdirSync(dest, { recursive: true });
    for (const [key, value] of files)
      if (existsSync(join(tmp, key))) {
        const path = join(dest, key);
        if (exists(path))
          check(lstatSync(path).nlink === 1, "Arquivo vinculado");
        writeFileSync(path, value);
      }
    check(
      !exists(manifest) || lstatSync(manifest).nlink === 1,
      "Manifesto vinculado",
    );
    writeFileSync(manifest, q(versions, null, 2));
  }
} finally {
  rmSync(tmp, { recursive: true, force: true });
}
