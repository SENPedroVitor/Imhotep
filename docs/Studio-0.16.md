# Studio 0.16

## Agentes locais e SSH

Em **Agentes e skills**, use **Ao iniciar** para ativar o registro automático por cliente. A escolha fica na pasta de dados. O Imhotep confere as ferramentas presentes no PATH ao abrir e detecta novas instalações a cada 30 segundos. O registro preserva servidores existentes. Uma sessão já aberta pode exigir reinicialização. Desativar a preferência mantém as configurações já gravadas.

Quando o editor estiver em outra máquina, configure o cliente MCP para iniciar o comando abaixo. Substitua o alias e os caminhos pelos do computador que hospeda o editor. Use caminhos sem espaços.

```sh
imhotep mcp-ssh studio-vm --binary /opt/imhotep/imhotep --remote-data /home/pedro/imhotep/data
```

O OpenSSH precisa reconhecer o host e autenticar sem interação. A conexão começa quando o cliente inicia o transporte. O comando não entra em sessões de terceiros. Para o ChatGPT remoto, use a ponte HTTP autenticada com HTTPS e habilite a permissão de edição quando necessário.

## Painel de referências

1. Abra um projeto. Use o navegador em **Captura** e compartilhe a aba desejada com o agente.
2. Peça ao agente que consulte get_active_canvas e use capture_moodboard com os identificadores da sessão e da página, revisão, autor e identificador único da operação.
3. Confira o quadro, a imagem, os blocos de cores e as amostras de texto. O conteúdo da página é externo e a captura fica no histórico do projeto. Revise os dados visíveis antes de compartilhar. A máscara de campos não cobre todo texto sensível.

O modo WebView permanece privado. Use search_pinterest para pesquisa quando o site permitir. O agente pode capturar a área visível compartilhada. Uma captura não reproduz os componentes funcionais do site.

![Painel criado pelo MCP no editor Linux a partir de uma página local compartilhada no navegador lateral](media/referencias-0.16.png)

## Formulários e responsividade

Envie um Frame como o exemplo a design_jsx ou deliver_screen.

```jsx
<Frame width={1100} height={450} layout="horizontal" responsive="stack" stackAt={800} gap={30} tabletGap={12} mobilePadding={16}>
  <Frame width={300} height={120} fill="#E5EBE6">
    <Text fontSize={26} tabletFontSize={22} mobileFontSize={18}>Contato</Text>
  </Frame>
  <Form width={320} height={200}>
    <Input x={10} y={10} width={260} field="email" inputType="email" required={1} label="Email" placeholder="Email"/>
    <Button x={10} y={80} width={200} fill="#2277ff" color="#FFFFFF">Enviar</Button>
  </Form>
</Frame>
```

O ponto de quebra é inclusivo. Em 800 px as colunas empilham. Em 801 px voltam à horizontal. Os ajustes de tablet valem até 960 px e os de celular até 600 px. A prop React onSubmit recebe o ID do formulário e um FormData. O componente impede a navegação padrão e não escolhe um servidor de destino.

## Revisão e recuperação

- review_layout inclui accessibility para campos sem rótulo e alvos pequenos. Revise os avisos manualmente.
- verify_react compara várias larguras. Só aceita uma alteração que reduza a contagem de pixels diferentes em ao menos uma largura sem piorar contagem ou erro nas demais. exact indica igualdade em todas as amostras. remainingLayers contém candidatos entre as diferenças detectadas.
- design_branch combina edições de propriedades distintas e lista as camadas em combined. Alterações concorrentes incompatíveis continuam em conflicts. Objetos e listas são tratados como propriedades inteiras. A integração cria um terceiro projeto.
- A sincronização de variantes consegue identificar eixos literais como size sem exigir uma prop variant. Use data-imhotep-id para remover ambiguidades.
- O inicializador portátil usa a instalação base se o marcador de versão estiver inválido ou se faltar o executável, o Bun ou a ponte HTTP no pacote atualizado. Use rollback para remover o marcador e preservar os projetos.
