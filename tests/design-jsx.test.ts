import { test, expect } from "bun:test";
import { project } from "../scripts/design-jsx";
test("OpenPencil produz texto parcial com identidade estável", () => {
  const chunks = ["<Frame width={390}>", "<Text>Conferência"];
  const partial = project({ chunks });
  expect(partial.nodes[1].text).toBe("Conferência");
  expect(() => project({ chunks, commit: true })).toThrow();
  const full = project({
    chunks: [...chunks, " fiscal</Text><Button>Salvar</Button></Frame>"],
    commit: true,
  });
  expect(full.nodes[1].key).toBe(partial.nodes[1].key);
  expect(full.nodes[1].text).toBe("Conferência fiscal");
  expect(full.nodes[3].slotName).toBe("children");
});
test("Expressões, elementos desconhecidos e tags trocadas não são persistidos", () => {
  for (const value of [
    "<Frame width={fn()}/>",
    "<Frame><Script/></Frame>",
    "<Frame><Text>Oi</Frame></Text>",
    "<Frame {...props}/>",
    "<Frame onClick={true} />",
    "<Frame></Wrong>",
  ]) {
    expect(() => project({ chunks: [value], commit: true })).toThrow();
  }
});
test("layout de tablet, tipografia e campos acessíveis", () => {
  const source =
    '<Frame width={1100} responsive="stack" layout="horizontal" stackAt={800} tabletGap={16}><Form><Input field="email" inputType="email" required={1} label="Email"/><Text mobileFontSize={18}>Olá</Text></Form></Frame>';
  const { nodes } = project({ chunks: [source], commit: true });
  expect(nodes[0].semantic.layout.stackAt).toBe(800);
  expect(nodes[0].semantic.layout.tablet.gap).toBe("16px");
  expect(nodes[1].semanticTag).toBe("form");
  expect(nodes[2].semantic.props.required).toBe(true);
  expect(nodes[3].semantic.layout.mobile.fontSize).toBe("18px");
  for (const invalid of [
    source.replace("800", "-1"),
    source.replace('inputType="email"', 'inputType="file"'),
    "<Frame><Form><Form/></Form></Frame>",
  ])
    expect(() => project({ chunks: [invalid], commit: true })).toThrow();
});
