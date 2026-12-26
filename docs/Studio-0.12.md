# Studio 0.12

Os comandos do [guia anterior](Studio-0.11.md) continuam disponíveis.

## React

Em **Dev → Verificar e exportar React**, o relatório inclui geometry com diferenças de posição e tamanho em pixels para camadas finais. O verificador testa pequenos ajustes de texto por camada e correções de geometria de até 8 px quando o desvio se repete nas larguras avaliadas. A exportação aceita ajustes que reduzem os pixels divergentes sem aumentar a contagem ou o erro de cor em nenhuma dessas larguras. Confira o mapa e o resultado em larguras intermediárias também.

No exemplo fiscal, o teste local em Chromium atingiu 98,30% em 1080 px, 97,72% em 768 px e 95,12% em 390 px. Esses resultados permaneceram iguais aos da versão anterior. O teste compara PNG nativo com React renderizado e inclui diferenças de suavização de fontes.

## Variantes compostas

Nomeie as variantes do conjunto com pares como `variant=dark,size=sm` e `variant=light,size=lg`. Mantenha os mesmos eixos nas opções. São aceitos variant, size, tone, intent, color e state. Use valores literais. O vínculo por data-imhotep-id evita ambiguidades com instâncias repetidas, aliases e componentes de bibliotecas diferentes.

```tsx
<UI.Button data-imhotep-id="cta" variant="dark" size={"sm"} onClick={submit} />
```

Rode `imhotep cli sync PROJETO Tela.tsx --diff` antes de --write. Para atualizar o desenho a partir do arquivo, use --apply. A análise é estática. Expressões calculadas, spreads e resolução de escopo arbitrária ficam fora dessa sincronização.

## Transformações WebAssembly

Instale [move-right.json](../examples/move-right.json) em **Agentes e skills** ou com `imhotep cli install-extension examples/move-right.json`. Peça ao agente para chamar apply_extension com extensionId move-right, nodeIds, projectId, author, baseRevision, operationId e preview true. Confira o plano, depois repita com preview false na mesma revisão. O exemplo soma 8 px à coordenada X.

Use um manifesto JSON versão 1 com id e wasm em Base64. Quando wasm está presente, apply_extension executa a transformação em vez de importar tokens. A função exportada transform recebe três i32 e devolve i32. Os parâmetros são eixo (0 x, 1 y, 2 largura, 3 altura), índice do nó a partir de zero e valor em milésimos de pixel. O retorno usa a mesma unidade. O código do exemplo em WAT é

```wat
(module
  (func (export "transform") (param i32 i32 i32) (result i32)
    local.get 2
    local.get 0
    i32.eqz
    i32.const 8000
    i32.mul
    i32.add))
```

O motor limita o binário a 64 KiB, a memória linear a 1 MiB, o lote a 256 nós e a execução a 500 mil unidades de combustível do wasmi. Não há imports, WASI ou rotina de início. Aplique apenas extensões confiáveis.

## Testes de integração

Com Codex CLI instalado, rode `bun scripts/verify-codex-client.mjs CAMINHO_DO_IMHOTEP` para testar descoberta, criação, desenho e leitura em diretório temporário. O teste de janela existente em scripts/verify-codex.mjs usa um projeto descartável aberto no editor. Ambos usam app-server sem pedir uma resposta ao modelo.
