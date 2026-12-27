# Imhotep

## Studio 0.16

[Downloads](https://github.com/SENPedroVitor/Imhotep/releases/latest) · [Guia de agentes, referências e formulários](docs/Studio-0.16.md)

Em **Agentes e skills**, ative **Ao iniciar** para os clientes desejados. O MCP agora oferece um painel de referências editável a partir da aba compartilhada. O React exportado aceita formulários e pontos de quebra configuráveis.

## Studio 0.15

[Baixar para Windows e Linux](https://github.com/SENPedroVitor/Imhotep/releases/latest) · [Guia da WebView, vetores e degradês](docs/Studio-0.15.md)

Abra **WebView** no navegador lateral para interagir com referências. Use **Captura** para compartilhar uma sessão separada com o agente. No canvas, combine e separe formas, mova junções com Shift e edite as cores de malhas e degradês angulares.

## Studio 0.14

[Baixar para Windows e Linux](https://github.com/SENPedroVitor/Imhotep/releases/latest) · [Guia de entrega e testes da 1.0](docs/Studio-0.14.md)

No Kendrick, escolha **Entregar React** e descreva a tela. O cliente conectado pode chamar deliver_screen para desenhar no canvas ativo e exportar a revisão com relatório visual. Abra **Entregas** na tela inicial. O painel Dev também oferece cinco formatos de camadas editáveis.

## Studio 0.13

[Baixar para Windows e Linux](https://github.com/SENPedroVitor/Imhotep/releases/latest) · [Guia e checklist das dez frentes](docs/Studio-0.13.md)

Abra **Histórico** para reproduzir revisões e criar uma proposta. Em **Agentes e skills**, salve preferências por projeto e controle as extensões. O servidor MCP expõe 45 ferramentas, incluindo studio_review, design_branch e layout_grid.

## Studio 0.12

[Guia da versão](docs/Studio-0.12.md) · [Downloads](https://github.com/SENPedroVitor/Imhotep/releases/latest)

O verificador React compara a geometria das camadas. A sincronização TSX reconhece variantes compostas. Extensões WebAssembly podem transformar a geometria de nós selecionados pelo agente.

## Studio 0.11

[Baixar para Windows e Linux](https://github.com/SENPedroVitor/Imhotep/releases/latest) · [Guia do Studio 0.11](docs/Studio-0.11.md)

Compare o React com o desenho por região, compartilhe uma aba com o agente e mantenha as decisões do projeto em DESIGN.md. A versão também traz reservas de quadros, edição Bézier, extensões JSON e prévia de alterações no TSX.

## Studio 0.10

Selecione um quadro raiz em **Dev → Verificar e exportar React** para comparar o componente no Chromium com o PNG nativo e ajustar a posição dos textos. Agentes podem usar `verify_react` via MCP. Consulte o [guia de exportação, responsividade, variantes e animações](docs/Studio-0.10.md).

## Studio 0.9.1

No canvas, clique no globo no canto superior direito para alternar entre o inspetor e o navegador. Use a roda para rolar, clique para seguir links e use o campo inferior para digitar na página. O painel usa capturas interativas de uma sessão Chromium de 400 × 640. Requer Edge, Chrome ou Chromium instalado. O agente mantém acesso ao canvas enquanto o painel estiver aberto.

Em Kendrick, escolha **Ícones SVG** e descreva o que deseja, por exemplo `/generate-icons três ícones de notas, clientes e calendário com traço de 2 px`. O agente conectado usa [generate-icons](https://github.com/sergiobanhos/generate-icons) de Sergio Banhos (MIT), incluída em [skills](integrations/studio/skills/generate-icons/SKILL.md). Agentes externos podem consultar `design_skills`. Os scripts opcionais da skill requerem Python.

A exportação React nativa preserva dimensões fracionárias e posições do layout calculado, com fontes WOFF2 incorporadas e vetores SVG. Quadros sem regras responsivas preservam a largura do desenho. A rasterização do texto pode variar entre navegador e renderizador Rust.

[Guia do Studio 0.9 e resultados de validação](docs/Studio-0.9.md)

[**Baixar para Windows x64 (ZIP)**](https://github.com/SENPedroVitor/Imhotep/releases/latest/download/imhotep-windows-x64.zip) · [**Baixar para Linux x64 (tar.gz)**](https://github.com/SENPedroVitor/Imhotep/releases/latest/download/imhotep-linux-x64.tar.gz) · [Versões e SHA-256](https://github.com/SENPedroVitor/Imhotep/releases/latest)

Extraia o pacote inteiro. No Windows, abra **Imhotep.exe** e mantenha a pasta **engine** ao lado dele. O pacote já inclui o Bun. No Linux x64, a release v0.8.1 em diante é compilada no Ubuntu 22.04 (GLIBC 2.35); versões de GLIBC anteriores não são suportadas. Antes de atualizar, feche o aplicativo e faça backup da pasta **data**.

## Desenhe pelo seu agente

Abra o canvas e rode `.\Imhotep.exe codex` no Windows ou `./imhotep codex` no Linux. Peça ao agente para usar `get_active_canvas`, `draw_on_canvas` e `render_frame`. O editor seleciona o quadro criado e confirma a revisão. Veja [Codex, SDK e conexão entre máquinas](PONTE.md#agente-externo-no-canvas-aberto) e [OAuth para ChatGPT](PONTE.md#conexão-oauth-para-chatgpt).

[Guia do Studio, navegador, skills e conexões MCP](PONTE.md). Para gerar um pacote portátil no sistema de destino, use `bun install --frozen-lockfile`, `cargo build --locked --release --bin imhotep` e `bun scripts/package-studio.mjs target/release/imhotep artifacts/studio`. No Windows acrescente .exe ao caminho do binário. O navegador e o adaptador HTTP usam o Bun empacotado.

Editor de design para pessoas e agentes. Edite pelo aplicativo nativo, acompanhe pelo navegador ou conecte agentes via MCP. Consulte o [guia do Estúdio](ESTUDIO.md) para importar, automatizar e versionar projetos.
## Kendrick no editor

Abra um canvas e selecione **Kendrick** para conversar com Codex, Claude Code ou OpenCode. Use **Web → Criar canvas** para importar a área visível de uma página. O inspetor permite criar variantes e restaurar propriedades das instâncias. Consulte [Kendrick, salas e atualizações](PONTE.md#kendrick-e-trabalho-ao-vivo).


## Motores incorporados do Desigma e do OpenPencil

O Imhotep usa código dos dois projetos no Studio. A interface, o documento e o canvas continuam em Rust com Iced e Vello.

| Origem e autoria | Código incorporado | Onde usar |
| --- | --- | --- |
| [Desigma](https://github.com/deepfounder-ai/desigma/tree/f79d7cfb8559869a96b637f69c62e67b3086848e/crates/desigma-diff) · Copyright (c) 2026 Deep Founder and the desigma contributors · [MIT](licenses/Desigma-MIT.txt) | [desigma-diff](vendor/desigma-diff), comparação de pixels, detecção de suavização e SSIM | Selecione dois quadros na aba Design e clique em **Comparar quadros** no inspetor. O inspetor mostra SSIM, pixels diferentes e a estimativa de suavização. Também disponível por MCP e CLI. |
| [OpenPencil](https://github.com/open-pencil/open-pencil/tree/adb01fe78c116e9e8b61d425e38c6bd8942c66ad/packages/design-jsx/src/streaming) · Copyright (c) 2026 Danila Poyarkov and OpenPencil contributors · [MIT](licenses/OpenPencil-MIT.txt) | [Parser de prévia Design JSX](vendor/open-pencil/streaming) com adaptador do Imhotep | O agente chama `design_jsx` para mostrar camadas no canvas e gravar o desenho completo em uma revisão. O pacote portátil inclui o Bun e o leitor JSX. |
| [OpenPencil 0.19.0](https://github.com/open-pencil/open-pencil) · [MIT](licenses/OpenPencil-MIT.txt) | Importação binária FIG/Kiwi e HTML Engine em WebAssembly para converter HTML estático em camadas editáveis. |
| [OpenPencil Harness](https://github.com/open-pencil/open-pencil/tree/adb01fe78c116e9e8b61d425e38c6bd8942c66ad/packages/harness) · [MIT](licenses/OpenPencil-MIT.txt) | Gerenciamento e retomada de sessões com adaptador local para a CLI do Codex. |

O canvas usa um índice espacial em Rust para localizar camadas sob o cursor. A ponte MCP troca atualizações Yjs v1 por campo usando Yrs. Veja [importação, limites e colaboração](PONTE.md#importar-e-colaborar) e [sessões do Codex](PONTE.md#sessões-do-codex).

Consulte [proveniência e alterações](THIRD_PARTY_NOTICES.md) e [exemplos para agentes](PONTE.md#desenho-progressivo-e-comparação). A distribuição inclui os avisos em `licenses/`. A integração cobre esses módulos específicos. Não inclui os editores completos, os serviços de nuvem ou as marcas dos projetos.

Para comparar duas imagens, execute `imhotep cli diff referencia.png atual.png`. O JSON separa a diferença estrita de pixels da estimativa de antialiasing. O SSIM mede semelhança estrutural. Para testar as ferramentas, defina `IMHOTEP_BIN` com o caminho absoluto do executável atualizado e rode `bun run verify:engines`. A verificação `bun run verify:semantic` cruza a contagem de pixels das nove capturas opacas com a do Desigma.

O núcleo é headless: documento validado em SQLite, revisão com concorrência otimista, operações transacionais e idempotentes com autoria, renderização SVG/PNG sem navegador e exportação para HTML, React/TSX e Tailwind/TSX.

## Aplicativo nativo 100% Rust — `iced` + `Vello` (v0.8.1)

O **Imhotep Studio** vive no workspace Cargo na raiz (`crates/`). O editor nativo roda sem Bun. O navegador, a ponte HTTP e a leitura de Design JSX usam o runtime incluído nos pacotes de Windows e Linux.

- **`imhotep-core`**: modelo v1 + extensões estilo Figma (múltiplos fills/gradientes, strokes, sombras/blur, blend modes, máscaras, booleanas 2D via `i_overlay`, editor Bézier/de Casteljau, formas parametrizáveis, prototipagem com variáveis/condições, motion com spring/cubic-bezier, undo/redo, lint WCAG e CRDT `yrs`).
- **`imhotep-layout`**: motor de Auto Layout (Linha, Coluna, Grid, Wrap, Padding, Gap) com **Taffy**.
- **`imhotep-storage`**: SQLite nativo (`rusqlite` embutido, 100% compatível com o schema `imhotep.sqlite`), arquivos portáteis `.imhotep`, backup verificado e importadores `.svg`, `.pen` e Figma JSON.
- **`imhotep-export`**: SVG, PNG headless `@1x/@2x/@3x` (`resvg`/`tiny-skia`), HTML responsivo, React/TSX, Tailwind/TSX e snippets do Dev Mode.
- **`imhotep-canvas`**: canvas vetorial acelerado em GPU com **Vello (`wgpu`) + `cosmic-text`** (pan/zoom infinito, seleção múltipla/marquee, 8 alças + rotação, smart guides, snapping, Pen Tool, conexões de protótipo e redlines do Dev Mode).
- **`imhotep-mcp` + `imhotep-app`**: binário único `imhotep` com GUI nativa (`iced 0.14`), servidor MCP stdio (`imhotep mcp`) e CLI (`imhotep cli ...`), com sincronização ao vivo via SQLite.
- **Mascotes (`open-bot-avatar` v1)**: nós `avatar` no documento, com importação/exportação JSON, volume em seções transversais no canvas e na exportação SVG/PNG, inspetor nativo e ferramentas MCP/CLI.

```bash
# Abrir o Imhotep Studio nativo (GUI iced + Vello)
cargo run --bin imhotep

# Rodar o servidor MCP stdio nativo em Rust (sem Bun)
cargo run --bin imhotep -- mcp

# Usar a CLI nativa
cargo run --bin imhotep -- cli projects

# Rodar todos os testes Rust
cargo test --workspace

# Empacotar binário release (Linux)
./scripts/package-native.sh
```

## Aplicativo desktop legado (v0.7.0 — Macroquad + Bun)

Leia o [guia do aplicativo em Rust](desktop/README.md). Para desenvolver, instale Rust e Bun, rode `bun install --frozen-lockfile` e depois `bun run desktop`.

## Executar o servidor e a demonstração

Requisitos: **Bun 1.3.14 ou superior**. Sem desktop gráfico, Docker, conta externa ou chave de modelo.

```bash
bun install --frozen-lockfile
bun run studio
```

Abra [o canvas local](http://127.0.0.1:4173/assistir) ou use o link impresso no terminal. Com o banco vazio, o estúdio cria uma biblioteca e uma tela de assinatura que reutiliza os três componentes da biblioteca. Nas próximas execuções, abre o projeto mais recente. O canvas permite trocar de projeto, mudar o zoom e baixar PNG, HTML, React ou Tailwind. A edição ocorre no aplicativo, pela CLI ou via MCP.

### Conectar o Codex ou Claude Code

Em outro terminal, na mesma pasta, rode `bun run setup:mcp`. Execute o comando Bash mostrado para o cliente desejado, reinicie o cliente e mantenha o estúdio ligado. Para outros clientes, use `bun run --silent setup:mcp -- --json` e mescle a entrada imhotep na configuração existente. Os comandos usam os caminhos da máquina onde são gerados.

Experimente pedir ao agente:

> Abra o projeto Estúdio Imhotep. Use get_design_system para identificar o botão principal. Crie uma tela de confirmação usando esse componente e os tokens de título e espaçamento. Renderize em PNG e rode lint_design.

### Biblioteca e Design System

Veja [o kit de exemplo](examples/system.json). Para adicionar a biblioteca a um projeto existente, execute `bun run cli -- screen ID_DO_PROJETO examples/system.json`. Os componentes e tokens pertencem ao projeto.

- Em `create_screen`, use `component: true` em button, input ou card. Para reutilizar, inclua `{"componentId":"ID_DO_COMPONENTE"}` em elements. A instância herda mudanças de propriedades do principal até receber uma substituição local. Mudanças na estrutura de filhos exigem recriar a instância.
- Referências como `"$brand"` em fill, color e background e `"$title"` em fontSize acompanham o token. Referenciar gap ou padding ativa layout vertical automático, incompatível com spacer. Verifique a altura dos textos após aumentar a fonte.
- Para alterar tokens por MCP, consulte get_design_system e envie a lista completa via apply_patch com `{"type":"set_project_data","field":"tokens","value":[...]}`. Omitir tokens remove seus vínculos. A criação de tela exige a revisão atual. Reenvie o mesmo pedido com o mesmo operationId apenas em caso de dúvida sobre a confirmação.

### Exportar para um projeto React

```bash
bun run cli -- projects list
bun run cli -- describe ID_DO_PROJETO
bun run cli -- bundle ID_DO_PROJETO ID_DO_FRAME
```

A pasta criada em artifacts inclui Design.tsx, DesignTailwind.tsx, tokens.css, tokens.json e instruções. Para telas raiz inclui também o protótipo HTML, que contém o documento completo. Revise os dados antes de compartilhar. Os componentes são visuais, com estilos resolvidos na exportação. Conecte eventos, formulários e serviços no aplicativo de destino.

### Demonstração sem servidor persistente

```bash
bun run demo
```

Abra o `index.html` indicado no terminal. A demonstração cria uma tela de login de exemplo e salva também `tela.png`, `Tela.tsx` e `lint.json` em uma pasta nova dentro de `artifacts/`. O login é um protótipo visual. A demonstração usa um banco temporário e encerra o servidor ao terminar.

Para experimentar outro design, copie e edite [a especificação de exemplo](examples/screen-login.json). O segundo argumento define a pasta de saída.

```bash
bun run demo -- minha-tela.json artifacts
```

### Servidor para projetos persistentes

```bash
bun run start
```

O servidor escuta em `http://127.0.0.1:4173`. Abrir esse endereço no navegador devolve só um cartão JSON (`mode: "ai-only"`) — não existe editor para clicar. Variáveis: `PORT`, `IMHOTEP_DATA_DIR` (padrão `./data`), `IMHOTEP_URL` (URL usada por CLI/MCP), `IMHOTEP_AUTHOR`, `IMHOTEP_PUBLIC_ORIGIN` e `IMHOTEP_BACKUP_DIR`. Para acesso de outra máquina da rede privada, `bun run start:tailscale` adiciona o IP Tailscale detectado sem abrir a porta em todas as interfaces.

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
      "command": "bun",
      "args": ["/caminho/para/Imhotep/src/mcp/index.js"],
      "env": { "IMHOTEP_URL": "http://127.0.0.1:4173" }
    }
  }
}
```

Ferramentas: `get_design_system`, `list_agents`, `agent_heartbeat`, `claim_frame`, `release_frame`, `list_projects`, `create_project`, `describe_document`, `get_document_tree`, `get_node`, `list_pages`, `create_screen`, `apply_patch`, `lint_design`, `render_frame`, `export_code`, `get_prototype_graph`, `get_animation_timeline`, `list_assets`, `get_revision_history` e `restore_revision`. O servidor HTTP precisa estar em execução; o agente opera com todos os navegadores fechados.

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
bun run cli -- projects list
bun run cli -- create 'Meu canvas'
bun run cli -- describe ID_DO_PROJETO
bun run cli -- agents ID_DO_PROJETO
bun run cli -- screen ID_DO_PROJETO examples/screen-login.json
bun run cli -- lint ID_DO_PROJETO
bun run cli -- render ID_DO_PROJETO /tmp/tela.png ID_DO_FRAME
bun run cli -- export ID_DO_PROJETO /tmp/prototipo.html
bun run cli -- export ID_DO_PROJETO /tmp/Tela.tsx ID_DO_FRAME
bun run cli -- inspect ID_DO_PROJETO
bun run cli -- apply ID_DO_PROJETO /tmp/operacao.json
bun run cli -- history ID_DO_PROJETO
bun run cli -- restore ID_DO_PROJETO REVISAO_ALVO REVISAO_ATUAL
bun run cli -- backup create
bun run cli -- validate examples/orbit.json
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
bun run start          # terminal 1
bun run demo:bots  # terminal 2; imprime a URL do /assistir
```

## Dados, concorrência e acesso

`data/imhotep.sqlite` guarda documentos e snapshots. Gravações passam por transação SQLite com revisão esperada, ID idempotente, autoria e validação de hierarquia e propriedades; lote inválido não altera o documento e restaurar cria uma nova revisão. SSE em `/api/projects/:id/events` transmite operações concluídas para outros agentes acompanharem. Não há mesclagem automática de conflitos.

É um **workspace privado em servidor confiável**: clientes locais com acesso à API acessam todos os projetos, sem contas ou autorização por agente ainda. O serviço valida Host e Origin, exige JSON nas gravações e não habilita CORS. Backups SQLite online a cada seis horas em `backups/`; importar um JSON de projeto cria uma cópia independente.

## Verificação

```bash
bun test
bun audit
bunx playwright install chromium
bun run test:canvas
```

Os testes cobrem o núcleo transacional, CLI/MCP por subprocessos, renderização headless, exportações e as ferramentas de IA (`create_screen`, `describe_document`, `lint_design`, raiz `ai-only` sem interface servida).

## Histórico

Até a 0.4 o Imhotep tinha um editor visual humano competindo com o Figma. Na 0.5 a interface humana foi removida do servidor e o produto passou a ser só para agentes; detalhes em [`docs/RELEASE_0.5.md`](docs/RELEASE_0.5.md); multi-agente e espectador ao vivo na [`docs/RELEASE_0.6.md`](docs/RELEASE_0.6.md).
