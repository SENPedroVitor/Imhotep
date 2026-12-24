import { writeSync } from "node:fs";
// A reference board can exceed the stdout pipe capacity. Respect partial writes.
async function send(value) {
  const bytes = Buffer.from(JSON.stringify(value) + "\n");
  let offset = 0;
  while (offset < bytes.length) {
    try {
      const n = writeSync(
        1,
        bytes,
        offset,
        Math.min(4096, bytes.length - offset),
      );
      if (!n) throw Error("Canal de saída encerrado");
      offset += n;
    } catch (e) {
      if (e.code !== "EAGAIN") throw e;
      await Bun.sleep(2);
    }
  }
}
import { createInterface } from "node:readline";
import { BrowserTab } from "./browser.mjs";
const tab = new BrowserTab();
const input = createInterface({ input: process.stdin });
input.on("close", () => tab.close());
for await (const line of input) {
  let msg;
  try {
    msg = JSON.parse(line);
    const request = { ...msg, w: 1120, h: 640 };
    if (msg.query) {
      request.cmd = "go";
      request.url =
        "https://www.pinterest.com/search/pins/?q=" +
        encodeURIComponent(msg.query);
    }
    if (msg.id && msg.query) await tab.close();
    const res = await tab.handle(request);
    if (["scroll", "click", "key"].includes(msg.cmd)) {
      await tab.page.waitForTimeout(300);
      res.png = (await tab.page.screenshot({ timeout: 3000 })).toString(
        "base64",
      );
      res.url = tab.page.url();
    }
    if (msg.query) {
      const page = tab.page;
      await page
        .waitForFunction(
          () =>
            [...document.querySelectorAll('a[href*="/pin/"] img')].filter(
              (img) => img.complete && img.naturalWidth > 40,
            ).length >= 3,
          null,
          { timeout: 5000 },
        )
        .catch(() => {});
      const pins = await page.evaluate(() => {
        const seen = new Set(),
          out = [];
        for (const a of document.querySelectorAll("a[href]")) {
          if (!(a instanceof HTMLAnchorElement)) continue;
          const u = new URL(a.href, location.href);
          if (
            !/(^|\.)pinterest\.com$/.test(u.hostname) ||
            !/^\/pin\/\d+\/?$/.test(u.pathname) ||
            seen.has(u.pathname)
          )
            continue;
          seen.add(u.pathname);
          const img =
            a.querySelector("img") ||
            a
              .closest('[data-test-id="pin"],[data-grid-item]')
              ?.querySelector("img");
          const loaded = Boolean(img?.complete && img.naturalWidth > 40);
          out.push({
            loaded,
            image:
              loaded && /^https:\/\/i\.pinimg\.com\//.test(img.currentSrc)
                ? img.currentSrc
                : undefined,
            url: u.origin + u.pathname,
            title: (
              img?.alt ||
              a.getAttribute("aria-label") ||
              a.innerText ||
              a.title ||
              ""
            ).slice(0, 240),
          });
          if (out.length >= 12) break;
        }
        return out;
      });
      res.results = {
        pins,
        search: request.url,
        note: pins.length
          ? pins.some((p) => p.loaded)
            ? "Referências externas."
            : "Links encontrados. Imagens ainda indisponíveis."
          : "Sem pins visíveis. Verifique se o Pinterest exige login.",
      };
      if (
        msg.id &&
        pins.length &&
        new URL(page.url()).hostname === "www.pinterest.com"
      ) {
        const preview = await page
          .screenshot({ type: "jpeg", quality: 68, timeout: 1800 })
          .catch(() => null);
        if (preview) res.results.preview = preview.toString("base64");
      }
      res.title = res.results.note;
      res.png = (await page.screenshot({ timeout: 3000 })).toString("base64");
    }
    await send({ ...res, id: msg.id });
  } catch (e) {
    await send({ error: e.message.split("\n")[0], id: msg?.id });
  }
}
