import { mkdtemp, writeFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { blankDocument, applyOperations } from "../src/core/document.js";
import { importSource, scan, capture } from "../src/core/source.js";
import { BrowserTab } from "./browser.mjs";
import { exportCode } from "../src/core/export-code.js";
import assert from "node:assert/strict";
const dir = await mkdtemp(join(tmpdir(), "source-"));
const tab = new BrowserTab();
try {
  const d = blankDocument("Teste");
  await writeFile(
    join(dir, "screen.html"),
    '<style>section{display:grid;grid-template-columns:1fr 1fr;width:400px}button{background:#006633}</style><section><button>Comprar</button><button>Voltar</button></section><script>document.body.innerHTML="erro"</script>',
  );
  await writeFile(
    join(dir, "Card.tsx"),
    "export function Card(){return <section style={{width:250}}><h2>Minha conta</h2></section>}",
  );
  const html = await importSource(join(dir, "screen.html"), d, "section");
  assert.equal(html[0].node.width, 400);
  assert.equal(html[3].node.x, 200);
  const next = applyOperations(d, html);
  assert.match(await exportCode(next, "react", html[0].node.id), /Comprar/);
  const jsx = await importSource(join(dir, "Card.tsx"), d, "section");
  assert.equal(jsx[0].node.width, 250);
  assert.equal(jsx.at(-1).node.text, "Minha conta");
  assert.equal((await scan(dir))[0].name, "Card");
  await tab.handle({ cmd: "refresh", w: 720, h: 500 });
  await tab.page.setContent(
    '<button style="width:200px;height:100px">Capturar</button>',
  );
  const picked = await capture(tab.page, d, { x: 33, y: 40 });
  assert.equal(picked[0].node.semanticTag, "button");
  assert.equal(picked[1].node.text, "Capturar");
  console.log(
    "HTML/CSS Grid, JSX, captura por coordenadas, scan e exportação OK",
  );
} finally {
  await tab.close();
  await rm(dir, { recursive: true, force: true });
}
