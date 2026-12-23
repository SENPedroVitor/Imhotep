# Imhotep Studio Desktop

Extraia o pacote inteiro e mantenha a pasta engine ao lado do executável. A janela é nativa em Rust com egui e Macroquad. O motor local usa o Bun incluído no pacote. O canvas é de acompanhamento. A criação e a edição são feitas por agentes via MCP ou pela CLI.

- Windows x64 — abra Imhotep.exe. A compilação não tem assinatura digital.
- Linux x64 — execute `./Imhotep`. Se necessário, use `chmod +x Imhotep engine/bun`. Requer ambiente gráfico X11 ou XWayland, OpenGL e glibc recente. Testado no Debian 13.
- O primeiro início cria um exemplo com biblioteca e tela de assinatura. Selecione telas na barra esquerda, ajuste o zoom e clique em Exportar. O HTML inclui o documento completo. Os componentes React e Tailwind são visuais.
- Os projetos ficam em Imhotep/data na pasta do usuário. A pasta Imhotep/Exportacoes recebe os arquivos gerados. Faça backup antes de mover o banco. Defina IMHOTEP_HOME para usar outro diretório ou IMHOTEP_DATA_DIR para apontar para um banco existente.
- O motor escuta em 127.0.0.1:4173. Se já houver um servidor Imhotep nessa porta, o app se conecta a ele e usa os dados desse servidor. PORT pode definir uma porta diferente. Feche o app antes de mover a pasta. Use uma sessão local confiável, pois a API permite acesso aos projetos por processos locais.
- Para usar MCP, copie a entrada imhotep de Imhotep/imhotep-mcp.json para a configuração de seu cliente. O app gera esse arquivo a cada início. Mantenha o app aberto. Use list_projects, get_design_system e create_screen para começar.

## Navegar no canvas

Escolha um projeto no topo. Na aba Design, use as setas para recolher grupos e selecione uma camada para centralizá-la. As abas Componentes e Tema mostram a biblioteca e os tokens do projeto. O inspetor à direita exibe propriedades em modo de leitura. Exportar utiliza a tela raiz da camada selecionada.

Arraste para mover o canvas e use a roda para ampliar em torno do cursor. Clique na porcentagem para ajustar as telas. A barra vertical reúne seleção, mão, ajuste, centralização e histórico. Clique no último ícone para abrir a janela móvel de atividade.

## Compilar a partir do repositório

Instale Rust estável e Bun 1.3.14. No Windows, use as ferramentas C++ do Visual Studio com Rust MSVC ou uma toolchain GNU compatível. Na raiz do código:

```sh
bun install --frozen-lockfile
bun test
bun run desktop
```

Para empacotar para a máquina atual, use `cargo build --release --locked --manifest-path desktop/Cargo.toml` e `bun run package:desktop`. O resultado aparece em artifacts. O empacotador aceita também três argumentos para compilação cruzada, na ordem plataforma (linux ou win32), caminho do binário Rust e caminho do Bun para o destino.
