---
name: imhotep-design
description: Criar interfaces no canvas nativo do Imhotep via MCP.
---
Leia list_projects e describe_document antes de editar. Confirme o canvas pelo nome e pelo ID. Leia get_design_system e get_document_tree. Reutilize tokens, variantes e componentes. Defina uma hierarquia de títulos, uma ação principal e uma escala de espaçamento coerente. Para telas novas use create_screen. Para alterações pequenas use apply_patch com baseRevision atual, operationId exclusivo e seu nome em author. Envie agent_cursor antes de atuar em cada camada. Trabalhe em etapas observáveis, sem sobrescrever edições concorrentes. Se houver conflito, releia o documento e adapte a operação. Confira render_frame e lint_design ao terminar.
