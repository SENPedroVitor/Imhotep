# Imhotep Studio 0.9

## Edição

Use Fixed para dimensões explícitas, Fill para ocupar o espaço disponível e Hug para ajustar ao conteúdo no layout automático. A distribuição horizontal e vertical usa irmãos em layout livre. Ative a grade para ver as réguas. No inspetor, experimente o campo Trecho em negrito e troque variantes de mesma estrutura na família. O histórico permite restaurar propriedades da camada. Máscaras vetoriais recortam os irmãos seguintes até a próxima máscara.

## Agentes e referências

Confirme o projeto com get_active_canvas. Execute review_layout nas larguras 390, 768 e 1440. Verifique os avisos de contraste, tokens, sobreposição e corte no render_frame. A medida de texto é estimada. Pré-visualize repair_text antes de confirmar o aumento de altura com apply, baseRevision, author e operationId. Confira novamente o resultado com compare_frames. edit_vector permite editar os controles Bézier e subdividir segmentos. copy_component cria cópias independentes entre projetos.

No navegador, use Página inteira para importar o DOM renderizado (até 32 mil px e 850 itens). Imagens podem ficar de fora por restrições de origem e tamanho. Para organizar referências, salve capturas da área visível em quadros do projeto. Confira dados privados antes de compartilhar.

## Entrega

Exporte prototype para abrir o HTML interativo no navegador. Smart Animate interpola elementos simples com nomes únicos. O formato tokens inclui modos. Vue, Svelte, Flutter e React Native encapsulam SVG. Para os dois últimos use flutter_svg e react-native-svg, respectivamente. Esses componentes preservam o desenho e ainda precisam de controles funcionais.

Use um caminho novo para gerar o arquivo de propriedades. Edite os valores permitidos e aplique na mesma revisão.

```sh
imhotep cli sync PROJECT tela.ts
imhotep cli sync PROJECT tela.ts --apply
```

O importador lê os dados gerados sem executar TypeScript. Não reconverte código arbitrário.

## Instalação

Feche o editor e faça backup de data. No portátil, rode o executável original com update para instalar a versão estável ao lado da atual. Use rollback no mesmo executável para voltar à base. Isso preserva os dados atuais. Para recuperar dados antigos, com o editor fechado, faça uma cópia da base atual e restaure um dos três snapshots de data/recovery. Use o gerenciador de pacotes para DEB e RPM. Substitua o arquivo para atualizar AppImage. Confira SHA256SUMS.txt. A assinatura do Windows depende de certificado.

## Evidência de maturidade

Na validação local do 0.9, passaram 38 testes Rust e 33 testes Bun. Em verify:semantic, o exemplo fiscal teve zero divergências de geometria nas 40 caixas em nove combinações de largura e instante. A coincidência exata de pixels variou de 96,335% a 98,3944%. Esse resultado vale para o exemplo. Não mede paridade geral com outros editores.

Para repetir, compile o binário e defina IMHOTEP_BIN com o caminho absoluto. Com Bun e Chromium disponíveis, execute bun test e os scripts verify:engines, verify:live, verify:delivery e verify:semantic com bun run. Execute verify:window em sessão gráfica Linux ou Xvfb. Os testes incluem sessões simuladas, servidor local, protótipo no Chromium e atualização simulada. Resta validar sessões externas reais e uso prolongado em máquinas de usuários.
