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
    if (msg.cmd === "reference") {
      if (!tab.page) throw Error("Abra uma página primeiro");
      const page = tab.page;
      const shot = await page.screenshot({
        type: "jpeg",
        quality: 65,
        timeout: 4000,
        mask: [page.locator("input,textarea,select,[contenteditable],iframe")],
      });
      if (shot.length > 740000) throw Error("Captura muito grande");
      await send({
        reference: "data:image/jpeg;base64," + shot.toString("base64"),
        host: new URL(page.url()).hostname,
      });
      continue;
    }
    if (msg.cmd === "capture" || msg.cmd === "full") {
      // Read the rendered viewport only. Never serialize form values or scripts.
      if (!tab.page) throw Error("Abra uma página primeiro");
      const html = await tab.page.evaluate((full) => {
        let imageBudget = 3000000;
        const offset = full ? scrollY : 0;
        const output = document.createElement("section");
        const append = (r, s, text, img) => {
          if (
            r.right <= 0 ||
            r.bottom + offset <= 0 ||
            r.left >= innerWidth ||
            r.top + offset >= (full ? 32000 : innerHeight) ||
            !r.width ||
            !r.height
          )
            return;
          if (output.childElementCount >= 850)
            throw Error("Página muito complexa");
          const el = document.createElement("div");
          Object.assign(el.style, {
            position: "absolute",
            left: r.left + "px",
            top: r.top + offset + "px",
            width: r.width + "px",
            height: r.height + "px",
          });
          if (text) {
            el.textContent = text.slice(0, 2048);
            Object.assign(el.style, {
              color: s.color,
              fontSize: s.fontSize,
              fontWeight: s.fontWeight,
              lineHeight: s.lineHeight,
            });
          } else
            Object.assign(el.style, {
              backgroundColor: s.backgroundColor,
              borderRadius: s.borderRadius,
            });
          if (img && img.complete && img.naturalWidth && imageBudget > 0) {
            const canvas = document.createElement("canvas");
            const factor = Math.min(1, 1024 / Math.max(r.width, r.height));
            canvas.width = Math.max(1, r.width * factor);
            canvas.height = Math.max(1, r.height * factor);
            try {
              canvas
                .getContext("2d")
                .drawImage(img, 0, 0, canvas.width, canvas.height);
              const url = canvas.toDataURL("image/jpeg", 0.78);
              if (url.length < Math.min(imageBudget, 1000000)) {
                el.setAttribute("data-bitmap", url);
                imageBudget -= url.length;
              }
            } catch {
              /* Respect cross-origin canvas restrictions. */
            }
          }
          output.append(el);
        };
        const visit = (el) => {
          if (
            el.matches("script,style,noscript,textarea,select,input,iframe") ||
            el.isContentEditable
          )
            return;
          const s = getComputedStyle(el);
          if (
            s.display === "none" ||
            s.visibility === "hidden" ||
            s.opacity === "0"
          )
            return;
          if (el instanceof HTMLImageElement) {
            append(el.getBoundingClientRect(), s, null, el);
            return;
          }
          if (s.backgroundColor !== "rgba(0, 0, 0, 0)")
            append(el.getBoundingClientRect(), s);
          for (const child of el.childNodes) {
            if (child.nodeType === 1) visit(child);
            else if (child.nodeType === 3 && child.textContent.trim()) {
              const range = document.createRange();
              range.selectNodeContents(child);
              append(
                range.getBoundingClientRect(),
                s,
                child.textContent.trim(),
              );
            }
          }
        };
        visit(document.body);
        if (!output.children.length) throw Error("Sem conteúdo visível");
        return (
          "<!DOCTYPE html><body style='margin:0'>" +
          output.innerHTML +
          "</body>"
        );
      }, msg.cmd === "full");
      await send({ html });
      continue;
    }
    const request = { ...msg, w: msg.docked ? 400 : 1120, h: 640 };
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
