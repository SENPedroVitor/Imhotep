#!/usr/bin/env node
// MCP stdio adapter: newline-delimited JSON-RPC, all writes use the server API.
import { createInterface } from "node:readline";
import { request, baseUrl } from "../cli/client.js";
import { describeDocument, lintDesign } from "../core/ai.js";
const projectSchema = {
  type: "string",
  description: "ID do projeto autorizado neste servidor local",
};
import { plan } from "../core/studio.js";
const tools = [
  {
    name: "get_studio",
    description:
      "Comentários e tarefas de todos os agentes, temas e conexões React. Use apply_patch com comment {id,nodeId,text}, resolve_comment {id}, task {id,role,text,nodeId}, claim_task {id}, submit_task {id,result}, review_task {id,approve}, define_theme {id,values}, use_theme {id}, connect_code {id,name,from,props}. O autor que assume entrega e outro revisa.",
    inputSchema: {
      type: "object",
      properties: { projectId: projectSchema },
      required: ["projectId"],
      additionalProperties: false,
    },
  },
  {
    name: "plan_work",
    description:
      "Kendrick cria tarefas sequenciais para designer, developer e reviewer. Consulte get_studio para assumir as tarefas.",
    inputSchema: {
      type: "object",
      properties: {
        projectId: projectSchema,
        nodeId: { type: "string" },
        brief: { type: "string" },
        baseRevision: { type: "integer" },
        author: { type: "string" },
        operationId: { type: "string", maxLength: 95 },
      },
      required: [
        "projectId",
        "nodeId",
        "brief",
        "baseRevision",
        "author",
        "operationId",
      ],
      additionalProperties: false,
    },
  },
  {
    name: "compare_revision",
    description: "Compara a revisão selecionada à atual.",
    inputSchema: {
      type: "object",
      properties: {
        projectId: projectSchema,
        from: { type: "integer", minimum: 0 },
      },
      required: ["projectId", "from"],
      additionalProperties: false,
    },
  },

  {
    name: "get_design_system",
    description:
      "Lista componentes reutilizáveis, variantes e tokens. Em create_screen use {componentId} em elements ou referências $id em fill, color, background, fontSize, gap e padding. Use apply_patch com create_component (id), instantiate_component (componentId,id,x,y) ou set_project_data (field: tokens, value: lista completa de {id,name,type: color|number|string,value}).",
    inputSchema: {
      type: "object",
      properties: { projectId: projectSchema },
      required: ["projectId"],
      additionalProperties: false,
    },
  },
  {
    name: "create_project",
    description:
      "Cria um projeto persistido no Imhotep a pedido do usuário; devolve ID, revisão e documento.",
    inputSchema: {
      type: "object",
      properties: { name: { type: "string" }, document: { type: "object" } },
      required: ["name"],
      additionalProperties: false,
    },
  },
  {
    name: "get_node",
    description:
      "Consulta um nó e seus filhos diretos no documento persistido.",
    inputSchema: {
      type: "object",
      properties: { projectId: projectSchema, nodeId: { type: "string" } },
      required: ["projectId", "nodeId"],
      additionalProperties: false,
    },
  },
  {
    name: "export_code",
    description:
      "Exporta protótipo HTML semântico responsivo com motion, React/TSX ou Tailwind/TSX. React e Tailwind exportam componentes visuais com auto layout e constraints; interações executáveis ficam no HTML.",
    inputSchema: {
      type: "object",
      properties: {
        projectId: projectSchema,
        format: { type: "string", enum: ["html", "react", "tailwind"] },
        frameId: {
          type: "string",
          description:
            "Frame ou componente a exportar. HTML usa frames raiz; React/Tailwind também exportam componentes internos.",
        },
      },
      required: ["projectId", "format"],
      additionalProperties: false,
    },
  },
  ...[
    "list_pages",
    "get_prototype_graph",
    "get_animation_timeline",
    "list_assets",
  ].map((name) => ({
    name,
    description: {
      list_pages: "Lista páginas do projeto",
      get_prototype_graph: "Consulta conexões e transições persistidas",
      get_animation_timeline: "Consulta animações e keyframes persistidos",
      list_assets: "Lista imagens, vetores, ícones e fontes locais",
    }[name],
    inputSchema: {
      type: "object",
      properties: { projectId: projectSchema },
      required: ["projectId"],
      additionalProperties: false,
    },
  })),

  {
    name: "describe_document",
    description:
      "Resumo compacto do documento para contexto do agente: páginas, frames raiz, contagem de nós, textos e tokens. Use antes de editar; é mais barato que get_document_tree.",
    inputSchema: {
      type: "object",
      properties: { projectId: projectSchema },
      required: ["projectId"],
      additionalProperties: false,
    },
  },
  {
    name: "lint_design",
    description:
      "Crítica determinística do design: contraste WCAG de textos, nós fora do pai, textos sobrepostos ou vazios, fonte abaixo de 10px, alvo de toque abaixo de 40px e nomes genéricos. Rode depois de editar e corrija os erros.",
    inputSchema: {
      type: "object",
      properties: { projectId: projectSchema },
      required: ["projectId"],
      additionalProperties: false,
    },
  },
  {
    name: "create_screen",
    description:
      "Cria uma tela de alto nível com elementos editáveis. Kinds legados (heading, text, button, input, card, image, divider, spacer) continuam funcionando. Combine row (larguras fixas opcionais e resto flexível), column, grid (columns) e table (headers, rows, columnWidths, rowHeight) recursivamente em elements. Grupos admitem componente reutilizável com component:true. Informe pageId para escolher página; omita height para ajustar ao conteúdo composto. Use get_design_system, render_frame, lint_design e apply_patch. Limite: 200 operações e 10 níveis.",
    inputSchema: {
      type: "object",
      $defs: {
        spacing: {
          anyOf: [
            { type: "number", minimum: 0 },
            { type: "string", pattern: "^[$]" },
          ],
        },
        cell: { anyOf: [{ type: "string" }, { type: "number" }] },
        element: {
          type: "object",
          properties: {
            kind: {
              enum: [
                "heading",
                "text",
                "button",
                "input",
                "card",
                "image",
                "divider",
                "spacer",
                "row",
                "column",
                "grid",
                "table",
              ],
            },
            name: { type: "string" },
            text: { type: "string" },
            width: {
              type: "number",
              minimum: 1,
              description: "Largura fixa de filho em row.",
            },
            height: { type: "number", minimum: 1 },
            minHeight: { type: "number", minimum: 1 },
            fill: { type: "string" },
            background: { type: "string" },
            color: { type: "string" },
            fontSize: { $ref: "#/$defs/spacing" },
            radius: { type: "number", minimum: 0 },
            padding: { $ref: "#/$defs/spacing" },
            gap: { $ref: "#/$defs/spacing" },
            columns: { type: "integer", minimum: 1, maximum: 24 },
            component: { type: "boolean" },
            componentId: { type: "string" },
            variant: { type: "string" },
            semanticTag: { type: "string" },
            elements: {
              type: "array",
              items: { $ref: "#/$defs/element" },
              minItems: 1,
            },
            headers: {
              type: "array",
              items: { $ref: "#/$defs/cell" },
              minItems: 1,
              maxItems: 24,
            },
            rows: {
              type: "array",
              items: { type: "array", items: { $ref: "#/$defs/cell" } },
              minItems: 1,
              maxItems: 100,
            },
            columnWidths: {
              type: "array",
              items: {
                anyOf: [{ type: "number", minimum: 1 }, { type: "null" }],
              },
            },
            rowHeight: { type: "number", minimum: 1 },
            headerFill: { type: "string" },
          },
        },
      },
      properties: {
        projectId: projectSchema,
        baseRevision: { type: "integer", minimum: 0 },
        operationId: { type: "string" },
        author: { type: "string" },
        spec: {
          type: "object",
          required: ["elements"],
          properties: {
            name: { type: "string" },
            pageId: { type: "string" },
            width: { type: "number", minimum: 1 },
            height: { type: "number", minimum: 1 },
            radius: { type: "number", minimum: 0 },
            background: { type: "string" },
            padding: { $ref: "#/$defs/spacing" },
            gap: { $ref: "#/$defs/spacing" },
            tokens: { type: "array", items: { type: "object" } },
            elements: {
              type: "array",
              items: { $ref: "#/$defs/element" },
              minItems: 1,
            },
          },
        },
      },
      required: ["projectId", "baseRevision", "operationId", "author", "spec"],
      additionalProperties: false,
    },
  },
  {
    name: "list_agents",
    description:
      "Lista IAs online no projeto e qual tela (frame) cada uma está editando, com leases ativos. Consulte antes de pegar uma tela.",
    inputSchema: {
      type: "object",
      properties: { projectId: projectSchema },
      required: ["projectId"],
      additionalProperties: false,
    },
  },
  {
    name: "claim_frame",
    description:
      "Pega a posse de uma tela para editar sem outra IA mexer nela. Lease de 90s, renovado pelo heartbeat. Se outra IA já é dona, devolve 409 com o dono: trabalhe em outra tela ou proponha.",
    inputSchema: {
      type: "object",
      properties: {
        projectId: projectSchema,
        agentId: { type: "string" },
        frameId: { type: "string" },
      },
      required: ["projectId", "agentId", "frameId"],
      additionalProperties: false,
    },
  },
  {
    name: "release_frame",
    description: "Solta a posse de uma tela ao terminar de editar.",
    inputSchema: {
      type: "object",
      properties: {
        projectId: projectSchema,
        agentId: { type: "string" },
        frameId: { type: "string" },
      },
      required: ["projectId", "agentId", "frameId"],
      additionalProperties: false,
    },
  },
  {
    name: "agent_heartbeat",
    description:
      "Anuncia presença: quem você é, em qual tela está e o que está fazendo. Renova seu lease. Chame ao começar e a cada ~30s enquanto trabalha.",
    inputSchema: {
      type: "object",
      properties: {
        projectId: projectSchema,
        agentId: { type: "string" },
        frameId: { type: "string" },
        status: { type: "string" },
      },
      required: ["projectId", "agentId"],
      additionalProperties: false,
    },
  },
  {
    name: "list_projects",
    description: "Lista projetos persistidos no servidor",
    inputSchema: {
      type: "object",
      properties: {},
      additionalProperties: false,
    },
  },
  {
    name: "get_document_tree",
    description: "Consulta documento e revisão atual",
    inputSchema: {
      type: "object",
      properties: { projectId: projectSchema },
      required: ["projectId"],
      additionalProperties: false,
    },
  },
  {
    name: "get_revision_history",
    description: "Consulta autoria e revisões",
    inputSchema: {
      type: "object",
      properties: { projectId: projectSchema },
      required: ["projectId"],
      additionalProperties: false,
    },
  },
  {
    name: "render_frame",
    description: "Renderiza documento ou frame em SVG ou PNG sem navegador",
    inputSchema: {
      type: "object",
      properties: {
        projectId: projectSchema,
        frameId: { type: "string" },
        format: { type: "string", enum: ["svg", "png"] },
      },
      required: ["projectId"],
      additionalProperties: false,
    },
  },
  {
    name: "apply_patch",
    description:
      "Aplica lote transacional. Exige revisão atual, autoria e ID idempotente. Operações: create_node {node}, update_node {id,changes}, delete_node {id}, rename_project {name}, boolean_nodes {ids,id,operation:unite|subtract|intersect|exclude}, normalize_path {id}, set_project_data {field:pages|tokens|interactions|animations|fonts|flows,value}, create_component {id}, instantiate_component {componentId,id,parentId,pageId,x,y}, reorder_node {id,index}, rename_page {id,name}, delete_page {id}.",
    inputSchema: {
      type: "object",
      properties: {
        projectId: projectSchema,
        baseRevision: { type: "integer", minimum: 0 },
        operationId: { type: "string" },
        author: { type: "string" },
        operations: {
          type: "array",
          minItems: 1,
          maxItems: 200,
          items: { type: "object" },
        },
      },
      required: [
        "projectId",
        "baseRevision",
        "operationId",
        "author",
        "operations",
      ],
      additionalProperties: false,
    },
  },
  {
    name: "restore_revision",
    description: "Restaura snapshot como nova revisão preservando histórico",
    inputSchema: {
      type: "object",
      properties: {
        projectId: projectSchema,
        baseRevision: { type: "integer" },
        restoreRevision: { type: "integer" },
        operationId: { type: "string" },
        author: { type: "string" },
      },
      required: [
        "projectId",
        "baseRevision",
        "restoreRevision",
        "operationId",
        "author",
      ],
      additionalProperties: false,
    },
  },
];
async function call(name, args) {
  const tool = tools.find((t) => t.name === name);
  if (!tool) throw new Error("Ferramenta desconhecida");
  if (!args || typeof args !== "object" || Array.isArray(args))
    throw new Error("Argumentos inválidos");
  for (const k of tool.inputSchema.required ?? [])
    if (!(k in args)) throw new Error(`Falta ${k}`);
  for (const k of Object.keys(args))
    if (!(k in tool.inputSchema.properties))
      throw new Error(`Argumento inválido: ${k}`);
  const path = `/api/projects/${encodeURIComponent(args.projectId)}`;
  const reply = (data) => ({
    content: [{ type: "text", text: JSON.stringify(data) }],
  });
  const { projectId, ...body } = args;
  if (name === "get_studio") {
    const p = await request(path);
    return reply({ revision: p.revision, ...p.document.studio });
  }
  if (name === "compare_revision")
    return reply(
      await request(path + "/compare?from=" + encodeURIComponent(args.from)),
    );
  if (name === "plan_work") {
    const { nodeId, brief, ...meta } = body;
    const operations = plan(nodeId, brief, meta.operationId);
    const event = await request(path + "/operations", { ...meta, operations });
    return reply({
      revision: event.revision,
      tasks: operations.map((o) => o.id),
    });
  }

  if (name === "create_screen")
    return reply(await request(path + "/screens", body));
  if (name === "list_agents") return reply(await request(path + "/agents"));
  const actions = new Map([
    ["agent_heartbeat", "heartbeat"],
    ["claim_frame", "claim"],
    ["release_frame", "release"],
  ]);
  if (actions.has(name))
    return reply(await request(path + "/agents/" + actions.get(name), body));
  if (
    [
      "get_node",
      "get_design_system",
      "describe_document",
      "lint_design",
    ].includes(name)
  ) {
    const { document, revision } = await request(path);
    if (name === "get_node") {
      const node = document.nodes.find((n) => n.id === args.nodeId);
      if (!node) throw new Error("Nó não encontrado");
      return reply({
        revision,
        node,
        children: document.nodes.filter((n) => n.parentId === node.id),
      });
    }
    if (name === "get_design_system")
      return reply({
        revision,
        tokens: document.tokens,
        components: document.nodes.filter((n) => n.componentMain),
      });
    return reply({
      revision,
      ...(name === "lint_design"
        ? lintDesign(document)
        : describeDocument(document)),
    });
  }
  if (name === "create_project")
    return {
      content: [
        {
          type: "text",
          text: JSON.stringify(await request("/api/projects", args)),
        },
      ],
    };
  if (name === "export_code") {
    if (!["html", "react", "tailwind"].includes(args.format))
      throw new Error("Formato inválido");
    const query = new URLSearchParams({ format: args.format });
    if (args.frameId) query.set("frame", args.frameId);
    const response = await fetch(`${baseUrl()}${path}/code?${query}`);
    if (!response.ok) throw new Error((await response.json()).error);
    return { content: [{ type: "text", text: await response.text() }] };
  }
  if (name === "list_projects")
    return {
      content: [
        { type: "text", text: JSON.stringify(await request("/api/projects")) },
      ],
    };
  if (name === "render_frame") {
    const query = new URLSearchParams({ format: args.format || "svg" });
    if (args.frameId) query.set("frame", args.frameId);
    const res = await fetch(`${baseUrl()}${path}/render?${query}`);
    if (!res.ok) throw new Error((await res.json()).error);
    if (args.format === "png")
      return {
        content: [
          {
            type: "image",
            data: Buffer.from(await res.arrayBuffer()).toString("base64"),
            mimeType: "image/png",
          },
        ],
      };
    return { content: [{ type: "text", text: await res.text() }] };
  }
  if (
    [
      "list_pages",
      "get_prototype_graph",
      "get_animation_timeline",
      "list_assets",
    ].includes(name)
  ) {
    const { document } = await request(path);
    const value =
      name === "list_pages"
        ? document.pages
        : name === "get_prototype_graph"
          ? { flows: document.flows, interactions: document.interactions }
          : name === "get_animation_timeline"
            ? document.animations
            : {
                nodes: document.nodes.filter((n) =>
                  ["image", "path", "icon"].includes(n.type),
                ),
                fonts: (document.fonts || []).map(({ data, ...font }) => font),
              };
    return { content: [{ type: "text", text: JSON.stringify(value) }] };
  }
  let result;
  if (name === "get_document_tree") result = await request(path);
  if (name === "get_revision_history")
    result = await request(`${path}/history`);
  if (name === "apply_patch" || name === "restore_revision") {
    const { projectId, ...body } = args;
    result = await request(
      `${path}/${name === "apply_patch" ? "operations" : "restore"}`,
      body,
    );
  }
  return { content: [{ type: "text", text: JSON.stringify(result) }] };
}
const lines = createInterface({ input: process.stdin, crlfDelay: Infinity });
for await (const line of lines) {
  let msg;
  try {
    msg = JSON.parse(line);
    if (msg.id === undefined) continue;
    let result;
    if (msg.method === "initialize") {
      const version = msg.params?.protocolVersion;
      result = {
        protocolVersion: ["2024-11-05", "2025-03-26", "2025-06-18"].includes(
          version,
        )
          ? version
          : "2025-06-18",
        capabilities: { tools: {} },
        serverInfo: { name: "imhotep", version: "0.6.0" },
        instructions:
          "Imhotep é um editor de design operado só por IA: não há interface humana. Fluxo: list_projects ou create_project, get_design_system e describe_document para contexto, create_screen para telas novas ou apply_patch para ajustes, render_frame para olhar o resultado, lint_design para criticar e corrigir, export_code para entregar. Com várias IAs: agent_heartbeat para anunciar presença, list_agents para ver quem está onde, claim_frame para pegar uma tela e release_frame ao soltar; lotes em nós diferentes sofrem rebase automático, mesmo nó vira conflito. Toda escrita exige baseRevision atual, operationId único e author.",
      };
    } else if (msg.method === "ping") result = {};
    else if (msg.method === "tools/list") result = { tools };
    else if (msg.method === "tools/call") {
      try {
        result = await call(msg.params.name, msg.params.arguments ?? {});
      } catch (e) {
        result = {
          isError: true,
          content: [{ type: "text", text: e.message }],
        };
      }
    } else {
      process.stdout.write(
        JSON.stringify({
          jsonrpc: "2.0",
          id: msg.id,
          error: { code: -32601, message: "Método desconhecido" },
        }) + "\n",
      );
      continue;
    }
    process.stdout.write(
      JSON.stringify({ jsonrpc: "2.0", id: msg.id, result }) + "\n",
    );
  } catch (e) {
    process.stdout.write(
      JSON.stringify({
        jsonrpc: "2.0",
        id: msg?.id ?? null,
        error: { code: -32700, message: "JSON-RPC inválido" },
      }) + "\n",
    );
  }
}
