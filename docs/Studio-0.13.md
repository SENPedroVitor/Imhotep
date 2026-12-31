# Studio 0.13

Abra um projeto, registre o cliente em **Agentes e skills** e inicie uma nova sessão do agente. Experimente o seguinte pedido.

> Confirme o canvas ativo, leia design_memory e crie uma proposta com design_branch. Desenhe um painel de vendas com cartões empilháveis. Use studio_review no quadro para testar a largura original, 768 e 390 px. Mostre o PNG, a comparação com React e os conflitos antes de integrar.

## Checklist do produto

| Frente | O que pode ser usado | O que ainda falta |
|---|---|---|
| 1. Revisão visual | studio_review reúne auditoria, simulação de ajustes de texto e teste do React em até quatro larguras. | Julgamento de hierarquia visual e correção autônoma geral por referência. |
| 2. Exportação | O painel Dev oferece uma referência SwiftUI para iOS e macOS com PNG embutido. Vue, Svelte, Flutter e React Native usam SVG. React permite medir diferenças por camada. | Componentes nativos editáveis nesses cinco destinos e equivalência universal de pixels. SwiftUI ainda precisa de compilação em plataforma Apple. |
| 3. Agentes | Registro local de Codex, Claude Code e OpenCode pelo painel. Ponte MCP autenticada para acesso remoto configurado pelo usuário. | Reconexão automática em todo cliente, sessões SSH arbitrárias e validação simultânea dos três modelos com solicitações em linguagem natural. |
| 4. Navegador | Favoritos locais, 24 páginas recentes em memória, abas, recorte e referências. Alterar a URL revoga o compartilhamento. | WebView nativa, vídeo fluido e criação autônoma de painéis de referências. O painel ainda usa capturas do Chromium. |
| 5. Design | layout_grid distribui irmãos livres usando as dimensões reais de cada linha e coluna. | Grade dinâmica persistente pelo novo comando, operações booleanas paramétricas, redes vetoriais, mesh gradients e herança completa de bibliotecas. |
| 6. Protótipo | O HTML preserva entradas durante a sessão, mostra foco, hover e pressão, respeita controles desativados e fecha sobreposições com Escape. Há Smart Animate entre elementos com nomes correspondentes. | Envio de formulários a serviços reais, elementos fixos arbitrários e paridade dessas interações em todos os exportadores. |
| 7. Memória | Preferências persistentes pelo painel, componentes ordenados por frequência, detecção de nomes repetidos e DESIGN.md. | Inferência contextual de preferências e deduplicação por semelhança visual. |
| 8. Colaboração | Histórico visual das 100 últimas revisões, reprodução, criação de propostas e integração de camadas em um terceiro canvas. | Aprovação por papéis e integração automática de metadados, ordem de empilhamento e edições concorrentes na mesma camada. |
| 9. Extensões | Catálogo local com tipos de acesso, ativação, desativação, download por link permanente do GitHub e SDK Bun para empacotar módulos. | Loja pública, atualização automática e permissões granulares adicionais. |
| 10. Produto | Atalhos iniciais, miniaturas limitadas com fontes embutidas, configuração de assinatura no CI, diagnóstico e recuperação. | Certificado de produção, auditoria de acessibilidade, localização completa, tutorial interativo e testes de carga extensivos. |

## Revisão sem sobrescrever o original

- Para auditar o documento, passe projectId a studio_review. Informe frameId para comparar o React de um quadro raiz. As larguras adicionais precisam estar entre 240 px e a largura do quadro. target é uma porcentagem de pixels idênticos, por padrão 100. Use includeCode para receber o TSX. O teste exige um Chromium compatível.
- A análise de layout cobre o documento inteiro. As operações sugeridas podem incluir outros quadros. Confira a lista antes de chamar apply_patch com a revisão retornada. A verificação React usa a proposta simulada. O campo targetMet se refere à comparação de pixels. A auditoria de layout é separada e pode conter alertas mesmo com 100%.
- A prévia de layout_grid exige projectId, nodeIds e columns. gap usa 16 px por padrão. A ordem da lista define as células e a primeira camada define a origem. Para gravar, acrescente apply true, author, operationId e baseRevision.
- design_branch com action fork recebe projectId e revision opcional. Guarde projectId, branchId e revision retornados. Edite somente o branchId. Para comparar, envie esses três campos com action preview. Para salvar, use action merge com os mesmos campos mais baseRevision e branchRevision recebidos da prévia. A mesclagem trabalha por ID de camada, mantém o original e a proposta e cria um canvas integrado. Confira a ordem das camadas novas. Alterações de metadados da proposta são recusadas.

## Conexão e privacidade

O registro OpenCode altera o arquivo opencode.json do diretório de configuração padrão, faz uma cópia .bak quando já há arquivo e preserva registros existentes. Se usar OPENCODE_CONFIG ou JSONC, configure manualmente. Não há acesso automático a sessões remotas ou credenciais de outro cliente.

Favoritos persistem em favorites.json e incluem o endereço completo. Evite salvar links com dados privados. O botão Limpar junto de Recentes limpa apenas o histórico em memória do painel.

## Criar e instalar extensões

O [SDK](../integrations/studio/extensions/sdk.ts) empacota o módulo descrito no [guia WebAssembly](Studio-0.12.md).

```sh
bun integrations/studio/extensions/sdk.ts meu-plugin modulo.wasm > meu-plugin.json
imhotep cli install-extension meu-plugin.json
```

Para importar do GitHub, abra o JSON público e pressione Y para obter o link permanente com os 40 caracteres do commit. Cole em **Agentes e skills** e clique em **Instalar**. O arquivo remoto entra desativado. Leia o manifesto e as instruções antes de ativar. Um arquivo local instalado diretamente entra ativo. Desativar bloqueia novos usos pelo Imhotep. Contexto já enviado a um agente externo pode permanecer naquela sessão.

## Distribuição

A automação Windows usa IMHOTEP_SIGNING_PFX_BASE64 e IMHOTEP_SIGNING_PASSWORD como segredos do GitHub Actions. Configure a variável IMHOTEP_REQUIRE_SIGNATURE com valor true para bloquear a distribuição sem certificado. O script verifica o carimbo de tempo e a assinatura quando configurado. O arquivo SHA256SUMS.txt permite verificar integridade independentemente da assinatura.

## Validação local

A conexão MCP foi testada em diretórios temporários com Codex app-server, Claude Code 2.1.45 e OpenCode 1.19.6. O Codex também gravou no editor nativo aberto em Linux e recuperou um PNG. Claude Code e OpenCode fizeram a descoberta e a verificação de conexão. O teste não iniciou conversas com modelos.

Na tela fiscal a porcentagem de pixels iguais entre o PNG nativo e o React no Chromium permaneceu em 98,30% para 1080 px, 97,72% para 768 px e 95,12% para 390 px. Esses números são específicos desse arquivo e desse ambiente.
