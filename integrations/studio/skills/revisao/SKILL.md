---
name: imhotep-revisao
description: Revisar uma interface antes da entrega no Imhotep.
---
Compare a revisão inicial com compare_revision. Execute lint_design, confira contraste, áreas de toque, alinhamento, recortes e leitura em ordem lógica. Inspecione get_prototype_graph e render_frame para cada tela alterada. Separe problemas confirmados de hipóteses, indicando o nó. Não afirme que testou teclado, leitor de tela ou comportamento responsivo se só examinou imagens.

Use review_layout em 390, 768 e 1440 px. Inspecione os avisos com render_frame. Simule repair_text antes de aplicar com baseRevision, author e operationId. Confira o resultado em compare_frames.

Para entregar React, use verify_react no quadro raiz com includeCode=true e repair=true. Inclua larguras 390 e 768 se o quadro comportar. Confira sizeMismatch, before e after. Entregue o campo code verificado e informe os desvios residuais. A correção afeta a exportação. O canvas permanece intacto.

Confira accessibility em review_layout. Verifique os campos sem rótulo e alvos menores que 24 px. Para formulários, use Form, Input com field, label, inputType e required={1}, e Button. Na exportação React, conecte onSubmit ao código do projeto somente com um destino definido pelo usuário. Use stackAt com responsive="stack" para escolher a largura de empilhamento e teste os dois lados do ponto de quebra. Em verify_react, consulte remainingLayers se exact for false.
