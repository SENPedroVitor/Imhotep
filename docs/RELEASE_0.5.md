# Imhotep 0.5 — só para IA

Decisão de produto (23/12/2026): o Imhotep deixa de competir com o Figma como editor humano e passa a ser um editor de design **operado só por agentes**, via MCP e CLI. A pessoa dirige pelo chat do agente e revisa renders e exportações.

## O que mudou

- **Interface humana removida do servidor.** A raiz `/` devolve um cartão JSON `mode: "ai-only"`; nenhum arquivo do editor é servido. A rota de presença/seleção de abas e a ferramenta MCP `get_selection` foram removidas.
- **Ferramentas de alto nível para o agente** (`src/core/ai.js`, expostas no MCP e na CLI):
  - `describe_document` / `cli describe` — resumo compacto para contexto: páginas, frames raiz, contagem de nós, textos e tokens.
  - `create_screen` / `cli screen <id> <spec.json>` — cria uma tela inteira a partir de spec (`heading`, `text`, `button`, `input`, `card`, `image`, `divider`, `spacer`) sem montar nó a nó.
  - `lint_design` / `cli lint` — crítica determinística: contraste WCAG, nó fora do pai, texto sobreposto/vazio, fonte abaixo de 10px, alvo de toque abaixo de 40px e nomes genéricos.
- **Instruções no handshake MCP**: o `initialize` agora descreve o fluxo do agente (contexto → criar/ajustar → renderizar e olhar → lint e corrigir → exportar).
- README reescrito para o posicionamento ai-only; versão 0.5.0.

## O que ficou

Todo o núcleo: documento validado, SQLite com revisão/idempotência/autoria, API como única entrada de escrita, SSE, renderização SVG/PNG headless, componentes/tokens, protótipo, motion, exportações HTML/React/Tailwind, backups e restauração. Os módulos compartilhados em `public/` (`renderer.js`, `icons.js`, `semantic.js`, `prototype.js`, `motion.js`, `vector.js`, `fonts/`) continuam sendo o motor de renderização/exportação usado pelo servidor.

## Legado para apagar

Os arquivos do editor humano não são mais servidos nem importados pelo servidor, mas continuam no repositório até uma limpeza com `git rm` (o push por snapshot do Montana cria/atualiza arquivos, não apaga):

```bash
git rm public/index.html public/app.js public/interface.js public/interface.css \
  public/style.css public/workbench.js public/layout-editor.js \
  public/vector-editor.js public/kendrick-art.js public/kendrick.svg
git rm -r public/kendrick
```

Também ficam como legado a avaliar: `src/server/presence.js` (presença de abas, sem rota), o painel Kendrick (`src/agents/kendrick.js` e rotas de workspace) e os scripts `verify-workbench`, `verify-interface`, `verify-persona` e `verify-kendrick-browser`, que testavam a interface removida.

## Verificação

`npm test` — 20 testes, incluindo os novos de `tests/ai.test.js`: spec de tela vira documento válido sem erros de lint, lint aponta contraste e overflow, e o servidor responde `ai-only` na raiz com 404 para os arquivos do editor. Demonstração de ponta a ponta pela CLI: criar projeto → `screen examples/screen-login.json` → `lint` limpo → `render` PNG do frame.
