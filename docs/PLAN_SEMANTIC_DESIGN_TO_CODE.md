# Plano de melhoria — Design-to-Code semântico e Motion Engine

> Plano original. A [implementação atual](SEMANTIC.md) cobre a prova de conceito e documenta os limites de cada adaptador.

## Problema

O Imhotep já possui um canvas editável, renderização vetorial, componentes, tokens, recursos de motion, avatares e exportadores. Porém, reproduzir a aparência de uma tela em HTML/TSX não significa integrá-la ao código real de um produto. O objetivo é preservar também a intenção da interface, sua estrutura, seus estados, suas animações e o vínculo com componentes existentes.

## Objetivo

Criar uma ponte bidirecional entre design e implementação, em que pessoas e agentes possam desenhar uma interface e levá-la ao projeto de software sem reconstruir manualmente suas camadas. A fonte visual continua editável no Imhotep; o código final utiliza a arquitetura e os componentes do aplicativo.

## 1. Modelo semântico do documento

- Identificar o papel de cada elemento: botão, input, formulário, tabela, navegação, card, ícone, avatar, diálogo e outros.
- Separar texto, geometria, estilo, propriedades, eventos e estados.
- Permitir composição e instâncias reutilizáveis. Um botão não deve se resumir a um retângulo e um texto.
- Manter compatibilidade com documentos anteriores; metadados semânticos podem ser adicionados sem alterar sua aparência.

## 2. Design System e componentes

- Tokens compartilhados de cor, tipografia, espaçamento, radius e elevação.
- Componentes com contrato explícito: props, slots, variantes e estados (hover, focus, pressed, disabled, loading e error).
- Reutilizar componentes do documento e do repositório de código, sem criar variantes duplicadas desnecessariamente.
- Manter estilização separada da lógica do produto.

## 3. Conexão com repositórios (Code Connect)

Um catálogo local lê os componentes do projeto autorizado pelo usuário e relaciona cada elemento semântico a um componente real.

Exemplo:

```json
{
  "component": "Button",
  "source": "./components/ui/Button.tsx",
  "props": { "variant": "primary", "size": "md" },
  "slots": { "children": "Continuar" },
  "events": { "onClick": "submitForm" }
}
```

- A correspondência pode ser sugerida pelo agente e confirmada pelo usuário.
- Se o componente já existe, importar e reutilizar; se não existe, gerar um componente novo com nome claro.
- Mapear eventos a contratos e handlers reais, sem inventar endpoints, credenciais ou lógica de negócio.
- A geração deve produzir um diff previsível, não substituir arquivos inteiros indiscriminadamente.
- Ler somente os repositórios autorizados. Não enviar segredos nem arquivos privados a provedores externos sem autorização.

## 4. Motor de layout responsivo

Converter auto layout e constraints do canvas em Flexbox, CSS Grid, breakpoints, min/max, gap, overflow e tipografia fluida. Usar posicionamento absoluto somente onde for necessário, como overlays, ilustrações e composições livres.

Renderizar os mesmos componentes em desktop, tablet e mobile para verificar o comportamento do layout.

## 5. Motion Engine — animações e mascotes

**Objetivo:** animações editáveis do canvas devem virar comportamento executável na aplicação, preservando timing, curvas e estados. Não exportar apenas uma imagem estática, um GIF ou um vídeo quando o destino é uma interface interativa.

### Modelo declarativo de motion

- Timeline com keyframes, duração, delay, easing/spring, repetição e propriedades animáveis (posição, escala, rotação, opacidade e, quando suportado, path).
- Triggers como entrada/saída, hover, clique, foco, mudança de estado e eventos do agente.
- Variantes de transição para componentes: botão pressionado, menu abrindo, sidebar recolhendo, troca de página e feedback de sucesso/erro.
- Reutilizar presets de movimento publicados no design system; não exigir que cada agente redesenhe as curvas.
- Respeitar `prefers-reduced-motion`, permitir interromper/cancelar animações e separar transições de feedback das decorativas.

### Avatares de agentes

Integrar o contrato de avatar já existente ao motor de motion. A geometria, olhos e estilo são parte do design; a máquina de estados descreve o comportamento.

```json
{
  "component": "KendrickAvatar",
  "definition": "step-pyramid",
  "initial": "idle",
  "states": [
    "idle", "thinking", "working", "waiting", "blocked", "done"
  ],
  "transitions": [
    { "event": "task.started", "from": "idle", "to": "thinking" },
    { "event": "tool.started", "to": "working" },
    { "event": "approval.required", "to": "waiting" },
    { "event": "task.failed", "to": "blocked" },
    { "event": "task.completed", "to": "done" },
    { "event": "animation.completed", "from": "done", "to": "idle" }
  ]
}
```

O exemplo é um contrato proposto. O app em execução fornece os eventos reais; o avatar nunca inventa que uma tarefa foi concluída porque uma animação terminou. Tratar atividades simultâneas, cancelamento, reconexão e falta de sinal para evitar estados incorretos.

### Adaptadores de exportação

- **Web/React:** gerar CSS transitions/keyframes ou Web Animations API e, opcionalmente, um adaptador para bibliotecas de motion já usadas pelo aplicativo.
- **Mascotes:** exportar SVG e definição JSON, mantendo geometria e expressões; quando existirem efeitos sem correspondência exata, sinalizar a limitação.
- **Nativo:** evoluir um adaptador Rust para reproduzir a mesma timeline e máquina de estados usando recursos nativos do Studio. Não duplicar a lógica de estado entre plataformas.
- GIF/MP4 ficam como formatos opcionais para prévias e documentação, não como substituto do componente interativo.

## 6. Exportação inteligente e verificação

Produzir React/TypeScript organizado em componentes, tokens, estilos, layout responsivo e contratos de eventos. Quando o destino tiver uma biblioteca de componentes, usar os vínculos do catálogo em vez de gerar duplicatas.

Fluxo:

1. Agente desenha e atribui semântica.
2. Motor resolve componentes e tokens.
3. Exportador gera ou atualiza o código.
4. Renderizador abre a interface compilada em ambiente isolado.
5. Comparação visual com canvas original, em múltiplos tamanhos e estados.
6. Agente corrige divergências; usuário revisa o diff.

Para animações, comparar frames-chave e testar transições sob eventos reais e fictícios controlados. Medir duração, comportamento interrompido e acessibilidade. Validar também compilação e lint, sem afirmar que a lógica de negócio está pronta apenas porque o visual renderiza.

## Etapas de implementação

| Fase | Entrega | Critério de aceite |
| --- | --- | --- |
| 1. Modelo semântico | Button, Input, Card, Table e Navigation; tokens e props | Exportar os componentes com estrutura React reutilizável, sem converter tudo em coordenadas absolutas |
| 2. Code Connect | Catálogo local, mapeamento para componentes existentes e diff | Reaproveitar um componente real do aplicativo e compilar sem duplicação |
| 3. Motion | Timeline, presets, triggers e estados de avatar; exportação CSS/React | Mascote muda de estado com eventos; transições preservadas e reduced motion respeitado |
| 4. Fidelidade | Render e comparação visual em desktop/mobile e frames-chave | Diferenças identificadas com relatório e render reproduzível |
| 5. Adaptador nativo | Manter contrato compartilhado de motion no Rust | O mesmo documento descreve comportamento compatível no canvas nativo e na exportação |

## Prova de conceito

Desenhar uma tela fictícia de conferência de notas fiscais inspirada no ContSantos, com formulário, tabela, navegação e o mascote pirâmide. Exportar uma interface React que reutilize componentes reais de um projeto de teste. O mascote deve reagir a eventos simulados de início de tarefa, execução, espera, erro e conclusão.

A prova passa quando a tela compila, responde em mais de um tamanho e reproduz a aparência e os estados sem exigir reconstrução manual do desenho. Nenhum dado fiscal real precisa ser utilizado.

## Fora do escopo inicial

- Implementação automática de regras de negócio ou acesso a serviços de produção.
- Reescrita integral do motor Rust/JS existente.
- Compatibilidade com todos os frameworks e todos os efeitos de animação em uma única etapa.
- Treinamento de novos modelos de IA.

**Status:** primeira implementação executável em [Design-to-Code e motion](SEMANTIC.md). Consulte os limites e as etapas de validação antes de integrar.
