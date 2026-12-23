import { saveDocument, loadDocument } from "../src/core/files.js";
import { plan } from "../src/core/studio.js";
import { lintDesign } from "../src/core/ai.js";
import { BrowserTab } from "./browser.mjs";
const browser = new BrowserTab();
let webQueue = Promise.resolve();
import { startServer } from "../src/server/index.js";
import { seed } from "./seed.mjs";
import { layoutDocument } from "../public/renderer.js";
import sharp from "sharp";
import { outlineFonts } from "../src/core/fonts.js";
import { renderSvg } from "../public/renderer.js";
import { bundle } from "../src/cli/bundle.js";
import { createInterface } from "node:readline";
import { join, resolve } from "node:path";
import { mkdir, writeFile } from "node:fs/promises";
import { homedir } from "node:os";

const home = resolve(process.env.IMHOTEP_HOME || join(homedir(), "Imhotep"));
const port = Number(process.env.PORT || 4173);
const url = "http://127.0.0.1:" + port;
const send = (value) => console.log(JSON.stringify(value));
async function get(path) {
  const res = await fetch(url + path, { signal: AbortSignal.timeout(10000) });
  if (!res.ok) throw new Error("Imhotep HTTP " + res.status);
  return res.json();
}
let requestedFocus;
let app,
  projectId,
  rendered = "",
  last = "",
  busy = false;
const input = createInterface({ input: process.stdin });
input.on("close", async () => {
  await browser.close();
  await app?.close();
  process.exit(0);
});
async function mutate(project, baseRevision, operations) {
  const res = await fetch(
    url + "/api/projects/" + encodeURIComponent(project) + "/operations",
    {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        baseRevision,
        operations,
        author: process.env.IMHOTEP_AUTHOR || "desktop",
        operationId: crypto.randomUUID(),
      }),
    },
  );
  const data = await res.json();
  if (!res.ok) throw Error(data.error);
  const root = operations.find(
    (o) =>
      o.type === "create_node" && o.node?.type === "frame" && !o.node.parentId,
  );
  if (root) requestedFocus = { project, id: root.node.id };
  last = "";
  await refresh();
  return data;
}
async function refresh() {
  if (busy) return;
  busy = true;
  try {
    const projects = await get("/api/projects");
    const project = projects.find((p) => p.id === projectId) || projects[0];
    if (!project) throw new Error("Nenhum projeto disponível");
    const path = "/api/projects/" + project.id;
    const agents = (await get(path + "/agents")).agents;
    const [session] = await get(path + "/sessions");
    const summary = session
      ? {
          id: session.id,
          status: session.status,
          prompt: session.prompt,
          message: session.message,
          error: session.error,
          operations: session.operations,
        }
      : null;
    const stamp = JSON.stringify([
      projects,
      project.id,
      summary,
      agents.map(({ updatedAt, ...agent }) => agent),
    ]);
    if (last === stamp) return;
    const key = project.id + ":" + project.revision;
    if (key === rendered) {
      send({ presence: true, agents, projects, session: summary });
      last = stamp;
      return;
    }
    const { document, revision } = await get(path);
    const { nodes } = layoutDocument(document);
    const roots = nodes.filter((n) => n.type === "frame" && !n.parentId);
    const frame =
      roots.find((n) => nodes.some((c) => c.parentId === n.id)) || roots[0];
    const layers = [];
    function visit(n, root, depth, x, y) {
      const {
        id,
        name,
        type,
        pageId,
        width,
        height,
        fill,
        fontSize,
        fontFamily,
        opacity,
        radius,
        gap,
        padding,
        clip,
        layout,
        rotation,
        componentMain,
        stroke,
      } = n;
      layers.push({
        id,
        name,
        type,
        page: root.pageId || document.pages[0]?.id,
        root: root.id,
        depth,
        x: n.x,
        y: n.y,
        left: x + n.x,
        top: y + n.y,
        width,
        height,
        fill,
        fontSize,
        fontFamily,
        opacity,
        radius,
        gap,
        padding,
        clip,
        layout,
        rotation,
        componentMain,
        stroke,
        tokenBindings: n.tokenBindings || {},
        parentId: n.parentId,
        columns: n.columns,
        content: n.text,
        variant: n.variant,
      });
      for (const child of nodes)
        if (child.parentId === id)
          visit(child, root, depth + 1, x + n.x, y + n.y);
    }
    for (const root of roots) visit(root, root, 0, 0, 0);
    const history = await get(path + "/history");
    const packet = {
      studio: document.studio || {},
      lint: lintDesign(document).counts,
      session: summary,
      projects,
      project: project.id,
      revision,
      agents,
      tokens: document.tokens,
      pages: document.pages,
      layers,
      frame: frame?.id,
      history: history.slice(0, 15).map(({ author, revision, summary }) => {
        const labels = new Map([
          ["create_node", "Criar camada"],
          ["update_node", "Atualizar camada"],
          ["create_component", "Publicar componente"],
          ["instantiate_component", "Inserir instância"],
          ["set_project_data", "Atualizar projeto"],
          ["delete_node", "Remover camada"],
        ]);
        const counts = new Map();
        for (const op of summary.split(", ")) {
          const name = labels.get(op) || op;
          counts.set(name, (counts.get(name) || 0) + 1);
        }
        return {
          author,
          revision,
          summary: [...counts]
            .map(([name, count]) => (count > 1 ? name + " × " + count : name))
            .join("\n"),
        };
      }),
    };
    const outlined = outlineFonts(document);
    const bound = Math.min(
      1800,
      Math.max(
        128,
        Math.floor(Math.sqrt(12000000 / Math.max(1, roots.length))),
      ),
    );
    for (const root of roots) {
      try {
        const png = await sharp(Buffer.from(renderSvg(outlined, root.id)), {
          limitInputPixels: 16000000,
        })
          .resize(bound, bound, { fit: "inside", withoutEnlargement: true })
          .png()
          .toBuffer();
        send({ texture: root.id, png: png.toString("base64") });
      } catch {
        packet.warning = "Prévia indisponível: " + root.name;
      }
    }
    if (
      requestedFocus?.project === project.id &&
      roots.some((n) => n.id === requestedFocus.id)
    ) {
      packet.focus = requestedFocus.id;
      requestedFocus = undefined;
    }
    send(packet);
    rendered = key;
    last = stamp;
  } catch (e) {
    last = "";
    send({ error: e.message });
  } finally {
    busy = false;
  }
}
try {
  await mkdir(home, { recursive: true });
  const card = await get("/").catch(() => null);
  if (card?.name !== "imhotep") {
    app = await startServer({
      port,
      dataDir: process.env.IMHOTEP_DATA_DIR || join(home, "data"),
      seed: false,
    });
    await seed(app);
  }
  const config = {
    mcpServers: {
      imhotep: {
        command: process.execPath,
        args: [resolve("src/mcp/index.js")],
        env: { IMHOTEP_URL: url },
      },
    },
  };
  await writeFile(
    join(home, "imhotep-mcp.json"),
    JSON.stringify(config, null, 2),
  );
  send({ providers: await get("/api/agents/providers"), base: url });
  for (const pose of [
    "idle",
    "working",
    "thinking",
    "success",
    "attention",
    "listening",
    "greeting",
    "offline",
  ]) {
    const png = await sharp("public/kendrick/" + pose + ".svg", {
      density: 180,
    })
      .resize(200, 200)
      .png()
      .toBuffer();
    send({ pose, png: png.toString("base64") });
  }
  input.on("line", async (line) => {
    try {
      const msg = JSON.parse(line);
      if (msg.web && msg.cmd === "capture") {
        try {
          const { capture } = await import("../src/core/source.js");
          const path = "/api/projects/" + encodeURIComponent(msg.project);
          const p = await get(path);
          const operations = await capture(browser.page, p.document, {
            x: msg.x,
            y: msg.y,
            pageId: msg.page,
          });
          await mutate(msg.project, p.revision, operations);
          send({ web: true, captured: true });
        } catch (e) {
          send({ web: true, error: e.message });
        }
        return;
      }
      if (msg.web) {
        webQueue = webQueue
          .then(async () => {
            const result = await browser.handle(msg);
            if (result) send(result);
          })
          .catch((e) => send({ web: true, error: e.message.split("\n")[0] }));
        return;
      }
      if (msg.kendrick) {
        const path =
          "/api/projects/" + encodeURIComponent(msg.project) + "/sessions";
        const command = msg.kendrick;
        const suffix =
          command === "ask"
            ? ""
            : "/" + encodeURIComponent(msg.id) + "/" + command;
        const res = await fetch(url + path + suffix, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify(msg.body || {}),
        });
        const result = await res.json();
        send({
          reply: true,
          error: res.ok ? "" : result.error || "Falha na sessão",
          project: msg.project,
          session: res.ok ? result : null,
        });
        last = "";
        await refresh();
        return;
      }
      if (msg.studio) {
        const path = "/api/projects/" + encodeURIComponent(msg.project);
        if (msg.studio === "save") {
          const p = await get(path);
          const file = join(home, "Design", msg.project + ".imhotep");
          await saveDocument(p.document, file);
          send({ message: "Salvo em " + file });
        } else if (msg.studio === "load") {
          if (!msg.file.endsWith(".imhotep"))
            throw Error("Selecione um arquivo .imhotep");
          const document = await loadDocument(msg.file);
          const res = await fetch(url + "/api/projects", {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ name: document.name, document }),
          });
          const copy = await res.json();
          if (!res.ok) throw Error(copy.error);
          projectId = copy.id;
          last = "";
          await refresh();
        } else if (msg.studio === "compare") {
          const res = await fetch(
            url +
              path +
              "/compare?format=png&from=" +
              Number(msg.from) +
              "&frame=" +
              encodeURIComponent(msg.node),
          );
          if (!res.ok) throw Error("Comparação indisponível");
          send({
            comparison: true,
            png: Buffer.from(await res.arrayBuffer()).toString("base64"),
          });
        } else if (msg.studio === "plan") {
          await mutate(
            msg.project,
            msg.revision,
            plan(msg.node, msg.text, crypto.randomUUID()),
          );
        } else if (msg.studio === "comment") {
          await mutate(msg.project, msg.revision, [
            {
              type: "comment",
              id: crypto.randomUUID(),
              nodeId: msg.node,
              text: msg.text,
            },
          ]);
        } else if (msg.studio === "add") {
          const p = await get(path);
          const node = {
            id: crypto.randomUUID(),
            type: "frame",
            name: "Nova tela",
            x:
              Math.max(
                0,
                ...p.document.nodes
                  .filter((n) => !n.parentId)
                  .map((n) => n.x + n.width),
              ) + 64,
            y: 0,
            width: 390,
            height: 844,
            fill: "#FFFFFF",
            pageId: msg.page || p.document.pages[0].id,
          };
          await mutate(msg.project, msg.revision, [
            { type: "create_node", node },
          ]);
        }
        return;
      }
      if (msg.operations) {
        await mutate(msg.project, msg.revision, msg.operations);
        return;
      }
      if (msg.export) {
        const p = await get("/api/projects/" + encodeURIComponent(msg.project));
        const png = await sharp(
          Buffer.from(renderSvg(outlineFonts(p.document), msg.frame)),
          { limitInputPixels: 16000000 },
        )
          .png()
          .toBuffer();
        const out = await bundle(p, msg.frame, join(home, "Exportacoes"));
        await writeFile(join(out.dir, "Tela.png"), png);
        send({ message: "Exportado em " + out.dir });
      } else {
        projectId = msg.project;
        rendered = "";
        last = "";
        await refresh();
      }
    } catch (e) {
      send({ error: e.message });
    }
  });
  await refresh();
  setInterval(refresh, 1200);
} catch (e) {
  send({ error: e.message });
  process.exitCode = 1;
  input.close();
}
