#!/usr/bin/env node
// Demo: três IAs trabalhando ao mesmo tempo no mesmo projeto.
// Suba o servidor (bun run start), rode `bun run demo:bots` e assista em /assistir.
import { randomUUID } from "node:crypto";
import { buildScreen } from "../src/core/ai.js";

const base = process.env.IMHOTEP_URL || "http://127.0.0.1:4173";
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function api(path, body) {
  const res = await fetch(`${base}${path}`, {
    method: body === undefined ? "GET" : "POST",
    headers: { "Content-Type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const data = await res.json();
  if (!res.ok) throw new Error(`${path}: ${JSON.stringify(data)}`);
  return data;
}

const bots = [
  {
    agentId: "montana",
    spec: {
      name: "Login",
      elements: [
        { kind: "spacer", height: 48 },
        { kind: "heading", text: "Bem-vindo de volta" },
        { kind: "text", text: "Entre para continuar usando o app." },
        { kind: "input", name: "Campo e-mail", text: "seu@email.com" },
        { kind: "input", name: "Campo senha", text: "Sua senha" },
        { kind: "button", text: "Entrar", fill: "#2563EB" },
      ],
    },
    tweaks: ["#1D4ED8", "#7C3AED", "#2563EB"],
  },
  {
    agentId: "codex",
    spec: {
      name: "Perfil",
      elements: [
        { kind: "spacer", height: 32 },
        { kind: "image", name: "Foto de capa", height: 150, fill: "#A7F3D0" },
        { kind: "heading", text: "Pedro Vitor" },
        { kind: "text", text: "Dev de IA aplicada · Unaí, MG" },
        { kind: "card", text: "BotContSantos\nAgentes na rotina do escritório." },
        { kind: "button", text: "Editar perfil", fill: "#059669" },
      ],
    },
    tweaks: ["#047857", "#0F766E", "#059669"],
  },
  {
    agentId: "claude",
    spec: {
      name: "Loja",
      elements: [
        { kind: "heading", text: "Discoteca" },
        { kind: "text", text: "Discos que você ganhou focando." },
        { kind: "image", name: "Capa do disco", height: 220, fill: "#FDE68A" },
        { kind: "card", text: "Vinil da sessão\n25 minutos de foco, um disco novo." },
        { kind: "button", text: "Ouvir agora", fill: "#D97706" },
      ],
    },
    tweaks: ["#B45309", "#EA580C", "#D97706"],
  },
];

const project = await api("/api/projects", { name: "Bots ao vivo" });
console.log(`Projeto ${project.id}`);
console.log(`Assista em ${base}/assistir?project=${project.id}`);

async function runBot(bot, delay) {
  await sleep(delay);
  const heartbeat = (frameId, status) =>
    api(`/api/projects/${project.id}/agents/heartbeat`, {
      agentId: bot.agentId,
      frameId,
      status,
    });
  await heartbeat(undefined, "chegando…");
  await sleep(700);

  // Cria a tela (rebase automático se outra IA editou no meio).
  let current = await api(`/api/projects/${project.id}`);
  const { frameId, operations } = buildScreen(bot.spec, current.document);
  await heartbeat(frameId, `criando a tela ${bot.spec.name}`);
  await api(`/api/projects/${project.id}/operations`, {
    baseRevision: current.revision,
    operationId: randomUUID(),
    author: bot.agentId,
    operations,
  });
  await api(`/api/projects/${project.id}/agents/claim`, {
    agentId: bot.agentId,
    frameId,
  });

  // Ajustes na própria tela, com a posse garantida pelo lease.
  for (const [i, fill] of bot.tweaks.entries()) {
    await sleep(1100);
    current = await api(`/api/projects/${project.id}`);
    const button = current.document.nodes.find(
      (n) => n.parentId === frameId && n.semanticTag === "button",
    );
    await heartbeat(frameId, `ajustando cor do botão (${i + 1}/${bot.tweaks.length})`);
    await api(`/api/projects/${project.id}/operations`, {
      baseRevision: current.revision,
      operationId: randomUUID(),
      author: bot.agentId,
      operations: [{ type: "update_node", id: button.id, changes: { fill } }],
    });
  }

  await heartbeat(frameId, "revisando com lint…");
  await sleep(900);
  await heartbeat(frameId, "pronto ✓");
  await api(`/api/projects/${project.id}/agents/release`, {
    agentId: bot.agentId,
    frameId,
  });
}

await Promise.all(bots.map((bot, i) => runBot(bot, i * 900)));
const final = await api(`/api/projects/${project.id}`);
console.log(`Pronto: revisão ${final.revision}, ${final.document.nodes.length} nós.`);
