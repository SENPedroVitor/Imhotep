// Espectador ao vivo: só assiste. Quem edita são os bots, via MCP/CLI.
import { renderSvg } from "/renderer.js";

const params = new URLSearchParams(location.search);
const stage = document.querySelector("#stage");
const framesEl = document.querySelector("#frames");
const botsEl = document.querySelector("#bots");
const feedEl = document.querySelector("#feed");
const agentListEl = document.querySelector("#agent-list");

const COLORS = ["#38bdf8", "#34d399", "#fbbf24", "#f472b6", "#a78bfa", "#fb7185"];
const KNOWN = { montana: "#38bdf8", codex: "#34d399", claude: "#fbbf24" };
const colorFor = (agentId) => {
  if (KNOWN[agentId]) return KNOWN[agentId];
  let hash = 0;
  for (const ch of agentId) hash = (hash * 31 + ch.charCodeAt(0)) >>> 0;
  return COLORS[hash % COLORS.length];
};
const robotFace = (color) => `
  <svg width="26" height="26" viewBox="0 0 24 24" fill="none">
    <rect x="4" y="8" width="16" height="11" rx="3" fill="#0b0e16"/>
    <circle cx="9" cy="13" r="1.8" fill="${color}"/>
    <circle cx="15" cy="13" r="1.8" fill="${color}"/>
    <path d="M12 8V4" stroke="#0b0e16" stroke-width="2" stroke-linecap="round"/>
    <circle cx="12" cy="3.4" r="1.6" fill="#0b0e16"/>
  </svg>`;

let projectId = params.get("project");
let document_ = null;
let agents = [];
let leases = [];

async function json(path) {
  const res = await fetch(path);
  if (!res.ok) throw new Error(`${path}: ${res.status}`);
  return res.json();
}

function rootFrames() {
  const nodes = document_?.nodes || [];
  const roots = nodes.filter((n) => n.type === "frame" && !n.parentId);
  const withContent = roots.filter((f) => nodes.some((n) => n.parentId === f.id));
  return withContent.length ? withContent : roots;
}

function renderFrames() {
  const frames = rootFrames();
  document.querySelector("#empty").style.display = frames.length ? "none" : "";
  framesEl.innerHTML = frames
    .map((frame) => {
      const scale = Math.min(
        340 / frame.width,
        (stage.clientHeight - 170) / frame.height,
        1,
      );
      const lease = leases.find((l) => l.frameId === frame.id);
      return `<div class="frame-card ${lease ? "owned" : ""}" data-frame="${frame.id}">
        <div class="label"><span>${frame.name}</span>
        <span class="owner" style="background:${lease ? colorFor(lease.agentId) : "transparent"}">${lease ? lease.agentId : ""}</span></div>
        <div class="canvas" style="width:${Math.round(frame.width * scale)}px">${renderSvg(document_, frame.id).replace(
          /width="\d+" height="\d+"/,
          `width="${Math.round(frame.width * scale)}" height="${Math.round(frame.height * scale)}"`,
        )}</div>
      </div>`;
    })
    .join("");
  positionBots();
}

function frameCard(frameId) {
  return framesEl.querySelector(`[data-frame="${CSS.escape(frameId)}"]`);
}

function positionBots() {
  const stageRect = stage.getBoundingClientRect();
  for (const bot of botsEl.children) {
    const frameId = bot.dataset.frame;
    const card = frameId && frameCard(frameId);
    let x = 30;
    let y = 30;
    if (card) {
      const rect = card.getBoundingClientRect();
      x = rect.left - stageRect.left + stage.scrollLeft + rect.width / 2 - 23;
      y = rect.top - stageRect.top + stage.scrollTop - 18;
    }
    bot.style.transform = `translate(${x}px, ${y}px)`;
  }
}

function renderAgents() {
  agentListEl.innerHTML = agents.length
    ? agents
        .map((a) => {
          const frame = rootFrames().find((f) => f.id === a.frameId);
          return `<li><span class="swatch" style="background:${colorFor(a.agentId)}"></span>
            <span><b>${a.agentId}</b><small>${a.status || "online"}${frame ? ` · ${frame.name}` : ""}</small></span></li>`;
        })
        .join("")
    : "<li><small>Nenhum bot online agora.</small></li>";

  const seen = new Set();
  for (const agent of agents) {
    seen.add(agent.agentId);
    let bot = botsEl.querySelector(`[data-agent="${CSS.escape(agent.agentId)}"]`);
    if (!bot) {
      bot = document.createElement("div");
      bot.className = "bot";
      bot.dataset.agent = agent.agentId;
      bot.innerHTML = `<div class="face" style="background:${colorFor(agent.agentId)}">${robotFace(colorFor(agent.agentId))}</div>
        <div class="name" style="background:${colorFor(agent.agentId)}">${agent.agentId}</div>
        <div class="status"></div>`;
      botsEl.append(bot);
    }
    bot.dataset.frame = agent.frameId || "";
    bot.querySelector(".status").textContent = agent.status || "";
    bot.querySelector(".status").style.display = agent.status ? "" : "none";
  }
  for (const bot of [...botsEl.children])
    if (!seen.has(bot.dataset.agent)) bot.remove();
  positionBots();
}

function feed(author, text) {
  const li = document.createElement("li");
  li.style.borderColor = colorFor(author);
  li.innerHTML = `<b>${author}</b> ${text}<small>${new Date().toLocaleTimeString("pt-BR")}</small>`;
  feedEl.prepend(li);
  while (feedEl.children.length > 30) feedEl.lastChild.remove();
}

async function refreshPresence() {
  try {
    const data = await json(`/api/projects/${projectId}/agents`);
    agents = data.agents;
    leases = data.leases;
    renderAgents();
    renderFrames();
  } catch {}
}

async function load() {
  if (!projectId) {
    const projects = await json("/api/projects");
    projectId = projects[0]?.id;
    if (!projectId) {
      document.querySelector("#project-name").textContent = "nenhum projeto ainda";
      return;
    }
  }
  const project = await json(`/api/projects/${projectId}`);
  document_ = project.document;
  document.querySelector("#project-name").textContent = project.document.name;
  document.querySelector("#revision").textContent = `rev ${project.revision}`;
  renderFrames();
  await refreshPresence();

  const events = new EventSource(`/api/projects/${projectId}/events`);
  events.onmessage = (message) => {
    const event = JSON.parse(message.data);
    if (event.document) document_ = event.document;
    document.querySelector("#revision").textContent = `rev ${event.revision}`;
    renderFrames();
    const agent = agents.find((a) => a.agentId === event.author);
    const card = agent?.frameId && frameCard(agent.frameId);
    if (card) {
      card.style.setProperty("--flash", colorFor(event.author));
      card.classList.add("flash");
      setTimeout(() => card.classList.remove("flash"), 900);
    }
    feed(
      event.author,
      `editou (rev ${event.revision}${event.rebasedFrom !== undefined ? `, rebase de ${event.rebasedFrom}` : ""})`,
    );
    refreshPresence();
  };
  setInterval(refreshPresence, 1500);
  addEventListener("resize", () => renderFrames());
}

load().catch((e) => {
  document.querySelector("#project-name").textContent = `erro: ${e.message}`;
});
