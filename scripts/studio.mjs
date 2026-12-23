import { seed } from "./seed.mjs";
import { startServer } from "../src/server/index.js";
const app = await startServer({ seed: false });
try {
  const project = await seed(app);
  console.log(
    "Canvas: http://127.0.0.1:" + app.port + "/assistir?project=" + project.id,
  );
  console.log(
    "Em outro terminal, use bun run setup:mcp para conectar um agente.",
  );
  for (const signal of ["SIGINT", "SIGTERM"])
    process.once(signal, async () => {
      await app.close();
      process.exit(0);
    });
} catch (error) {
  await app.close();
  throw error;
}
