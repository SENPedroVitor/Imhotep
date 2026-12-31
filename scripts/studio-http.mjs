// Local streamable HTTP adapter. Only publish behind a separately authenticated HTTPS proxy.
import { resolve, dirname, join } from "node:path";
import { existsSync } from "node:fs";
import { timingSafeEqual } from "node:crypto";
import { oauth } from "./bridge-auth.mjs";
const provider = oauth(process.env);
const token = process.env.IMHOTEP_BRIDGE_TOKEN;
if (!provider && (!token || token.length < 32))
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
const permissions = (write) =>
  new Set([
    "list_projects",
    "describe_document",
    "get_document_tree",
    "get_node",
    "list_pages",
    "get_design_system",
    "get_studio",
    "export_code",
    "get_prototype_graph",
    "get_animation_timeline",
    "compare_revision",
    "list_avatar_presets",
    "export_avatar",
    "render_avatar",
    "design_skills",
    "render_frame",
    "compare_frames",
    "collab_state",
    "get_active_canvas",
    "lint_design",
    "review_layout",
    "verify_react",
    "get_revision_history",
    "agent_cursor",
    "search_pinterest",
    ...(write
      ? [
          "create_project",
          "design_memory",
          "studio_review",
          "design_branch",
          "layout_grid",
          "apply_extension",
          "frame_claim",
          "browser_view",
          "capture_moodboard",
          "repair_text",
          "edit_vector",
          "copy_component",
          "create_avatar",
          "update_avatar",
          "import_avatar",
          "restore_revision",
          "draw_on_canvas",
          "deliver_screen",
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
    if (
      provider &&
      [
        "/.well-known/oauth-protected-resource",
        "/.well-known/oauth-protected-resource/mcp",
      ].includes(path)
    )
      return Response.json(provider.info);
    const room = path.match(/^\/rooms\/([a-zA-Z0-9_-]{1,100})$/)?.[1];
    if (!room && path != "/mcp") return new Response(null, { status: 404 });
    const header = req.headers.get("authorization") || "";
    const actual = Buffer.from(header);
    const grant = provider
      ? await provider.authorize(header)
      : actual.length === expected.length && timingSafeEqual(actual, expected)
        ? { write: true }
        : null;
    if (!grant)
      return new Response(null, {
        status: 401,
        headers: {
          "WWW-Authenticate": provider
            ? 'Bearer resource_metadata="' +
              provider.metadata +
              '", scope="imhotep:read' +
              (write ? " imhotep:write" : "") +
              '"'
            : "Bearer",
        },
      });
    const allowed = permissions(write && grant.write);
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
      return error(msg.id, "Operação indisponível com estas permissões");
    const child = Bun.spawn([binary, "--data-dir", data, "mcp"], {
      stdin: "pipe",
      stdout: "pipe",
      stderr: "ignore",
      env: { ...process.env, IMHOTEP_BRIDGE_TOKEN: "" },
    });
    const visual = ["deliver_screen", "verify_react", "studio_review"].includes(
      msg.params?.name,
    );
    if (visual) listener.timeout(req, 130);
    const timer = setTimeout(() => child.kill(), visual ? 120000 : 32000);
    try {
      child.stdin.write(JSON.stringify(msg) + "\n");
      child.stdin.end();
      const response = await new Response(child.stdout).json();
      if (provider && response.result?.capabilities)
        response.result.instructions +=
          " Acesso OAuth limitado pelas permissões concedidas.";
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
            "draw_on_canvas",
            "deliver_screen",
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
      if (response.result?.tools) {
        for (const tool of response.result.tools) {
          const edit = !permissions(false).has(tool.name);
          tool.annotations = {
            readOnlyHint:
              !edit &&
              !["agent_cursor", "search_pinterest"].includes(tool.name),
            destructiveHint: [
              "apply_patch",
              "collab_merge",
              "restore_revision",
              "update_avatar",
            ].includes(tool.name),
            openWorldHint: [
              "browser_view",
              "search_pinterest",
              "capture_moodboard",
            ].includes(tool.name),
          };
          if (provider)
            tool.securitySchemes = [
              {
                type: "oauth2",
                scopes: edit
                  ? ["imhotep:read", "imhotep:write"]
                  : ["imhotep:read"],
              },
            ];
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
