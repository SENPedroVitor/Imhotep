import { compile } from "svelte/compiler";
import { parse, compileTemplate } from "@vue/compiler-sfc";
import assert from "node:assert/strict";

const filename = "Design.vue";
const vue = parse(await Bun.file(filename).text(), { filename });
assert.deepEqual(vue.errors, []);
const template = compileTemplate({
  source: vue.descriptor.template!.content, id: "design", filename,
});
assert.deepEqual(template.errors, []);
assert.match(template.code, /ContSantos/);
const svelte = compile(await Bun.file("Design.svelte").text(), { filename: "Design.svelte" });
assert.match(svelte.js.code, /ContSantos/);
console.log("Vue + Svelte OK");
