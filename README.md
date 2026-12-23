# Imhotep

Editor de design **operado só por IA**. Não há interface humana: quem desenha é o agente, via MCP ou CLI; a pessoa dirige pelo chat do agente e revisa renders e exportações. Versão 0.6.

O núcleo é headless: documento validado em SQLite, revisão com concorrência otimista, operações transacionais e idempotentes com autoria, renderização SVG/PNG sem navegador e exportação para HTML, React/TSX e Tailwind/TSX.

## Executar

Requisitos: **Node.js 24 ou superior** e npm. Sem desktop gráfico, Docker, conta externa ou chave de modelo.

```bash
npm ci
npm start
```

O servidor escuta em `http://127.0.0.1:4173`. Abrir esse endereço no navegador devolve só um cartão JSON (`mode: "ai-only"`) — não existe editor para clicar. Variáveis: `PORT`, `IMHOTEP_DATA_DIR` (padrão `./data`), `IMHOTEP_URL` (URL usada por CLI/MCP), `IMHOTEP_AUTHOR`, `IMHOTEP_PUBLIC_ORIGIN` e `IMHOTEP_BACKUP_DIR`. Para acesso de outra máquina da rede privada, `npm run start:tailscale` adiciona o IP Tailscale detectado sem abrir a porta em todas as interfaces.

## Fluxo do agente

1. `list_projects` ou `create_project` para abrir o trabalho.
2. `describe_document` para contexto compacto (páginas, frames, textos, tokens) antes de editar.
3. `create_screen` para telas novas a partir de uma spec de alto nível, ou `apply_patch` para ajustes finos nó a nó.
4. `render_frame` (PNG) para **olhar** o resultado.
5. `lint_design` para criticar contraste WCAG, nós fora do pai, sobreposição de textos, fonte pequena e alvo de toque; corrigir e repetir.
6. `export_code` para entregar HTML responsivo, React/TSX ou Tailwind/TSX.

Toda escrita exige `baseRevision` atual, `operationId` único e `author`. Reenviar o mesmo pedido é idempotente; revisão desatualizada retorna conflito — consulte de novo antes de reaplicar. Não atualize arquivos do banco diretamente.

## MCP para Claude Code, Codex e OpenCode

Configure um servidor MCP **stdio** no agente com caminho absoluto:

```json
{
  "mcpServers": {
    "imhotep": {
      "command": "node",
      "args": ["/caminho/para/Imhotep/src/mcp/index.js"],
      "env": { "IMHOTEP_URL": "http://127.0.0.1:4173" }
    }
  }
}
```

Ferramentas: `list_agents`, `agent_heartbeat`, `claim_frame`, `release_frame`, `list_projects`, `create_project`, `describe_document`, `get_document_tree`, `get_node`, `list_pages`, `create_screen`, `apply_patch`, `lint_design`, `render_frame`, `export_code`, `get_prototype_graph`, `get_animation_timeline`, `list_assets`, `get_revision_history` e `restore_revision`. O servidor HTTP precisa estar em execução; o agente opera com todos os navegadores fechados.

### Spec de tela (`create_screen`)

```json
{
  "name": "Login",
  "width": 390,
  "height": 844,
  "elements": [
    { "kind": "heading", "text": "Bem-vindo de volta" },
    { "kind": "text", "text": "Entre para continuar usando o app." },
    { "kind": "input", "name": "Campo e-mail", "text": "seu@email.com" },
    { "kind": "button", "text": "Entrar" },
    { "kind": "card", "text": "Plano Pro\nTudo liberado por R$ 29/mês." }
  ]
}
```

Kinds: `heading`, `text`, `button`, `input`, `card`, `image`, `divider` e `spacer`, empilhados com `padding` e `gap` configuráveis. A tela entra à direita dos frames existentes. Exemplo completo em [`examples/screen-login.json`](examples/screen-login.json).

## CLI

Com o servidor ligado:

```bash
npm run cli -- projects list
npm run cli -- create 'Meu canvas'
npm run cli -- describe ID_DO_PROJETO
npm run cli -- agents ID_DO_PROJETO
npm run cli -- screen ID_DO_PROJETO examples/screen-login.json
npm run cli -- lint ID_DO_PROJETO
npm run cli -- render ID_DO_PROJETO /tmp/tela.png ID_DO_FRAME
npm run cli -- export ID_DO_PROJETO /tmp/prototipo.html
npm run cli -- inspect ID_DO_PROJETO
npm run cli -- apply ID_DO_PROJETO /tmp/operacao.json
npm run cli -- history ID_DO_PROJETO
npm run cli -- restore ID_DO_PROJETO REVISAO_ALVO REVISAO_ATUAL
npm run cli -- backup create
npm run cli -- validate examples/orbit.json
```

## Várias IAs ao mesmo tempo

Um servidor, vários agentes MCP conectados, cada um com seu `author`. Para não pisarem um no outro:

- `agent_heartbeat` anuncia presença (quem, qual tela, fazendo o quê); `list_agents` mostra quem está online e os leases ativos.
- `claim_frame` pega a posse de uma tela por 90s (heartbeat renova); outra IA tentando editar tela alheia recebe 409 com o nome do dono. `release_frame` solta ao terminar.
- **Rebase automático**: lote baseado em revisão antiga entra se mexer só em nós que ninguém alterou desde então; mesmo nó vira conflito nomeando os nós. O retorno traz `rebasedFrom` quando isso acontece.
- Papéis rendem mais que quantidade: uma IA orquestra, uma desenha, uma critica com `render_frame` + `lint_design`, uma exporta.

Para **assistir os bots trabalhando**, abra `http://127.0.0.1:4173/assistir` (aceita `?project=ID`): página somente leitura com as telas ao vivo, avatar de cada bot sobre a tela que ele está editando, status, donos por tela e feed de atividade via SSE. Nenhuma escrita parte dela.

Demo com três bots simultâneos (montana, codex e claude, cada um numa tela):

```bash
npm start          # terminal 1
npm run demo:bots  # terminal 2; imprime a URL do /assistir
```

## Dados, concorrência e acesso

`data/imhotep.sqlite` guarda documentos e snapshots. Gravações passam por transação SQLite com revisão esperada, ID idempotente, autoria e validação de hierarquia e propriedades; lote inválido não altera o documento e restaurar cria uma nova revisão. SSE em `/api/projects/:id/events` transmite operações concluídas para outros agentes acompanharem. Não há mesclagem automática de conflitos.

É um **workspace privado em servidor confiável**: clientes locais com acesso à API acessam todos os projetos, sem contas ou autorização por agente ainda. O serviço valida Host e Origin, exige JSON nas gravações e não habilita CORS. Backups SQLite online a cada seis horas em `backups/`; importar um JSON de projeto cria uma cópia independente.

## Verificação

```bash
npm test
npm audit
```

Os testes cobrem o núcleo transacional, CLI/MCP por subprocessos, renderização headless, exportações e as ferramentas de IA (`create_screen`, `describe_document`, `lint_design`, raiz `ai-only` sem interface servida).

## Histórico

Até a 0.4 o Imhotep tinha um editor visual humano competindo com o Figma. Na 0.5 a interface humana foi removida do servidor e o produto passou a ser só para agentes; detalhes em [`docs/RELEASE_0.5.md`](docs/RELEASE_0.5.md); multi-agente e espectador ao vivo na [`docs/RELEASE_0.6.md`](docs/RELEASE_0.6.md).
