// Várias IAs no mesmo documento: presença, dono por tela (lease) e rebase
// automático de lotes que mexem em nós diferentes dos que mudaram.
import { studioActions } from "./studio.js";
import { AppError, assert } from "./document.js";

const ID = /^[\w-]{1,100}$/;

export class AgentPresence {
  constructor(ttlMs = 90_000) {
    this.ttlMs = ttlMs;
    this.agents = new Map(); // agentId -> {agentId, projectId, frameId, status, updatedAt}
    this.leases = new Map(); // `${projectId}:${frameId}` -> {projectId, frameId, agentId, expiresAt}
  }
  prune(now = Date.now()) {
    for (const [id, a] of this.agents)
      if (now - a.updatedAt > this.ttlMs) this.agents.delete(id);
    for (const [key, lease] of this.leases)
      if (lease.expiresAt <= now) this.leases.delete(key);
  }
  heartbeat({ agentId, projectId, frameId, status }, now = Date.now()) {
    assert(ID.test(agentId || ""), "agentId inválido");
    assert(ID.test(projectId || ""), "projectId inválido");
    if (frameId !== undefined) assert(ID.test(frameId), "frameId inválido");
    this.prune(now);
    const entry = {
      agentId,
      projectId,
      frameId,
      status: typeof status === "string" ? status.slice(0, 120) : undefined,
      updatedAt: now,
    };
    this.agents.set(agentId, entry);
    // Heartbeat do dono renova o lease da tela que ele está editando.
    if (frameId) {
      const lease = this.leases.get(`${projectId}:${frameId}`);
      if (lease?.agentId === agentId) lease.expiresAt = now + this.ttlMs;
    }
    return entry;
  }
  list(projectId, now = Date.now()) {
    this.prune(now);
    return {
      agents: [...this.agents.values()]
        .filter((a) => a.projectId === projectId)
        .sort((a, b) => b.updatedAt - a.updatedAt),
      leases: [...this.leases.values()].filter(
        (l) => l.projectId === projectId,
      ),
    };
  }
  claim({ agentId, projectId, frameId }, now = Date.now()) {
    assert(ID.test(agentId || ""), "agentId inválido");
    assert(ID.test(frameId || ""), "frameId inválido");
    this.prune(now);
    const key = `${projectId}:${frameId}`;
    const current = this.leases.get(key);
    if (current && current.agentId !== agentId)
      return {
        ok: false,
        owner: current.agentId,
        expiresAt: current.expiresAt,
      };
    const lease = { projectId, frameId, agentId, expiresAt: now + this.ttlMs };
    this.leases.set(key, lease);
    this.heartbeat({ agentId, projectId, frameId, status: "editando" }, now);
    return { ok: true, lease };
  }
  release({ agentId, projectId, frameId }, now = Date.now()) {
    this.prune(now);
    const key = `${projectId}:${frameId}`;
    const current = this.leases.get(key);
    if (!current) return { ok: true, released: false };
    if (current.agentId !== agentId)
      return {
        ok: false,
        owner: current.agentId,
        expiresAt: current.expiresAt,
      };
    this.leases.delete(key);
    return { ok: true, released: true };
  }
  ownerOf(projectId, frameId, now = Date.now()) {
    this.prune(now);
    return this.leases.get(`${projectId}:${frameId}`)?.agentId;
  }
}

// Frame raiz (tela) ao qual um nó pertence, seguindo parentId.
export function rootFrameOf(doc, nodeId) {
  const byId = new Map((doc.nodes || []).map((n) => [n.id, n]));
  let node = byId.get(nodeId);
  if (!node) return undefined;
  while (node.parentId && byId.has(node.parentId))
    node = byId.get(node.parentId);
  return node.type === "frame" ? node.id : undefined;
}

function descendants(doc, id) {
  const children = new Map();
  for (const n of doc.nodes || [])
    if (n.parentId)
      children.set(n.parentId, [...(children.get(n.parentId) || []), n.id]);
  const out = [];
  const queue = [id];
  while (queue.length) {
    const current = queue.pop();
    for (const child of children.get(current) || []) {
      out.push(child);
      queue.push(child);
    }
  }
  return out;
}

// IDs que um lote toca. Criar nó novo não toca o pai (outra IA pode estar
// editando o frame); apagar toca a subárvore inteira.
export function touchedIds(operations, doc) {
  const touched = new Set();
  for (const op of operations || []) {
    if (studioActions.includes(op.type)) {
      touched.add("project:studio");
      if (op.type.endsWith("theme")) touched.add("project:tokens");
    }
    switch (op.type) {
      case "create_node":
        if (op.node?.id) touched.add(op.node.id);
        break;
      case "update_node":
      case "reorder_node":
      case "normalize_path":
      case "create_component":
        if (op.id) touched.add(op.id);
        break;
      case "delete_node":
        if (op.id) {
          touched.add(op.id);
          for (const id of descendants(doc, op.id)) touched.add(id);
        }
        break;
      case "boolean_nodes":
        for (const id of op.ids || []) touched.add(id);
        if (op.id) touched.add(op.id);
        break;
      case "instantiate_component":
        if (op.parentId) touched.add(op.parentId);
        if (op.id) touched.add(op.id);
        if (op.componentId) touched.add(op.componentId);
        break;
      case "rename_project":
        touched.add("project:name");
        break;
      case "set_project_data":
        touched.add(`project:${op.field}`);
        break;
      case "rename_page":
      case "delete_page":
        touched.add("project:pages");
        break;
      default:
        touched.add(`project:${op.type}`);
    }
  }
  return touched;
}

const PROJECT_FIELDS = [
  "studio",
  "name",
  "pages",
  "tokens",
  "interactions",
  "animations",
  "fonts",
  "flows",
];

// O que mudou entre a revisão base do lote e o documento atual.
export function changedIds(base, current) {
  const changed = new Set();
  const baseNodes = new Map((base.nodes || []).map((n) => [n.id, n]));
  const currentNodes = new Map((current.nodes || []).map((n) => [n.id, n]));
  for (const [id, node] of currentNodes)
    if (JSON.stringify(baseNodes.get(id)) !== JSON.stringify(node))
      changed.add(id);
  for (const id of baseNodes.keys()) if (!currentNodes.has(id)) changed.add(id);
  for (const field of PROJECT_FIELDS)
    if (JSON.stringify(base[field]) !== JSON.stringify(current[field]))
      changed.add(`project:${field}`);
  return changed;
}

export function rebaseCheck(operations, base, current) {
  const touched = touchedIds(operations, base);
  const changed = changedIds(base, current);
  const conflicting = [...touched].filter((id) => changed.has(id));
  return { ok: conflicting.length === 0, conflicting };
}

export function assertLeaseAllows(presence, project, author, operations) {
  if (!operations) return;
  const frames = new Set();
  for (const op of operations) {
    const ids = [
      op.id,
      ...(op.ids || []),
      op.node?.parentId,
      op.parentId,
      op.componentId,
    ].filter(Boolean);
    for (const id of ids) {
      const frame = rootFrameOf(project.document, id);
      if (frame) frames.add(frame);
    }
  }
  for (const frameId of frames) {
    const owner = presence.ownerOf(project.id, frameId);
    if (owner && owner !== author)
      throw new AppError(
        `A tela ${frameId} está com o agente ${owner}. Peça a tela (claim_frame), trabalhe em outra ou proponha a edição.`,
        409,
      );
  }
}
