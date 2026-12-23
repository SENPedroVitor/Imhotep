import { test, mock } from "bun:test";
import assert from "node:assert/strict";
import { blankDocument } from "../src/core/document.js";
import { encode } from "../src/core/files.js";
test("comandos do editor salvam arquivo portátil e abrem cópia", async () => {
  const commands = {},
    doc = blankDocument("IDE"),
    old = globalThis.fetch;
  let data, opened;
  const file = { path: "test.imhotep" };
  mock.module("vscode", () => ({
    commands: { registerCommand: (id, f) => (commands[id] = f) },
    window: {
      showErrorMessage: (msg) => {
        throw Error(msg);
      },
      showQuickPick: (items) => items[0],
      showSaveDialog: () => file,
    },
    env: { openExternal: (url) => (opened = url) },
    Uri: { parse: (url) => url },
    workspace: {
      fs: { writeFile: (_, bytes) => (data = bytes), readFile: () => data },
    },
  }));
  try {
    globalThis.fetch = async (url, options) => {
      if (options.body) {
        assert.deepEqual(
          JSON.parse(options.body).document,
          JSON.parse(encode(doc)).document,
        );
        return Response.json({ id: "copy" });
      }
      return Response.json(
        url.endsWith("/projects")
          ? [{ id: "project", name: "IDE" }]
          : { document: doc },
      );
    };
    const extension = await import("../integrations/vscode/extension.cjs");
    extension.activate({ subscriptions: [] });
    await commands["imhotep.save"]();
    assert.equal(data.toString(), encode(doc));
    await commands["imhotep.open"](file);
    assert.match(opened, /project=copy$/);
  } finally {
    globalThis.fetch = old;
    mock.restore();
  }
});
