// Local streamable HTTP adapter. Only publish behind a separately authenticated HTTPS proxy.
import { resolve, dirname, join } from "node:path";
import { existsSync } from "node:fs";
import { timingSafeEqual } from "node:crypto";
const token = process.env.IMHOTEP_BRIDGE_TOKEN;
if (!token || token.length < 32)
  throw Error(
    "Defina IMHOTEP_BRIDGE_TOKEN com um segredo aleatório de pelo menos 32 caracteres",
  );
const expected = Buffer.from("Bearer " + token);
const binary = resolve(
  process.argv[2] ||
    join(
      import.meta.dir,
      "../..",
      process.platform === "win32" ? "Imhotep.exe" : "imhotep",
    ),
);
if (!existsSync(binary)) throw Error("Informe o executável nativo");
const data = resolve(
  process.env.IMHOTEP_DATA_DIR || join(dirname(binary), "data"),
);
const write = process.env.IMHOTEP_ALLOW_EDITS === "1";
const allowed = new Set([
  "list_projects",
  "describe_document",
  "get_document_tree",
  "get_node",
  "list_pages",
  "get_design_system",
  "design_skills",
  "render_frame",
  "compare_frames",
  "collab_state",
  "lint_design",
  "get_revision_history",
  "agent_cursor",
  "search_pinterest",
  ...(write
    ? [
        "create_project",
        "create_screen",
        "apply_patch",
        "design_jsx",
        "collab_merge",
      ]
    : []),
]);
const error = (id, message) =>
  Response.json({ id, jsonrpc: "2.0", error: { code: -32600, message } });
const server = Bun.serve({
  hostname: "127.0.0.1",
  port: Number(process.env.IMHOTEP_PORT ?? 4874),
  websocket: {
    maxPayloadLength: 1024,
    open(ws) {
      ws.subscribe(ws.data.room);
      ws.send(JSON.stringify({ type: "ready", peer: ws.data.peer }));
      ws.publish(
        ws.data.room,
        JSON.stringify({ type: "joined", peer: ws.data.peer }),
      );
    },
    message(ws, raw) {
      if (raw === "ping") ws.send("pong");
    },
    close(ws) {
      server.publish(
        ws.data.room,
        JSON.stringify({ type: "left", peer: ws.data.peer }),
      );
    },
  },
  idleTimeout: 40,
  maxRequestBodySize: 1024 * 1024,
  async fetch(req, listener) {
    const path = new URL(req.url).pathname;
    const room = path.match(/^\/rooms\/([a-zA-Z0-9_-]{1,100})$/)?.[1];
    if (!room && path != "/mcp") return new Response(null, { status: 404 });
    const actual = Buffer.from(req.headers.get("authorization") || "");
    if (actual.length !== expected.length || !timingSafeEqual(actual, expected))
      return new Response(null, {
        status: 401,
        headers: { "WWW-Authenticate": "Bearer" },
      });
    if (req.headers.has("origin")) return new Response(null, { status: 403 });
    if (room) {
      if (listener.upgrade(req, { data: { room, peer: crypto.randomUUID() } }))
        return;
      return new Response(null, { status: 400 });
    }
    if (req.method !== "POST")
      return new Response(null, { status: 405, headers: { Allow: "POST" } });
    const msg = await req.json().catch(() => null);
    if (!msg || msg.jsonrpc !== "2.0") return error(null, "JSON-RPC inválido");
    if (msg.id == null) return new Response(null, { status: 202 });
    if (
      !["initialize", "ping", "tools/list", "tools/call"].includes(
        msg.method,
      ) ||
      (msg.method === "tools/call" && !allowed.has(msg.params?.name))
    )
      return error(msg.id, "Operação indisponível");
    const child = Bun.spawn([binary, "--data-dir", data, "mcp"], {
      stdin: "pipe",
      stdout: "pipe",
      stderr: "ignore",
      env: { ...process.env, IMHOTEP_BRIDGE_TOKEN: "" },
    });
    const timer = setTimeout(() => child.kill(), 32000);
    try {
      child.stdin.write(JSON.stringify(msg) + "\n");
      child.stdin.end();
      const response = await new Response(child.stdout).json();
      if (response.result?.tools)
        response.result.tools = response.result.tools.filter((t) =>
          allowed.has(t.name),
        );
      if (
        msg.method === "tools/call" &&
        response.result &&
        !response.result.isError
      ) {
        const { name, arguments: args } = msg.params;
        if (
          args?.projectId &&
          typeof args.projectId === "string" &&
          [
            "collab_merge",
            "agent_cursor",
            "apply_patch",
            "design_jsx",
            "create_screen",
          ].includes(name)
        ) {
          server.publish(
            args.projectId,
            JSON.stringify({
              type:
                name === "agent_cursor"
                  ? "cursor"
                  : name === "design_jsx" && args.mode !== "commit"
                    ? "draft"
                    : "changed",
              author: args.author,
              nodeId: args.nodeId,
            }),
          );
        }
      }
      return Response.json(response);
    } catch {
      return error(msg.id, "Falha no motor nativo");
    } finally {
      clearTimeout(timer);
      await child.exited;
    }
  },
});
console.log(server.url.href + "mcp");
