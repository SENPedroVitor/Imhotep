# Imhotep Studio 0.11

Abra o projeto no aplicativo e conecte o cliente MCP seguindo o [README](../README.md). O Kendrick indica atividade. O agente continua no cliente escolhido.

## Teste com seu agente

> Confirme o canvas aberto com get_active_canvas e leia design_memory. Desenhe um painel fiscal responsivo com componentes reutilizáveis. Confira editorConfirmed e render_frame. Compare o React em 390 e 768 px e na largura original usando verify_react. Mostre as três maiores divergências e indique quais ainda precisam de revisão.

Em **Dev → Verificar e exportar React**, abra Heatmap.html ao lado do TSX verificado. Cada mapa destaca as regiões com diferenças em relação ao PNG nativo. Compare os números do JSON entre larguras porque a intensidade do mapa é relativa a cada imagem. As camadas apontadas podem se sobrepor. A correção automática testa deslocamento e espaçamento do texto e rejeita regressões nas métricas das larguras avaliadas. Revise efeitos, geometria e cores manualmente. A referência é o PNG exportado, não uma captura da GPU.

## Navegador no canvas

O globo abre três abas no painel lateral. Instale Chrome, Chromium ou Edge se ainda não houver navegador compatível. Use **Recorte** e clique num elemento para importar uma aproximação editável. Arraste uma imagem visível para o canvas para inserir os pixels capturados. **Referência** guarda a vista e **Estilos** registra cores, tipografia e espaçamentos para o agente.

**Compartilhar IA** permite ao cliente MCP obter capturas, clicar e rolar pela ferramenta browser_view. Desative quando terminar. A máscara cobre campos comuns e iframes. Texto, imagens e outros dados visíveis podem ser enviados ao agente. Use apenas páginas sem informações privadas e um cliente confiável.

## Trabalho em equipe

Em **Agentes e skills**, gere DESIGN.md. A ferramenta design_memory também regenera o arquivo e aceita preferences para persistir decisões. Edições manuais no arquivo gerado são sobrescritas.

Para coordenar agentes na mesma base, use frame_claim com projectId, frameId de um quadro raiz, author e action. Use claim a cada minuto durante o trabalho, release no fim e list para consultar. A reserva expira em 120 segundos. Use o mesmo author ao editar. O nome é uma convenção entre agentes, sem autenticação individual. A edição local continua disponível.

## Componentes e tokens

Substitua PROJETO pelo ID e use uma cópia versionada do código.

```sh
imhotep cli index PROJETO ./src
imhotep cli index PROJETO ./src --apply
imhotep cli sync PROJETO ./src/Screen.tsx --diff
imhotep cli sync PROJETO ./src/Screen.tsx --write
imhotep cli sync PROJETO ./src/Screen.tsx --apply
```

O índice lê JSX, TSX e variáveis CSS sem executar o projeto. Identifica usos literais como className e variant. O primeiro --apply importa tokens hexadecimais e medidas px. Em sync, --diff mostra mudanças do canvas para TSX e --write grava com cópia .bak. O último comando faz o sentido inverso. Use data-imhotep-id para distinguir instâncias repetidas. Expressões dinâmicas e a resolução completa do tema Tailwind ou shadcn exigem revisão.

## Editor, extensões e recuperação

Dê dois cliques no vetor e arraste pontos ou alças. Ajuste as colunas da grade no inspetor. Ao mover elementos, confira o encaixe entre vizinhos.

Instale [studio-ink.json](../examples/studio-ink.json) pelo caminho em **Agentes e skills**. Digite studio-ink e escolha **Usar modelo**. O manifesto aceita modelo, instruções e tokens. A ferramenta apply_extension importa os tokens por extensionId com projectId, author, baseRevision e operationId. Revise instruções antes de instalar. Extensões JSON não executam código.

No mesmo painel, consulte o diagnóstico ou escolha **Recuperar cópia** para abrir o projeto do backup em uma nova cópia. A atualização portátil permite voltar à versão base. Mantenha também uma cópia externa dos seus projetos.
