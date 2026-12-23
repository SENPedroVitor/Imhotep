import { readFile } from "node:fs/promises";
export async function seed(app) {
  let project = app.store.list()[0];
  if (!project) {
    const spec = JSON.parse(
      await readFile(
        new URL("../examples/system.json", import.meta.url),
        "utf8",
      ),
    );
    project = app.store.create("Estúdio Imhotep");
    const kit = app.store.mutate(
      project.id,
      { baseRevision: 0, author: "imhotep", operationId: "library" },
      spec,
    );
    const components = kit.document.nodes.filter((n) => n.componentMain);
    app.store.mutate(
      project.id,
      { baseRevision: 1, author: "imhotep", operationId: "example" },
      {
        name: "Assinatura",
        gap: "$space",
        padding: "$inset",
        elements: [
          { kind: "heading", text: "Quase lá", fontSize: "$title" },
          { kind: "text", text: "Confira seu plano e informe seu e-mail." },
          ...components.map((n) => ({ componentId: n.id })),
        ],
      },
    );
  }
  return project;
}
