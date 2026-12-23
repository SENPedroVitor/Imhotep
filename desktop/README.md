# Imhotep Studio Desktop

Extraia o pacote inteiro e mantenha a pasta engine ao lado do executável. A janela é nativa em Rust com egui e Macroquad. O motor local usa o Bun incluído no pacote. O canvas permite edição manual e mostra as mudanças dos agentes ao vivo.

- Windows x64 — abra Imhotep.exe. A compilação não tem assinatura digital.
- Linux x64 — execute `./Imhotep`. Se necessário, use `chmod +x Imhotep engine/bun`. Requer ambiente gráfico X11 ou XWayland, OpenGL e glibc recente. Testado no Debian 13.
- O primeiro início cria um exemplo com biblioteca e tela de assinatura. Selecione telas na barra esquerda, ajuste o zoom e clique em Exportar. O HTML inclui o documento completo. Os componentes React e Tailwind são visuais.
- Os projetos ficam em Imhotep/data na pasta do usuário. A pasta Imhotep/Exportacoes recebe os arquivos gerados. Faça backup antes de mover o banco. Defina IMHOTEP_HOME para usar outro diretório ou IMHOTEP_DATA_DIR para apontar para um banco existente.
- O motor escuta em 127.0.0.1:4173. Se já houver um servidor Imhotep nessa porta, o app se conecta a ele e usa os dados desse servidor. PORT pode definir uma porta diferente. Feche o app antes de mover a pasta. Use uma sessão local confiável, pois a API permite acesso aos projetos por processos locais.
- Para usar MCP, copie a entrada imhotep de Imhotep/imhotep-mcp.json para a configuração de seu cliente. O app gera esse arquivo a cada início. Mantenha o app aberto. Use list_projects, get_design_system e create_screen para começar.

## Navegar no canvas

Escolha o documento e a página na barra esquerda. Recolha grupos pelas setas e clique numa camada para centralizá-la. Os ícones de cubo e de cores no alto da barra abrem a biblioteca de componentes e os tokens. O inspetor à direita exibe propriedades em modo de leitura. Clique numa amostra em Cores da seleção para copiar o código da cor, inclusive de camadas internas.

Arraste para mover o canvas e use a roda para ampliar em torno do cursor. Os controles sobre o canvas permitem selecionar, mover, ajustar as telas, centralizar, mostrar a grade, consultar a atividade e alterar o zoom. Clique na porcentagem para ajustar as telas.

No topo do inspetor, o triângulo abre o protótipo, o globo acessa o navegador, o mascote abre o Kendrick e a seta exporta a tela raiz da seleção.

## Kendrick

Clique no cartão do Kendrick no canto inferior esquerdo. O Imhotep detecta no PATH os executáveis Codex, Claude Code e OpenCode ao iniciar. No Windows, procura os executáveis .exe. Instale e autentique o cliente escolhido antes de abrir o aplicativo. Ao enviar um pedido, o provedor recebe o contexto do documento e da seleção. O painel mostra a última sessão e permite revisar as operações antes de aplicar ou cancelar uma proposta. A aparência do mascote acompanha a sessão.

## Navegador

Clique no globo para ver o protótipo da tela selecionada ou digite um endereço HTTP ou HTTPS. A aba controla uma sessão temporária de Chromium pelo Playwright, com imagem e eventos de entrada na janela Rust. Instale Chromium ou Chrome no Linux ou use o Edge ou Chrome no Windows. Para outra localização, defina CHROMIUM_PATH com o caminho do executável. A sessão usa o sandbox do navegador e não compartilha o perfil pessoal.

Voltar ao projeto mantém a sessão. Fechar encerra o navegador. A aba atende à consulta de páginas e protótipos, com cliques, rolagem, texto e histórico. A atualização por capturas tem latência. Vídeo fluido, áudio, downloads, pop-ups, extensões e gestos complexos não fazem parte desta versão.

Para testar a navegação em uma página local, execute `bun scripts/verify-native-browser.mjs` com um navegador compatível instalado.

## Compilar a partir do repositório

Instale Rust estável e Bun 1.3.14. No Windows, use as ferramentas C++ do Visual Studio com Rust MSVC ou uma toolchain GNU compatível. Na raiz do código:

```sh
bun install --frozen-lockfile
bun test
bun run desktop
```

Para empacotar para a máquina atual, use `cargo build --release --locked --manifest-path desktop/Cargo.toml` e `bun run package:desktop`. O resultado aparece em artifacts. O empacotador aceita também três argumentos para compilação cruzada, na ordem plataforma (linux ou win32), caminho do binário Rust e caminho do Bun para o destino.

## Estúdio

Selecione uma camada e arraste para mover. Arraste a alça inferior direita para redimensionar. Shift permite selecionar camadas do mesmo pai. As setas movem em passos de um pixel e Shift amplia o passo para dez. Em fluxos automáticos, a posição dos filhos segue o layout do pai.

Abra Estúdio para criar telas, editar a seleção, alinhar camadas, ativar réguas, mudar o layout ou aplicar um tema já definido. Em Arquivo, salve em Design ou informe o caminho completo para abrir uma cópia. Salvar novamente substitui o arquivo do mesmo projeto. Equipe reúne comentários, planejamento e aprovação. Revisões compara a tela com o histórico.

No navegador integrado, use Capturar e clique em um elemento. Confira o resultado antes de compartilhar, pois o texto visível pode conter dados privados. O navegador precisa de Chrome, Chromium ou Edge instalado. Leia ESTUDIO.md para usar a CLI dentro de engine com ./bun no Linux ou .\bun.exe no Windows.
