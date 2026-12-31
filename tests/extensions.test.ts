import { test, expect } from "bun:test";
import { geometry } from "../integrations/studio/extensions/sdk";
import { resolveManifest } from "../scripts/github-extension";
import sample from "../examples/move-right.json";
test("SDK reproduz o manifesto executável", async () => {
  expect(await geometry(sample.id, Buffer.from(sample.wasm, "base64"))).toEqual(
    sample,
  );
});
test("instalação remota requer arquivo GitHub fixado por commit", () => {
  const sha = "a".repeat(40),
    url = "https://github.com/user/repo/blob/" + sha + "/a.json";
  expect(resolveManifest(url)).toBe(
    "https://raw.githubusercontent.com/user/repo/" + sha + "/a.json",
  );
  for (const bad of [
    url.replace(sha, "main"),
    url.replace("github.com", "localhost"),
    url + "?unused",
    url.replace("json", "js"),
  ])
    expect(() => resolveManifest(bad)).toThrow();
});
