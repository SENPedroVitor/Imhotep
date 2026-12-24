// Headless clients only. Never put a bridge credential in a browser bundle.
export function studio(endpoint, token) {
  const url = new URL(endpoint);
  if (
    url.protocol !== "https:" &&
    !(
      url.protocol === "http:" &&
      ["localhost", "127.0.0.1"].includes(url.hostname)
    )
  )
    throw Error("Use HTTPS fora do computador local");
  if (!token) throw Error("Token obrigatório");
  let id = 0;
  async function rpc(method, params) {
    const requestId = ++id;
    const response = await fetch(url, {
      method: "POST",
      redirect: "error",
      headers: {
        authorization: "Bearer " + token,
        "content-type": "application/json",
        accept: "application/json, text/event-stream",
      },
      body: JSON.stringify({ jsonrpc: "2.0", id: requestId, method, params }),
      signal: AbortSignal.timeout(40000),
    });
    if (!response.ok) throw Error("Ponte MCP HTTP " + response.status);
    const body = await response.json();
    if (body.id !== requestId || body.error)
      throw Error(body.error?.message || "ID MCP incorreto");
    return body.result;
  }
  async function call(name, args = {}) {
    const result = await rpc("tools/call", { name, arguments: args });
    const content = result.content[0];
    if (result.isError) throw Error(content.text);
    if (content.type === "image") return content;
    try {
      return JSON.parse(content.text);
    } catch {
      return content.text;
    }
  }
  return {
    call,
    async connect() {
      await rpc("initialize", {
        protocolVersion: "2025-06-18",
        capabilities: {},
        clientInfo: { name: "imhotep-sdk", version: "1" },
      });
      return (await rpc("tools/list", {})).tools.map((t) => t.name);
    },
    active: () => call("get_active_canvas"),
    draw: (
      { projectId, pageId, sessionId, baseRevision },
      jsx,
      author,
      operationId = crypto.randomUUID(),
    ) =>
      call("draw_on_canvas", {
        projectId,
        pageId,
        sessionId,
        baseRevision,
        jsx,
        operationId,
        author,
      }),
    render: ({ projectId, frameId }) =>
      call("render_frame", { projectId, frameId }),
  };
}
