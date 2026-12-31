# Do pedido à entrega

Abra um projeto, registre o cliente em **Agentes e skills** e selecione-o no Kendrick. Clique em **Entregar React** ou digite um pedido como este.

> /entregar Crie um quadro fiscal de 1080 px com três indicadores e uma lista de notas. Empilhe os indicadores no celular. Confira a versão original e as larguras de 390 e 768 px. Mostre onde foi salvo e o que ainda está diferente.

O cliente precisa ter acesso ao MCP da máquina em que o editor está aberto. O atalho orienta o agente externo. O resultado depende da execução da ferramenta pelo cliente. Abra **Entregas** na tela inicial ou **Abrir pasta de entregas** no painel Dev. Em uma VM, os arquivos ficam na VM.

![Relatório da entrega de teste com 96,97% de pixels idênticos](media/entrega-0.14.jpg)

## Contrato da entrega

1. Consulte get_active_canvas e confirme projeto, página e sessão. Use os identificadores retornados, a baseRevision e um operationId exclusivo por pedido.
2. Chame deliver_screen com esses campos, author e jsx contendo um Frame raiz. Para o React responsivo, use layout horizontal e responsive="stack" quando as colunas precisarem empilhar. A ferramenta aceita até três larguras adicionais de 240 px até a largura original. Se omitidas, escolhe 390 e 768 px quando menores que o quadro.
3. Verifique saved e editorConfirmed. O primeiro comprova persistência. O segundo confirma a seleção no editor. Se houver falha de transporte, repita os mesmos argumentos e operationId. O desenho permanece único e cada execução de exportação pode criar uma nova pasta.
4. Consulte delivery.directory. A subpasta em exports reúne index.html, Canvas.png, Design.tsx e Report.json. A auditoria de layout considera somente o quadro criado. A comparação do PNG nativo com React usa Chromium, Chrome ou Edge.
5. Confira delivery.verified antes de interpretar delivery.targetMet. O alvo padrão é 100% de pixels idênticos em todas as larguras verificadas. O parâmetro target ajusta o percentual. includeCode inclui o TSX na resposta. Em caso de falha do navegador, verificationError explica o motivo e o TSX original permanece disponível. Se a exportação falhar, confira delivery.error antes de tentar novamente. Não crie outro quadro para corrigir uma exportação.

A ponte HTTP exige permissão de escrita para deliver_screen. Configure o cliente para aguardar até 130 segundos. O relatório visual mede o PNG exportado e o React no Chromium. A janela nativa pode usar outra rasterização.

## Código por camada

Em **Dev → Camadas editáveis**, selecione um destino. Os mesmos formatos estão disponíveis em export_code e na CLI.

| Destino | Formato | Arquivo |
|---|---|---|
| Vue | vue-layers | Layers.vue |
| Svelte | svelte-layers | Layers.svelte |
| React Native | react-native-layers | Layers.tsx |
| Flutter | flutter-layers | layers.dart |
| SwiftUI | swiftui-layers | Design.swift |

Texto, superfícies e formas básicas são emitidos no formato do destino. O exportador usa posições e dimensões resolvidas para o quadro selecionado. Nós complexos, imagens, pinturas avançadas e grupos com máscaras podem virar PNGs individuais. Sombras, recortes internos, rotação de grupos, interações e responsividade não são integralmente reproduzidos. Disponibilize as fontes usadas no projeto de destino. As referências SVG e PNG anteriores permanecem disponíveis.

## Testes e pendências para 1.0

| Critério | Evidência e limites |
|---|---|
| Entrega na janela | verify-window testa seleção, arquivos, repetição sem quadro duplicado e código recuperável após falha de verificação. verify-codex usa o cliente app-server com um projeto descartável. |
| Fidelidade | A entrega fiscal ilustrada obteve 96,97% em 390 px. O exemplo maior de verify-motion permanece em 98,30%, 97,72% e 95,12% nas larguras de 1080, 768 e 390 px. A meta de 100% permanece aberta. |
| Código de destino | Na tela fiscal, os compiladores de Vue e Svelte aceitaram os arquivos. O TSX React Native foi transpilado. Ainda é preciso executar testes nativos de iOS, macOS, Android e Flutter e avaliar o resultado renderizado. |
| Clientes externos | Codex app-server confirmou o quadro e recuperou o PNG. Claude Code e OpenCode passaram na conexão. Faltam testes simultâneos de ponta a ponta com os três modelos e contas habilitadas. |
| Distribuição | Os instaladores precisam passar pelos jobs de Linux e Windows. Para autenticar o editor no Windows, a automação de assinatura requer certificado. |

Continuam em aberto os demais itens do [checklist de produto](Studio-0.13.md), incluindo WebView nativa, recursos vetoriais avançados, auditoria de acessibilidade e testes de carga.
