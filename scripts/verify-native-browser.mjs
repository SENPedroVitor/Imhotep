import { BrowserTab, address } from "./browser.mjs";
import assert from "node:assert/strict";
import { createServer } from "node:http";
assert.throws(() => address("file:///etc/hosts"));
assert.throws(() => address("https://user:password@localhost"));
assert.equal(address("example.org"), "https://example.org/");
const app = createServer((req, res) => {
  res.setHeader("Content-Type", "text/html; charset=utf-8");
  res.end(
    req.url === "/two"
      ? "<title>Segunda</title>"
      : "<title>Primeira</title><input style='width:200px;height:50px' oninput='document.title=this.value'><a href='/two' style='display:block;height:80px'>Segunda</a><div style='height:2000px'></div>",
  );
});
await new Promise((resolve) => app.listen(0, "127.0.0.1", resolve));
const tab = new BrowserTab();
const send = (cmd, args) => tab.handle({ cmd, w: 720, h: 450, ...args });
try {
  const page = await send("go", {
    url: "http://127.0.0.1:" + app.address().port,
  });
  assert.equal(page.title, "Primeira");
  assert.ok(page.png.length > 100);
  await send("click", { x: 40, y: 25 });
  assert.equal((await send("type", { chars: "Kendrick" })).title, "Kendrick");
  await send("click", { x: 27, y: 85 });
  assert.equal((await send("refresh")).title, "Segunda");
  assert.ok((await send("back")).url.endsWith("/"));
  assert.equal((await send("next")).title, "Segunda");
  assert.equal((await send("reload")).title, "Segunda");
  console.log("Navegação, captura, links, digitação e histórico OK.");
} finally {
  await tab.close();
  app.close();
}
