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
