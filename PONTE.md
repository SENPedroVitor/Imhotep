# Imhotep Studio para Linux e Windows

Extraia a pasta inteira para um local gravável. Abra Imhotep.exe no Windows ou execute ./imhotep no Linux x64. Mantenha engine ao lado do executável. Não precisa instalar Visual Studio, Bun ou Rust. No Linux, use uma sessão gráfica com drivers compatíveis com wgpu. O pacote portátil usa data ao lado do executável. Para manter seu banco antigo, aponte IMHOTEP_DATA_DIR para a pasta de dados antes de iniciar e antes de registrar a conexão. Faça backup primeiro.

Em **Meus canvases**, crie um projeto ou clique na prévia para continuar. Para carregar o exemplo uma única vez, abra o terminal na pasta extraída.

Windows PowerShell

```powershell
.\Imhotep.exe cli import .\examples\vinyl-sundays.imhotep --name "Vinyl Sundays"
```

Linux

```sh
./imhotep cli import examples/vinyl-sundays.imhotep --name "Vinyl Sundays"
```

## Conexão local

Abra **Agentes e skills**. A detecção procura codex, claude e opencode no PATH do processo. Se instalou uma CLI depois de abrir o aplicativo, reinicie o app. O indicador mostra o último cliente a iniciar uma conexão, sem garantir que ainda esteja conectado.

- **Codex CLI e Codex App** • Clique em Registrar MCP uma vez. A ação executa codex mcp add com caminhos absolutos no perfil do usuário. Se preferir, copie o TOML para o config.toml do perfil que o aplicativo usa. Confira com `codex mcp get imhotep`. As sessões futuras carregam o servidor automaticamente se o perfil tiver MCP habilitado. Se existir uma configuração antiga, revise os caminhos antes de substituí-la.
- **Claude Code** • Use Registrar MCP para configurar no escopo de usuário ou carregue o diretório integrations/studio com --plugin-dir se o executável imhotep estiver no PATH.
- **Claude Desktop** • Copie o JSON e mescle a entrada imhotep em mcpServers na configuração do aplicativo.
- **OpenCode** • Copie a configuração em Agentes e skills e mescle a entrada em mcp no opencode.json. O botão aparece quando a CLI é detectada.
- **Outros agentes MCP** • Configure o transporte stdio. O comando é o caminho absoluto de imhotep e os argumentos são --data-dir, a pasta absoluta de dados e mcp.

Reinicie o cliente e aceite os pedidos de autorização. O MCP local permite ler e editar todos os projetos nessa pasta. Não registre clientes não confiáveis. Mover o aplicativo exige atualizar os caminhos.

## Plugin opcional para Codex

O plugin inclui as três skills e um servidor MCP que chama imhotep pelo PATH. Use apenas um registro por cliente. Para usar o plugin em vez do registro manual, inclua a pasta extraída no PATH, confirme que imhotep aponta para este binário e rode na pasta do pacote com uma versão do Codex que suporte plugins.

```sh
codex plugin marketplace add .
codex plugin add imhotep@imhotep-studio
```

## Sessão SSH

Se o terminal SSH roda na máquina do Studio com o mesmo perfil configurado, basta iniciar uma sessão nova do Codex. Em outra máquina, faça a conexão pelo SSH já autorizado. No computador que executa o agente, teste primeiro o alias SSH studio-pc para a máquina do Imhotep. Depois registre uma vez com os caminhos reais da máquina do Studio.

```sh
codex mcp add imhotep -- ssh -T -o BatchMode=yes studio-pc /opt/Imhotep/imhotep --data-dir /home/pedro/Imhotep/data mcp
```

A máquina do agente precisa conseguir alcançar a do aplicativo. Uma sessão SSH no sentido inverso não dá esse acesso automaticamente. O Imhotep não lê terminais, credenciais ou conversas em andamento.

## Referências e cursores

Em **Navegador**, digite uma URL e clique em Abrir ou escreva um termo e clique em Pinterest. Use o clique na página, a barra inferior de texto, Inserir, Enter, Subir, Descer e Atualizar. A visualização é interativa por capturas. O motor auxiliar usa Bun e Playwright incluídos, com Edge, Chrome ou Chromium instalado. Defina CHROMIUM_PATH se necessário. O perfil é temporário. Não digite senhas na barra de texto.

A pesquisa MCP abre o navegador do aplicativo e reinicia a aba temporária para pesquisar pins públicos. Ela envia o termo ao Pinterest. A disponibilidade depende de rede, login e da página. Os resultados incluem links, texto e, quando carregadas, URLs de imagens. A ferramenta pode enviar ao agente uma captura da busca pública aberta em um perfil novo. O agente não recebe controle geral da navegação. As skills são orientações, e o agente precisa segui-las.

Exemplo de pedido ao agente

> Leia design_skills, liste os projetos e abra o canvas Vinyl Sundays. Use search_pinterest para buscar referências de capas editoriais de jazz. Cite os links e proponha uma direção visual original. Use agent_cursor em cada camada que for editar. Faça mudanças pequenas e valide com lint_design e render_frame.

O cursor mostra a camada indicada pelo agente ou a última camada alterada em uma revisão externa. Ele interpola o movimento entre posições e desaparece após cinco segundos. Mantenha o canvas e a página correspondentes abertos. Atualizações em lote aparecem juntas.

## ChatGPT e MCP HTTP

O adaptador opcional atende somente em http://127.0.0.1:4874/mcp. Defina IMHOTEP_BRIDGE_TOKEN com um segredo aleatório de pelo menos 32 caracteres no ambiente do processo. Execute `./engine/bun engine/scripts/studio-http.mjs` no Linux ou `.\engine\bun.exe engine\scripts\studio-http.mjs` no Windows. O adaptador exige Authorization Bearer. Por padrão permite leitura dos projetos, cursor e pesquisa. IMHOTEP_ALLOW_EDITS=1 habilita criação de projeto, tela e alterações. Feche o processo para desligar.

O ChatGPT na nuvem precisa de um endpoint HTTPS acessível e de uma conta com suporte a apps MCP personalizados. Um proxy autenticado deve validar o acesso do cliente, incluindo OAuth quando exigido, e enviar o segredo local ao adaptador pelo lado do servidor. Não exponha a porta diretamente. Cadastre o endpoint no cliente e autorize o acesso. O pacote não hospeda o serviço nem publica um app no catálogo do ChatGPT.

## Desenho progressivo e comparação

Abra o projeto no Studio e conecte um cliente MCP à mesma pasta de dados. Consulte `list_projects` e `describe_document`. Use a revisão atual e um operationId exclusivo (até 64 letras ASCII, dígitos, hífens ou sublinhados). O exemplo é o objeto de argumentos da ferramenta `design_jsx`.

```json
{
  "projectId": "ID_DO_PROJETO",
  "author": "Kendrick",
  "operationId": "notas-01",
  "baseRevision": 0,
  "mode": "preview",
  "chunks": [
    "<Frame name=\"Notas\" width={390} height={480} layout=\"vertical\" padding={20} gap={18} fill=\"#FFFFFF\">",
    "<Text width={340}>Conferência"
  ]
}
```

1. Em cada atualização envie todos os trechos acumulados. O app exibe a última prévia recebida para o projeto e a revisão ativos por até 30 segundos. A camada temporária fica fora do histórico e da seleção. Use pageId para indicar outra página e x/y para posicionar o frame na região visível.
2. Acrescente ao array a string ` fiscal</Text><Button fill="#246147" color="#FFFFFF">Salvar</Button><Avatar width={80} preset="cloud"/></Frame>` e envie novamente com mode igual a commit. O desenho ganha IDs estáveis para essa operação e é salvo em uma revisão. Use cancel para dispensar a prévia. Um conflito exige reler a revisão e revisar as mudanças antes de tentar outra vez.
3. Para comparar, chame `compare_frames` com projectId, referenceId e actualId de dois quadros do mesmo documento. Use strict.mismatched para contagem estrita, strict.ssim para semelhança estrutural e antialias.aa_pixels para a estimativa de suavização. O limite por quadro é 16 MP e 8192 px por lado.

A raiz é Frame. O subconjunto inclui Frame, Text, Rectangle, Ellipse, Card, Navigation, Button, Input e Avatar. Use valores literais e propriedades de geometria, fill, radius, layout, gap, padding, fontFamily, fontSize, fontWeight, text, color, preset e placeholder. Não são executados scripts JSX. Limites de 64 trechos, 128000 bytes e 512 camadas por chamada. A ponte HTTP só expõe design_jsx quando IMHOTEP_ALLOW_EDITS=1. O MCP local por stdio já permite edição.

Os pacotes portáteis incluem o motor em engine/scripts/design-jsx.js. Em desenvolvimento rode bun install --frozen-lockfile e mantenha Bun no PATH. Os avisos de licença acompanham o pacote em licenses e THIRD_PARTY_NOTICES.md.

## Importar e colaborar

Arraste um arquivo para a janela ou execute `imhotep cli import pagina.html --width 390 --height 844` ou `imhotep cli import tela.fig`. Cada importação cria um projeto. O leitor HTML usa layout estático offline, sem executar scripts ou baixar recursos. O leitor FIG/Kiwi converte páginas, quadros, formas básicas, texto e preenchimentos sólidos. Vetores complexos, componentes, efeitos, imagens e fontes podem perder detalhes. Os conversores limitam a entrada a 32 MiB e o resultado a 2.000 camadas.

Para edição concorrente, chame `collab_state` com projectId e aplique o update base64 a um novo Y.Doc usando Y.applyUpdate. Guarde Y.encodeStateVector(doc) antes de editar. No mapa fields, altere chaves existentes como `camada-1:x` com valores em JSON.stringify. Codifique Y.encodeStateAsUpdate(doc, vetor) em base64. Envie até 32 deltas da mesma base para `collab_merge` com projectId, author, operationId, baseRevision e updates. Alterações independentes preservam edições locais. Conflitos com alterações locais no mesmo campo exigem nova leitura. Atualize a base após cada lote. Use apply_patch para mudar a estrutura. A ponte HTTP só permite a escrita com IMHOTEP_ALLOW_EDITS=1. O transporte é MCP, com notificações opcionais por WebSocket.

## Sessões do Codex

Com Codex CLI autenticado no PATH e o MCP imhotep configurado para a mesma pasta de dados, execute no diretório de trabalho desejado

```sh
echo "Analise o layout" | imhotep cli harness ID_DO_PROJETO --session studio
imhotep cli harness ID_DO_PROJETO --session studio --forget
```

Repita o primeiro comando com outra mensagem para retomar a conversa. No modo Codex, o Harness chama codex exec em modo read-only para o sistema de arquivos e emite eventos JSON por linha. As permissões das ferramentas MCP são independentes. O prompt segue para o provedor configurado no Codex. O Imhotep guarda a referência local da conversa por projeto e sessão. O segundo comando apaga apenas essa referência. O Harness inicia por comando explícito e não assume sessões SSH ou do aplicativo Codex.

## Kendrick e trabalho ao vivo

Abra um projeto, clique em **Kendrick** no topo do editor e escolha uma CLI autenticada no PATH. A lista pode ser atualizada em **Agentes**. Cada envio inicia ou retoma a sessão do projeto com a configuração MCP local passada ao processo. A conversa exibida fica em memória. A referência de retomada é persistente e separada por projeto, agente e nome de sessão. O provedor pode armazenar o histórico. As permissões e os custos dependem da CLI escolhida.

A CLI também aceita `--agent claude` ou `--agent opencode` em `cli harness`. O modo padrão é `--agent codex`. A conexão não depende de registro global e não reutiliza terminais SSH arbitrários. Os cursores seguem as chamadas agent_cursor e a última camada de cada prévia JSX.

Em **Web**, pesquise no Pinterest ou abra uma página e clique em **Criar canvas**. A captura local lê textos e fundos da área visível após o JavaScript da página ter rodado. Ignora campos de formulário, iframes, imagens e conteúdo editável. Revise qualquer conteúdo privado antes de compartilhá-lo com agentes. A busca do agente usa search_pinterest e depende do acesso permitido pelo site.

Em **Componentes**, insira instâncias dos quadros principais e variantes. No inspetor de um componente, **Criar variante** duplica a árvore como outro componente da família. Edite o nome e as propriedades da nova variante. Na camada de instância, **Restaurar propriedades** retoma a herança dos campos alterados, preservando a posição da raiz.

### Salas da ponte

Com a ponte HTTP em execução, abra `ws://127.0.0.1:4874/rooms/ID_DO_PROJETO` usando o mesmo cabeçalho Authorization Bearer da ponte em um cliente nativo sem Origin. A porta pode ser configurada por IMHOTEP_PORT. Os eventos ready, joined e left identificam conexões efêmeras. As chamadas MCP HTTP bem-sucedidas enviam cursor, draft e changed. Ao receber changed, releia collab_state. Edições locais feitas fora da ponte exigem nova consulta. A sala não transporta o documento. O token concede acesso à ponte inteira. Para acesso externo use um proxy autenticado com TLS. Execute `bun run verify:live` com IMHOTEP_BIN definido e Chromium disponível para testar localmente.

### Atualizações portáteis

Em **Agentes**, ative **Baixar atualizações ao iniciar** para consultar a última release estável pública do GitHub. É necessário publicar uma release vX.Y.Z com o pacote da plataforma e digest SHA-256 fornecido pelo GitHub. Artefatos de workflow por si só não entram no canal. O app valida tamanho e hash antes de salvar em data/updates. Para instalar, extraia em uma pasta nova e abra o novo executável com --data-dir apontando para a pasta de dados anterior. O download é opcional e não substitui arquivos do editor aberto.

## Agente externo no canvas aberto

Abra um canvas na janela do Imhotep. É possível usar o editor sem o chat do Kendrick e sem configurar uma API no Imhotep.

- No Windows, execute `.\Imhotep.exe codex` na pasta extraída. No Linux, use `./imhotep codex`. Isso abre o Codex CLI com o servidor da instalação atual por stdio só nesta sessão. Para usar um diretório de dados específico, coloque `--data-dir CAMINHO` antes de `codex` e use a mesma opção ao abrir o editor.
- Para registro persistente, use Agentes no editor e reinicie a sessão do Codex que lê esse perfil. O comando `codex mcp list` permite conferir o caminho. O Imhotep preserva uma configuração anterior divergente. Registrar no Codex local não registra um app no ChatGPT na nuvem.
- Na VM, use o transporte SSH descrito acima para executar o MCP no computador do editor, ou a ponte HTTPS abaixo. Um servidor iniciado com um banco SQLite na VM grava na VM.

Experimente pedir “No Imhotep, consulte o canvas ativo e crie nele uma tela fiscal. Confirme que a janela carregou o quadro, renderize e revise o PNG.”

1. `get_active_canvas` consulta a janela em execução. Se a galeria estiver aberta, abra o projeto desejado. Se houver várias janelas, confira o nome do projeto e use somente uma janela por pasta de dados.
2. Envie `draw_on_canvas` com sessionId, projectId, pageId e baseRevision da resposta, um operationId único, author e jsx. Use um Frame raiz. Omitir x e y posiciona o novo quadro à direita dos existentes. A gravação usa a revisão informada. Para retomar após uma falha de transporte repita os mesmos argumentos, incluindo o mesmo operationId.
3. `saved` confirma persistência. `editorConfirmed` confirma que o editor carregou a revisão, selecionou a camada e posicionou a câmera. Não atesta que a janela está em primeiro plano. Se o usuário trocar de página durante o processo, o desenho pode estar salvo sem confirmação. Consulte o projeto antes de repetir. Para inspecionar pixels, chame `render_frame` com projectId e frameId.
4. O SDK em `integrations/studio/sdk/client.mjs` exporta studio(endpoint, token) para clientes de servidor. Use connect(), active(), draw(contexto, jsx, autor, id), render(recibo) e call(nome, argumentos). Proteja o token e guarde o ID antes de enviar.

## Conexão OAuth para ChatGPT

O comando `Imhotep.exe bridge` ou `./imhotep bridge` usa o Bun incluído e a mesma resolução de dados do aplicativo. Mantenha o processo em execução. O padrão é 127.0.0.1:4874. O modo local aceita IMHOTEP_BRIDGE_TOKEN. Para OAuth, configure todas as variáveis a seguir no processo da ponte. Nesse modo o token estático é desativado.

| Variável | Valor |
|---|---|
| IMHOTEP_RESOURCE | URL HTTPS pública completa terminada em /mcp, também usada como audiência do token |
| IMHOTEP_ISSUER | Emissor HTTPS exato do provedor OAuth |
| IMHOTEP_JWKS | URL HTTPS das chaves públicas do emissor |
| IMHOTEP_SUBJECT | Identificador sub da conta autorizada |
| IMHOTEP_ALLOW_EDITS | 1 para habilitar escrita junto com o escopo imhotep:write |

Use um provedor OAuth compatível com o cliente, com autorização por código e PKCE, e tokens de acesso JWT RS256 ou ES256 com exp, iss, aud, sub e scope. Exija imhotep:read e conceda imhotep:write apenas a quem deve editar. O acesso alcança todos os projetos desta pasta. Prefira uma pasta separada para projetos compartilhados. O provedor deve cadastrar o cliente e as URLs de retorno informadas pelo ChatGPT ou oferecer registro compatível. O Imhotep valida os tokens e não hospeda o login.

Encaminhe via proxy HTTPS ou túnel privado autorizado as rotas /mcp, /.well-known/oauth-protected-resource e /.well-known/oauth-protected-resource/mcp para a ponte, preservando Authorization e WWW-Authenticate. Não publique a porta diretamente. O adaptador é destinado a chamadas de servidor sem Origin. No ChatGPT, em uma conta com suporte a apps MCP personalizados e escrita, cadastre IMHOTEP_RESOURCE com OAuth, autorize e confira se get_active_canvas e draw_on_canvas aparecem. O segundo exige edição habilitada no servidor e na conta. Nenhum túnel é aberto pelo instalador.

### Testes opcionais com o editor

Use um projeto descartável aberto. Defina IMHOTEP_TEST_PROJECT com o ID exato. Cada verificação a seguir cria um quadro real. Para `bun run verify:active`, informe IMHOTEP_URL e IMHOTEP_BRIDGE_TOKEN. Para `bun run verify:codex`, informe IMHOTEP_BIN e IMHOTEP_DATA_DIR e tenha o Codex CLI no PATH. Esse teste chama o app-server experimental em perfil temporário e não solicita um turno de modelo.

No portátil 0.9, também é possível executar imhotep update e imhotep rollback. Consulte o [guia](docs/Studio-0.9.md).
