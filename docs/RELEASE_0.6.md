# Imhotep 0.6 — várias IAs ao mesmo tempo, com espectador ao vivo

## Multi-agente

- **Presença** (`src/core/agents.js`): heartbeat por agente com tela atual e status, expiração em 90s. Rotas `GET /api/projects/:id/agents` e `POST .../agents/heartbeat`; MCP `list_agents`/`agent_heartbeat`; CLI `agents`.
- **Dono por tela (lease)**: `claim_frame`/`release_frame` no MCP, `claim`/`release` na CLI, rotas `POST .../agents/claim|release`. Lease de 90s renovado pelo heartbeat do dono. O servidor rejeita com 409 lote de outra IA em tela com dono, nomeando quem é.
- **Rebase automático** no `Store.mutate`: lote com `baseRevision` antiga entra se tocar só nós que não mudaram desde a base (comparação de snapshots da revisão base contra o documento atual); mesmo nó ou campo de projeto alterado vira 409 nomeando os nós em conflito. Retorno e histórico marcam `rebasedFrom`. Restore nunca sofre rebase.

## Espectador ao vivo

`GET /assistir` (aceita `?project=ID`) é a única página humana e é somente leitura: telas renderizadas ao vivo, avatar animado de cada bot sobre a tela que ele está editando, status do heartbeat, selo de dono por tela, lista de bots online e feed de atividade alimentado pelo SSE de operações. Nenhuma escrita parte dela; o editor continua inexistente.

`npm run demo:bots` sobe três bots simultâneos (montana, codex, claude), cada um criando e ajustando a própria tela com claim, heartbeat e release, e imprime a URL do espectador.

## Verificação

`npm test` — 22 testes, incluindo `tests/agents.test.js`: lease com conflito, renovação, expiração e liberação; rebase de nós diferentes entrando e mesmo nó conflitando com nome no erro. Demo executada de ponta a ponta contra o servidor real: 3 bots, 12 revisões, espectador gravado em GIF.
