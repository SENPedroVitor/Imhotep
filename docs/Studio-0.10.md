# Studio 0.10 • React verificado

Em **Dev**, selecione um quadro raiz e clique em **Verificar e exportar React**. O aplicativo grava `exports/Verified.tsx` e `exports/Verified.json` na pasta de dados. Copie os dois arquivos para o projeto antes de verificar outro quadro. O botão React comum continua disponível para exportar sem abrir o Chromium.

## Fluxo do agente

1. Use `get_active_canvas` e desenhe com `draw_on_canvas` ou `design_jsx`. Use uma única árvore e informe o comportamento para telas estreitas.

```jsx
<Frame width={1080} height={400} layout="horizontal" responsive="stack"
       padding={24} gap={24} mobileGap={12} mobilePadding={16} fill="#ffffff">
  <Frame width={504} height={220} fill="#E7EDE9">
    <Text x={16} y={16} width={300} height={48} fontSize={28}>Conferência</Text>
  </Frame>
  <Frame width={504} height={220} fill="#F4D0BE" />
</Frame>
```

2. Use `review_layout` para verificar o layout. Em seguida, chame `verify_react` com o projeto e o quadro salvos.

```json
{"projectId":"PROJETO","frameId":"QUADRO","widths":[390,768],"repair":true,"includeCode":true}
```

3. A ferramenta inclui a largura original e até três adicionais entre 240 px e a largura do quadro. Ela monta o React gerado no Chromium com a rede bloqueada, aguarda as fontes e imagens e compara os canais RGBA com o PNG nativo. A referência é a renderização Rust sem janela. A captura não inclui guias, cursor ou seleção do editor.
4. O relatório mostra revisão, dimensões, retângulo de divergências, pixels diferentes e soma dos erros absolutos antes e depois. O ajuste procura deslocamentos verticais por camada de texto de −6 a +6 px. A segunda renderização só substitui a primeira se melhorar a contagem de pixels em pelo menos uma largura sem piorar nenhuma das duas métricas nas demais. Uma incompatibilidade de tamanho suspende os ajustes. Confira as diferenças restantes antes de integrar.
5. Use o campo `code` da resposta. O ajuste fica no TSX verificado. O documento e o resultado de `export_code` permanecem intactos.

O pacote inclui Bun e React para o teste. Requer Chrome, Edge ou Chromium instalado. A avaliação é limitada a 4096 px por eixo, 5 milhões de pixels por quadro e 8 MB de TSX. Imagens externas devem ser incorporadas. Os testes reproduzem o estado inicial sem movimento. O navegador e a GPU podem suavizar bordas e fontes de modos diferentes.

## Layout e animação

`responsive="stack"` converte a linha em coluna até 600 px. Use `responsive="fluid"` para ajustar a largura mantendo a direção. O componente usa ResizeObserver e interpola medidas calculadas em Rust entre larguras de referência. O desenho original define a largura máxima. Máscaras usam a amostra mais próxima. Camadas livres respeitam as restrições horizontais. Confira a quebra de texto no projeto de destino.

O componente recebe `state` para controlar o mascote, `events` para acompanhar o agente, `play={false}` para congelar o movimento e `onNavigate` para integrar a navegação ao roteador. Crie o barramento uma vez por sessão.

```tsx
const events = new EventTarget()
const tela = <Design events={events} onNavigate={(id, action) => router(id, action)} />
// Ao receber os eventos reais do agente
events.dispatchEvent(new Event("tool.started"))
events.dispatchEvent(new Event("task.completed"))
events.dispatchEvent(new Event("motion.cancel"))
```

O React reproduz amostras das curvas Rust via Web Animations. O movimento respeita a preferência de redução de animações. Clique e hover podem acionar a transição de saída. Smart Animate entre telas usa dissolução no React. O protótipo HTML mantém seu próprio modo de interpolação.

## Variantes de componentes existentes

Vincule uma instância a um componente de mesmo nome ou use um identificador explícito, por exemplo `<Button data-imhotep-id="btn-1" variant="dark">Enviar</Button>`. As variantes precisam pertencer à mesma família e ter árvores compatíveis. O leitor analisa o TSX ou JSX sem executar o projeto. Aceita valores literais e rejeita vínculos ambíguos.

```sh
imhotep cli sync PROJETO Tela.tsx
imhotep cli sync PROJETO Tela.tsx --apply
imhotep cli sync PROJETO Tela.tsx --out Tela.atualizada.tsx
```

O primeiro comando mostra a prévia. O segundo atualiza o canvas em uma transação. O último gera uma cópia com as variantes do canvas preservando o código ao redor. O modo anterior de sincronização de propriedades via arquivo .ts continua disponível.

## Testes

Defina IMHOTEP_BIN com o caminho absoluto do executável. Rode `bun run verify:feedback` e `bun run verify:delivery`. Os testes incluem troca de variantes nos dois sentidos, comparação visual de três larguras, máscaras sucessivas, TypeScript estrito e estados do mascote no Chromium. A conexão de um provedor externo de IA é independente desses testes.
