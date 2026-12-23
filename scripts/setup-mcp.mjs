import { fileURLToPath } from "node:url";
const entry = fileURLToPath(new URL("../src/mcp/index.js", import.meta.url));
const server = {
  command: process.execPath,
  args: [entry],
  env: { IMHOTEP_URL: process.env.IMHOTEP_URL || "http://127.0.0.1:4173" },
};
const quote = (s) => "'" + s.replaceAll("'", "'\\''") + "'";
if (process.argv.includes("--json"))
  console.log(JSON.stringify({ mcpServers: { imhotep: server } }, null, 2));
else {
  console.log(
    "Mantenha bun run studio ou bun run start em execução. Escolha o comando do seu agente (Bash):",
  );
  const env = quote("IMHOTEP_URL=" + server.env.IMHOTEP_URL);
  const cmd = [server.command, entry].map(quote).join(" ");
  console.log("codex mcp add imhotep --env " + env + " -- " + cmd);
  console.log(
    "claude mcp add-json imhotep " +
      quote(JSON.stringify({ type: "stdio", ...server })),
  );
  console.log("Para clientes JSON: bun run --silent setup:mcp -- --json");
}
