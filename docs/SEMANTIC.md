# Design-to-Code e motion · primeira versão

A demonstração usa dados fictícios. O botão **Conferir notas** simula uma tarefa e alterna entre sucesso e erro a cada envio. Não consulta sistemas fiscais. O projeto de teste declara o componente Button em `examples/fiscal/components/Button.tsx`. Ele é importado pelo React gerado. Navigation, Card e Table são componentes locais.

## Executar

No repositório, use Bun 1.3.14, Git, Node 22+ (para Playwright e Sharp), Chromium e o executável Rust atualizado. Em PowerShell, ajuste os caminhos.

```powershell
$env:IMHOTEP_BIN = 'C:\Imhotep\Imhotep.exe'
$env:CHROMIUM = 'C:\Program Files\Google\Chrome\Application\chrome.exe'
bun install --frozen-lockfile
bun run verify:semantic
```

No Linux, use `export IMHOTEP_BIN=/caminho/imhotep`. Chromium usa /usr/bin/chromium por padrão. A verificação compila a fixture conhecida, exercita o componente em Chromium offline e grava `artifacts/fiscal/Conferencia.html`, capturas, diferenças e `report.json`. O diff da geração fica em `artifacts-semantic.diff`. O comando pode ser repetido. Para editar no Studio, use `Imhotep.exe cli import examples/fiscal/notas.imhotep --name Notas` na mesma pasta de dados do aplicativo.

## Conectar outro projeto React local

1. Salve o documento nativo em .imhotep. Agentes podem atribuir `semanticTag` e `semantic` nos nós via operações create_node e update_node. O arquivo de exemplo mostra todos os níveis da tabela.
2. Crie `imhotep.json` na raiz de destino. Exemplo com dois arquivos autorizados e uma ligação confirmada pelo usuário:

```json
{"sources":["components/Button.tsx","components/Card.tsx"],"bindings":{"Button":"components/Button.tsx"}}
```

3. Na raiz do Imhotep, execute `bun run semantic desenho.imhotep ../meu-projeto`. Revise sugestões e diff. A análise local usa AST dos exports nomeados dos TSX listados. O gerador não executa o código do destino. Use fontes e componentes de confiança. O comando Rust `imhotep cli semantic desenho.imhotep` entrega o contrato JSON para outros adaptadores.
4. Repita com `--write` para gravar apenas em `imhotep-generated/`. O manifesto detecta edições manuais. Mova customizações para componentes externos antes de regenerar. Arquivos obsoletos devem ser revisados manualmente. Importe Screen, forneça os handlers tipados, conecte um bus estável com subscribe e devolva uma função de limpeza. Ver main.tsx na fixture. Configure as fontes no aplicativo. Rode compilação, lint e testes do seu produto antes de integrar.

## Contrato

- semanticTag define o elemento HTML. semantic.component identifica o componente React. props, slots de texto, variants indexadas por node.variant e events definem a interface. Um texto com slotName correspondente serve de representação no canvas. Eventos aceitam nomes de callbacks, sem código embutido. Estados CSS incluem hover, focus, pressed, disabled, loading e error.
- tokenBindings liga propriedades a IDs de tokens. Valores numéricos de espaçamento, raio e corpo usam px. Estilos adicionais usam semantic.layout com chaves CSS camelCase e blocos tablet até 960 px e mobile até 600 px. Auto layout vira flex/grid. A composição livre aceita constraints. Posicionamento de overlays e tipografia fluida exigem intenção explícita.
- As animações de document.animations usam milissegundos e pontos normalizados de 0 a 1. semantic.motion aceita delay, repeat (total de ciclos), preset (ID de outra animação), trigger e decorative. A última faixa direta vence o preset. O Rust amostra as curvas, inclusive spring, a aproximadamente 60 Hz com limite de 1200 intervalos. A web usa WAAPI, respeita reduced motion e aceita motion.cancel. Triggers incluem enter, hover, pressed, focus, click, exit (saída do ponteiro) e nomes de eventos do bus.
- semantic.agent habilita o avatar. Envie objetos {job,event} com um identificador único por tarefa, iniciando em task.started. Eventos possíveis incluem tool.started, approval.required, task.failed, task.completed e task.cancelled. animation.completed só limpa done. connection.lost e connection.restored limpam a sessão. Reenvie tarefas ativas após reconexão. O Studio usa a presença MCP existente e a aba Animação para prévia.

## Limites medidos

A comparação usa o PNG do renderizador Rust e a captura do elemento main com Chromium em 1080, 768 e 390 px nos tempos locais 0, 240 e 480 ms. O comando `imhotep cli semantic desenho.imhotep --width 390` resolve a largura em uma cópia do documento e exporta os retângulos em `bounds`. O adaptador cobre pilhas verticais, linhas com distribuição de espaço, tabelas com colunas iguais, padding, gap, clamp em px/vw e restrições centrais. Não é um interpretador CSS completo. O verificador injeta o estado do mascote e a amostra temporal na cópia para o PNG. A referência não mede a janela GPU.

O arquivo `artifacts/fiscal/Paridade.html` permite comparar as imagens e ver dois mapas de diferença. O teste verifica cada camada DOM identificada, incluindo o deslocamento do avatar, com margem numérica de 0,000001 px. Os slots incorporados em controles HTML não têm retângulo DOM próprio. A comparação visual mantém o critério anterior de diferença maior que 32 em algum canal RGB. A verificação padrão acusa regressão a partir de 1% nessa métrica. O relatório também conta qualquer diferença RGB. Para exigir zero pixels divergentes, execute `IMHOTEP_EXACT=1 bun run verify:semantic` ou defina `$env:IMHOTEP_EXACT="1"` no PowerShell antes de rodar o comando. A versão atual ainda falha nessa exigência. Os renderizadores diferem nas bordas suavizadas e nos glifos.

Esta versão é um fluxo por CLI. O vínculo funciona do catálogo para o documento por configuração e do documento para código. Não reconstrói o design a partir de alterações livres em TSX. Não inclui editor gráfico de vínculos, execução de repositórios arbitrários ou correção automática de diferenças. A paridade de triggers no Studio cobre a timeline e estados MCP disponíveis, sem todos os eventos DOM. Elementos vetoriais complexos, máscaras, efeitos, paths animados e gestos de saída precisam de adaptação. O classificador decorative é metadado. A geração web desliga toda animação com reduced motion.
