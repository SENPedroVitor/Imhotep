import { mkdir, mkdtemp, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { encode } from "../core/files.js";
import { exportCode } from "../core/export-code.js";
import { format } from "prettier";

export async function bundle(project, frameId, output = "artifacts") {
  const { document: doc, revision } = project;
  const frame = doc.nodes.find((n) => n.id === frameId && n.type === "frame");
  if (!frame) throw new Error("Informe o ID de um frame existente");
  const files = new Map();
  files.set("project.imhotep", encode(doc));
  for (const [kind, name] of [
    ["react", "Design.tsx"],
    ["tailwind", "DesignTailwind.tsx"],
  ]) {
    const code = await exportCode(doc, kind, frameId);
    files.set(name, await format(code, { parser: "typescript" }));
  }
  if (!frame.parentId)
    files.set("index.html", await exportCode(doc, "html", frameId));
  files.set("tokens.json", JSON.stringify(doc.tokens, null, 2));
  files.set(
    "tokens.css",
    ":root {\n" +
      doc.tokens
        .map(
          (t) =>
            "  --imhotep-" +
            t.id +
            ": " +
            (t.type === "string"
              ? JSON.stringify(t.value).replaceAll("<", "\\3c ")
              : t.value + (t.type === "number" ? "px" : "")) +
            ";",
        )
        .join("\n") +
      "\n}\n",
  );
  files.set(
    "README.md",
    `# ${frame.name}

Revisão ${revision}. project.imhotep contém o projeto inteiro, incluindo tarefas e comentários. Revise antes de compartilhar. Copie Design.tsx para um projeto React com JSX automático e use:

\`\`\`tsx
import Design from "./Design";
export default function App() { return <Design /> }
\`\`\`

DesignTailwind.tsx usa classes estruturais do Tailwind e estilos inline. Ambos são visuais e incluem as fontes. Os tokens já estão resolvidos nos componentes. Importe tokens.css separadamente para reutilizar variáveis no seu projeto. Valores numéricos no CSS usam px.
${frame.parentId ? "" : "O protótipo index.html inclui os dados do projeto e suas interações. Revise antes de compartilhar."}
`,
  );
  const root = resolve(output);
  await mkdir(root, { recursive: true });
  const dir = await mkdtemp(join(root, "imhotep-"));
  for (const [name, contents] of files)
    await writeFile(join(dir, name), contents);
  return { dir, revision, files: [...files.keys()] };
}
