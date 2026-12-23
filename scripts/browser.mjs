import { existsSync } from "node:fs";
import { join } from "node:path";

export function address(input) {
  const s = input.trim();
  const u = new URL(/^[a-z][\w+.-]*:\/\//i.test(s) ? s : "https://" + s);
  if (!["http:", "https:"].includes(u.protocol) || u.username || u.password)
    throw new Error("Use um endereço HTTP ou HTTPS sem credenciais.");
  return u.href;
}

function executable() {
  const paths = [process.env.CHROMIUM_PATH];
  if (process.platform === "win32") {
    for (const base of [
      process.env.PROGRAMFILES,
      process.env["PROGRAMFILES(X86)"],
      process.env.LOCALAPPDATA,
    ].filter(Boolean))
      paths.push(
        join(base, "Microsoft/Edge/Application/msedge.exe"),
        join(base, "Google/Chrome/Application/chrome.exe"),
      );
  } else
    paths.push(
      "/usr/bin/chromium",
      "/usr/bin/chromium-browser",
      "/usr/bin/google-chrome",
      "/opt/google/chrome/chrome",
      "/snap/bin/chromium",
    );
  return paths.find((p) => p && existsSync(p));
}

export class BrowserTab {
  async close() {
    this.page = null;
    await this.browser?.close();
    this.browser = null;
  }
  async handle({ cmd, url, w, h, x, y, dy, key, chars }) {
    if (cmd === "close") {
      await this.close();
      return;
    }
    if (!this.page || this.page.isClosed()) {
      await this.close();
      const { chromium } = await import("playwright-core");
      const executablePath = executable();
      if (!executablePath && !existsSync(chromium.executablePath()))
        throw new Error(
          "Instale Chromium, Chrome ou Edge, ou defina CHROMIUM_PATH.",
        );
      this.browser = await chromium.launch({
        executablePath,
        chromiumSandbox: true,
        headless: true,
      });
      const page = await this.browser.newPage({
        acceptDownloads: false,
        serviceWorkers: "block",
      });
      page.on("popup", (popup) => popup.close().catch(() => {}));
      page.setDefaultTimeout(10000);
      this.page = page;
    }
    const p = this.page;
    const width = Math.min(2048, Math.max(320, w)),
      height = Math.min(1440, Math.max(200, h));
    if (p.viewportSize().width !== width || p.viewportSize().height !== height)
      await p.setViewportSize({ width, height });
    const opts = { waitUntil: "domcontentloaded", timeout: 14000 };
    switch (cmd) {
      case "go":
        await p.goto(address(url), opts);
        break;
      case "back":
        await p.goBack(opts);
        break;
      case "next":
        await p.goForward(opts);
        break;
      case "reload":
        await p.reload(opts);
        break;
      case "click":
        await p.mouse.click(x, y);
        break;
      case "scroll":
        await p.mouse.move(x, y);
        await p.mouse.wheel(0, dy);
        break;
      case "key":
        await p.keyboard.press(key);
        break;
      case "type":
        await p.keyboard.insertText(chars);
        break;
    }
    return {
      web: true,
      url: p.url(),
      title: await p.title(),
      png: (await p.screenshot({ timeout: 4000 })).toString("base64"),
    };
  }
}
