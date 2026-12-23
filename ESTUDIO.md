# Do canvas ao repositório

Com o aplicativo aberto, execute os comandos na raiz do código com Bun instalado ou dentro de engine com o Bun incluído. Use os IDs devolvidos por `bun run cli -- projects list` e `bun run cli -- describe ID`. Os exemplos usam a sintaxe de terminal Bash. Defina IMHOTEP_AUTHOR para diferenciar autores. São rótulos locais, sem autenticação. Mantenha a API em uma rede confiável.

## Arquivos e importação

```sh
bun run cli -- save ID projeto.imhotep
bun run cli -- open projeto.imhotep
bun run cli -- library ID biblioteca.imhotep
bun run cli -- diff antes.imhotep depois.imhotep mudancas.png TELA
bun run cli -- figma resposta-rest.json
bun run cli -- scan ./src
bun run cli -- import ID pagina.html 'main' 390
bun run cli -- import ID Card.tsx
bun run cli -- dev ID CAMADA
```

O arquivo JSON inclui o documento inteiro, comentários e tarefas. Revise antes de compartilhar. O histórico do banco permanece local. Bibliotecas são copiadas e preservam os valores locais dos tokens compatíveis. Para o Figma use JSON da API REST com coordenadas absolutas. O importador aproxima formas, textos e preenchimentos sólidos. Arquivos binários .fig ficam de fora.

O importador usa Chromium para medir o DOM e converter até 200 camadas. O HTML local roda sem scripts da página ou recursos de rede. JSX e TSX aceitam estruturas estáticas, sem executar a aplicação ou resolver seus componentes dinâmicos. Para páginas em execução, abra o navegador integrado e capture o elemento. Confira fontes, imagens e comportamento responsivo. A captura representa o estado visível naquela largura.

## Componentes, temas e interações

```sh
bun run cli -- op ID '{"type":"define_theme","id":"oceano","values":{"brand":"#006688"}}'
bun run cli -- op ID '{"type":"use_theme","id":"oceano"}'
bun run cli -- op ID '{"type":"create_component","id":"FRAME","setId":"buttons","variant":"primary"}'
bun run cli -- op ID '{"type":"instantiate_component","componentId":"FRAME","variant":"primary","id":"cta"}'
bun run cli -- op ID '{"type":"connect_code","id":"FRAME","from":"@/ui/button","name":"Button","props":{"size":"lg"}}'
bun run cli -- op ID '{"type":"update_node","id":"FRAME","changes":{"layout":"grid","columns":2,"gap":16}}'
```

Substitua FRAME pelo ID real. O tema usa tokens existentes. O primeiro tema guarda o estado inicial em default. O vínculo React gera importação e propriedades no TSX. A aplicação de destino deve fornecer o componente e resolver o caminho. Para protótipos HTML, uma interação com `"action":"set","set":{"key":"ativo","value":true}` grava estado. Acrescente `"when":{"key":"ativo","value":true}` à interação que depende dele. A memória dura até recarregar.

## Equipe

Crie um plano na aba Equipe ou por MCP com plan_work. Consulte get_studio e compare_revision. O plano segue três papéis em ordem fixa. Cada comando abaixo trabalha na primeira tarefa disponível do papel indicado.

```sh
bun run cli -- plan ID TELA 'Melhorar a tela de pagamento'
bun run cli -- work ID designer codex
bun run cli -- studio ID
bun run cli -- work ID developer
bun run cli -- work ID reviewer
```

O designer requer a CLI autenticada de codex, claude ou opencode e envia o contexto do projeto ao provedor. Confira a proposta no Kendrick e aplique se quiser. Repita o comando do designer para registrar a entrega. Para refazer uma entrega devolvida, use IMHOTEP_RETRY=1. Outro autor deve aprovar cada etapa em Equipe antes de iniciar a próxima. O desenvolvedor gera arquivos locais em artifacts, e o revisor executa verificações de design. A revisão automática é parcial. Verifique teclado, contraste, leitura e fluxo manualmente.

## Git, plugins e editores

```sh
bun run cli -- plugin ID examples/annotate.mjs '{"text":"Revisar antes da entrega"}'
CHROMIUM_PATH=/usr/bin/chromium bun scripts/prepare-pr.mjs ID TELA /caminho/do/repositorio
```

Execute apenas plugins confiáveis. O módulo local roda com suas permissões e devolve uma lista de operações. Abrir .imhotep não executa plugins.

Use um repositório Git confiável com commit inicial e autoria configurada. Informe o executável de Chromium da máquina. O comando cria uma branch local a partir de HEAD, com exportações, documento completo, imagens de 390 e 1440 px e review.json. Nenhum push ou PR é enviado. Verifique os arquivos e o relatório antes da publicação. A medição de transbordamento da página pode deixar passar problemas dentro de contêineres.

Copie integrations/vscode como pasta imhotep-studio-0.1.0 dentro de ~/.vscode/extensions ou ~/.cursor/extensions e reinicie o editor. Na paleta, procure Imhotep. A extensão usa o servidor local na porta 4173 para salvar um projeto ou abrir uma cópia e visualizar pelo navegador.
