import { expect, test } from "bun:test";
function sync(source: string, direction: string, simple = false) {
  const options = [
    { id: "sm", variant: "variant=dark,size=sm" },
    { id: "lg", variant: "size=lg,variant=light" },
  ];
  if (simple) {
    options[0].variant = "size=sm";
    options[1].variant = "size=lg";
  }
  const instances = [
    {
      id: "b",
      name: "Button",
      component: "sm",
      variant: options[0].variant,
      options,
    },
  ];
  const result = Bun.spawnSync(
    [process.execPath, "scripts/sync-components.ts"],
    { stdin: Buffer.from(JSON.stringify({ instances, source, direction })) },
  );
  if (result.exitCode) throw Error(result.stderr.toString());
  return JSON.parse(result.stdout.toString());
}
test("variantes compostas preservam comentários e props externas", () => {
  const source =
    '/* demo */ const c = <UI.Button size={"lg"} variant="light" onClick={submit}/>';
  expect(sync(source, "in").changes[0].componentId).toBe("lg");
  const out = sync(source, "out");
  expect(out.output).toBe(
    source.replace('"lg"', '"sm"').replace('"light"', '"dark"'),
  );
  expect(sync(out.output, "in").changes).toEqual([]);
});
test("não reescreve expressão dinâmica em variante", () => {
  expect(() =>
    sync('const c=<Button variant={"dark"+mode} size="sm"/>', "out"),
  ).toThrow();
});

test("sincroniza eixo size sem exigir atributo variant", () => {
  const input = 'const c=<Button size="lg" title="Preservado"/>';
  expect(sync(input, "in", true).changes[0].componentId).toBe("lg");
  expect(sync(input, "out", true).output).toBe(input.replace('"lg"', '"sm"'));
});
