import { request } from "./client.js";
import { bundle } from "./bundle.js";
import { lintDesign } from "../core/ai.js";
import { randomUUID } from "node:crypto";
export async function work(path, project, role, provider) {
  const author = process.env.IMHOTEP_AUTHOR || "worker-" + role;
  const tasks = project.document.studio?.tasks || [];
  const available = (t) =>
    t.role === role &&
    t.status === "open" &&
    (!t.dependsOn ||
      tasks.some((d) => d.id === t.dependsOn && d.status === "done"));
  const t =
    tasks.find(
      (t) => t.role === role && t.status === "working" && t.worker === author,
    ) || tasks.find(available);
  if (!t) return { message: "Nenhuma tarefa disponível" };
  if (!["designer", "developer", "reviewer"].includes(role))
    throw Error("Papel não suportado");
  if (
    role === "designer" &&
    !["codex", "claude", "opencode"].includes(provider)
  )
    throw Error("Escolha codex, claude ou opencode");
  const post = (type, result) =>
    request(path + "/operations", {
      baseRevision: project.revision,
      author,
      operationId: randomUUID(),
      operations: [{ type, id: t.id, result }],
    });
  const claimed = t.status === "open";
  if (claimed) {
    const event = await post("claim_task");
    project = { ...project, revision: event.revision };
  }
  let result;
  if (role === "designer") {
    const prompt = "[Imhotep " + t.id + "] " + t.text;
    const previous = (await request(path + "/sessions")).find(
      (s) => s.prompt === prompt && s.provider === provider,
    );
    if (
      claimed ||
      !previous ||
      ["failed", "cancelled"].includes(previous.status) ||
      (provider && process.env.IMHOTEP_RETRY === "1")
    ) {
      const session = await request(path + "/sessions", {
        prompt,
        provider,
        selectionId: t.nodeId,
      });
      return { task: t.id, session: session.id, status: session.status };
    }
    if (!["completed", "applied"].includes(previous.status))
      return { task: t.id, status: previous.status, session: previous.id };
    result = previous.message || "Sessão " + previous.id;
  } else if (role === "developer") {
    let node = project.document.nodes.find((n) => n.id === t.nodeId);
    while (node?.parentId)
      node = project.document.nodes.find((n) => n.id === node.parentId);
    const out = await bundle(project, node?.id);
    result = "Exportação local " + out.dir;
  } else {
    const { counts, issues } = lintDesign(project.document);
    result = JSON.stringify({ counts, issues: issues.slice(0, 5) });
  }
  await post("submit_task", result.slice(0, 3000));
  return { task: t.id, result, status: "review" };
}
