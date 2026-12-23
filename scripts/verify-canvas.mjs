import { chromium, expect } from "@playwright/test";
import { mkdtemp, readFile, rm, mkdir } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { startServer } from "../src/server/index.js";
const dir = await mkdtemp(join(tmpdir(), "canvas-"));
const app = await startServer({
  port: 0,
  dataDir: join(dir, "data"),
  seed: false,
});
const url = "http://127.0.0.1:" + app.port;
let browser;
try {
  const { id } = app.store.create("Estúdio Imhotep");
  const api = url + "/api/projects/" + id;
  async function screen(spec, baseRevision) {
    const response = await fetch(api + "/screens", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        author: "codex",
        baseRevision,
        operationId: "screen-" + baseRevision,
        spec,
      }),
    });
    if (!response.ok) throw new Error(await response.text());
    return response.json();
  }
  const { frameId } = await screen(
    JSON.parse(await readFile("examples/system.json", "utf8")),
    0,
  );
  browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH,
  });
  const page = await browser.newPage({
    viewport: { width: 1280, height: 900 },
  });
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto(url + "/assistir?project=" + id);
  await expect(page.locator("#project-name")).toHaveText("Ao vivo");
  await expect(page.locator("#components a")).toHaveCount(3);
  await expect(page.locator("#tokens div")).toHaveCount(4);
  const components = app.store
    .get(id)
    .document.nodes.filter((n) => n.componentMain);
  await screen(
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
    1,
  );
  await expect(page.locator(".frame-card")).toHaveCount(2);
  await expect(page.locator("#revision")).toHaveText("rev 2");
  await page.locator("#more").click();
  await expect(page.locator("#fit")).toHaveText("125%");
  await page.locator("#fit").click();
  const download = page.waitForEvent("download");
  await page.locator("nav a").first().click();
  expect(await (await download).failure()).toBeNull();
  await mkdir("artifacts", { recursive: true });
  await page.screenshot({ path: "artifacts/canvas.png" });
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(page.locator("#stage")).toBeVisible();
  await page.goto(api + "/code?format=html&frame=" + frameId);
  await expect(page.getByText("Minha biblioteca")).toBeVisible();
  expect(errors).toEqual([]);
  console.log("Canvas, SSE, biblioteca, zoom, download e protótipo OK");
} finally {
  await browser?.close();
  await app.close();
  await rm(dir, { recursive: true, force: true });
}
