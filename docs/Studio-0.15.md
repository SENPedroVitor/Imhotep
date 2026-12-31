# Studio 0.15

![Quadro Resumo fiscal selecionado no editor Linux com o cursor do Codex e o inspetor de preenchimento](media/codex-studio-0.15.png)

O teste chamou o MCP pelo Codex app-server com o editor aberto no Linux. O editor confirmou a seleção do quadro de 390 × 390 px e o cliente recuperou o PNG. O teste usa um desenho predefinido em JSX para conferir o caminho entre o cliente e o canvas.

## Referências ao lado do canvas

Abra o navegador no editor. Em **WebView**, digite uma URL, clique em **Abrir** e interaja diretamente com a página. O endereço acompanha a navegação quando você não está digitando. Use **Captura** para voltar à sessão de pesquisa que pode ser compartilhada com o agente. As duas sessões são independentes. Trocar de modo desativa o compartilhamento. A WebView usa uma sessão privada e bloqueia novas janelas e downloads.

O Windows requer o WebView2 Runtime. O Linux requer X11 ou XWayland, Python 3 com GI e WebKitGTK 4.1. No Ubuntu, os pacotes são python3-gi e gir1.2-webkit2-4.1. O modo Captura continua disponível quando o motor nativo não pode ser iniciado.

Para abrir uma referência na inicialização, use `imhotep --web https://www.pinterest.com/`. Acesso a conteúdo, autenticação e bloqueios dependem do site. O agente não recebe a sessão privada pelo MCP.

## Compatibilidade gráfica

No Windows, se apenas um adaptador gráfico por software estiver disponível, o editor ativa os estágios de CPU do Vello. Sem adaptadores compatíveis, usa um canvas por software. Para escolher este último manualmente, inicie o executável com `--software`. O modo usa o renderizador SVG do exportador, com seleção e edição no canvas. Prévia de animação, réguas e efeitos interativos avançados dependem do modo Vello.

## Formas e cores

- Selecione duas formas desbloqueadas do mesmo grupo. Na barra inferior, escolha **Unir**, **Subtrair**, **Intersectar** ou **Excluir interseção**. Na subtração, a ordem das camadas define a primeira forma.
- Selecione o resultado para trocar de operação ou **Separar**. A composição guarda as formas originais no projeto. Ao separar, preserva deslocamento, escala uniforme e rotação. Se o redimensionamento desigual distorceria uma curva ou rotação, restaure as proporções. Caminhos achatados por versões antigas não contêm os originais.
- Ao editar um caminho, arraste uma âncora com **Shift** para mover as demais âncoras exatamente coincidentes e suas alças. Isso funciona dentro de um mesmo caminho, sem criar um vínculo permanente.
- Em **Preenchimento**, escolha **Malha**, **Angular** ou **Linear** e edite os hexadecimais. Os botões substituem a lista de preenchimentos. **Cor** recupera a cor simples. A malha usa interpolação bilinear em uma grade regular. As texturas têm até 1024 px por eixo. O projeto conserva os parâmetros e os exportadores SVG e React incorporam a textura.

## Pedido para o agente

> No canvas ativo, crie dois retângulos sobrepostos dentro do mesmo quadro. Use uma malha de quatro cores. Combine os retângulos, mude de união para interseção e mostre o resultado. Compare o React com o PNG e informe o percentual exato.

Use apply_patch com projectId, baseRevision, operationId exclusivo e author. A sequência abaixo mostra o campo operations para dois IDs já existentes. Para separar, envie edit_boolean sem operation em outra revisão.

```json
[
  {"type":"update_node","id":"a","changes":{"fills":[{"type":"meshGradient","columns":2,"colors":["#23356F","#9378FF","#34C5AE","#F58B62"]}]}},
  {"type":"boolean","ids":["a","b"],"id":"ab","operation":"union"},
  {"type":"edit_boolean","id":"ab","operation":"intersect"}
]
```

A malha aceita de 2 a 16 linhas e colunas, em ordem de leitura. Em edit_vector, use junction igual a true com contour, index e anchor contendo x e y para deslocar uma junção.

## Como verificar

- `cargo test --workspace --locked` inclui persistência, recombinação, rotação, cores, curvas e um projeto de 2.000 camadas que passa por serialização, layout, React e PNG. O teste também verifica a rejeição da camada 2.001.
- Com o executável empacotado em IMHOTEP_BIN, `bun run verify:feedback` exige 100% de pixels idênticos no caso de duas texturas de 128 × 128 px. A tela fiscal com texto é um teste separado. Na execução Linux, atingiu 98,30% em 1080 px, 97,72% em 768 px e 95,12% em 390 px.
- A publicação testa uma página local com JavaScript na WebView. No Linux também verifica a relação entre janelas X11. A tela fiscal passa pelos compiladores Vue, Svelte e SwiftUI para macOS e simulador iOS, pela checagem de tipos do React Native e pela montagem em Flutter. Esses testes não medem a equivalência visual em aparelhos físicos.

Consulte também a [entrega pelo Codex](Studio-0.14.md) e o [histórico das dez frentes](Studio-0.13.md).
