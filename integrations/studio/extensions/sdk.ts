/** Build a geometry extension from a compiled module exporting transform(i32,i32,i32)->i32. */
export async function geometry(id: string, bytes: Uint8Array) {
  if (!/^[a-zA-Z0-9-]{1,48}$/.test(id) || bytes.length > 65536)
    throw Error("ID ou tamanho inválido");
  const mod = await WebAssembly.compile(new Uint8Array(bytes));
  if (
    WebAssembly.Module.imports(mod).length ||
    !WebAssembly.Module.exports(mod).some(
      (e) => e.kind === "function" && e.name === "transform",
    )
  )
    throw Error("Exporte transform sem imports");
  return { version: 1, id, wasm: Buffer.from(bytes).toString("base64") };
}
if (import.meta.main) {
  const [id, path] = Bun.argv.slice(2);
  console.log(
    JSON.stringify(await geometry(id, await Bun.file(path).bytes()), null, 2),
  );
}
