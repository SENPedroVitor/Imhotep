const vscode = require("vscode");
const base = "http://127.0.0.1:4173";
async function api(path, body) {
  const response = await fetch(base + "/api/projects" + path, {
    redirect: "error",
    ...(body
      ? {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify(body),
        }
      : {}),
  });
  if (!response.ok) throw Error("Imhotep HTTP " + response.status);
  return response.json();
}
const filters = { Imhotep: ["imhotep"] };
exports.activate = (context) => {
  const register = (name, fn) =>
    context.subscriptions.push(
      vscode.commands.registerCommand("imhotep." + name, async (uri) => {
        try {
          await fn(uri);
        } catch (e) {
          vscode.window.showErrorMessage("Imhotep • " + e.message);
        }
      }),
    );
  register("open", async (uri) => {
    const file =
      uri ||
      (
        await vscode.window.showOpenDialog({ filters, canSelectMany: false })
      )?.[0];
    if (!file) return;
    const data = JSON.parse(
      Buffer.from(await vscode.workspace.fs.readFile(file)).toString("utf8"),
    );
    if (data.format !== "imhotep" || data.version !== 1 || !data.document)
      throw Error("Documento inválido");
    const { id } = await api("", {
      document: data.document,
      name: data.document.name,
    });
    await vscode.env.openExternal(
      vscode.Uri.parse(base + "/assistir?project=" + encodeURIComponent(id)),
    );
  });
  register("save", async () => {
    const project = await vscode.window.showQuickPick(
      (await api("")).map((p) => ({ label: p.name, description: p.id })),
    );
    if (!project) return;
    const file = await vscode.window.showSaveDialog({ filters });
    if (!file) return;
    if (!file.path.endsWith(".imhotep")) throw Error("Use .imhotep");
    const { document } = await api(
      "/" + encodeURIComponent(project.description),
    );
    const json = JSON.stringify(
      { format: "imhotep", version: 1, document },
      (_, v) =>
        v && typeof v === "object" && !Array.isArray(v)
          ? Object.fromEntries(
              Object.keys(v)
                .sort()
                .map((k) => [k, v[k]]),
            )
          : v,
      2,
    );
    await vscode.workspace.fs.writeFile(file, Buffer.from(json + "\n"));
  });
};
