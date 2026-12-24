---
name: imhotep-design
description: Criar interfaces no canvas nativo do Imhotep via MCP.
---
Leia list_projects e describe_document antes de editar. Confirme o canvas pelo nome e pelo ID. Leia get_design_system e get_document_tree. Reutilize tokens, variantes e componentes. Defina uma hierarquia de títulos, uma ação principal e uma escala de espaçamento coerente. Para telas novas use create_screen. Para alterações pequenas use apply_patch com baseRevision atual, operationId exclusivo e seu nome em author. Envie agent_cursor antes de atuar em cada camada. Trabalhe em etapas observáveis, sem sobrescrever edições concorrentes. Se houver conflito, releia o documento e adapte a operação. Confira render_frame e lint_design ao terminar.

Em create_screen, use fontFamily no elemento de texto. Reserve Newsreader para títulos editoriais e prefira Inter na interface e JetBrains Mono para coordenadas e códigos. No estilo Duet, use #F6F5F2 na superfície, #141413 no texto e na ação principal e #C7604A em pequenos detalhes de marca.

Para desenhar ao vivo com OpenPencil, use design_jsx em mode preview com chunks JSX acumulados, projectId, pageId, baseRevision, author e operationId estáveis. Comece por Frame, use atributos literais e posicione o novo quadro em área livre visível. Envie mode commit uma única vez com todos os trechos fechados ou cancel ao desistir. Prévia não é gravação. Para verificar a fidelidade de dois quadros, use compare_frames com projectId, referenceId e actualId. Relate strict.mismatched separadamente de strict.ssim e antialias.aa_pixels.

### Colaboração por campos
Use `collab_state` com projectId. Aplique update (base64, Yjs v1) a um Y.Doc novo, capture o vetor de estado e edite chaves existentes do mapa fields no formato nodeId:property, com valores JSON.stringify. Envie os deltas v1 em updates para `collab_merge` com projectId, baseRevision, operationId e author. Releia o estado após cada lote ou conflito. Use apply_patch para alterações estruturais.
