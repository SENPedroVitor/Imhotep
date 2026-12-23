use std::io::{self, BufRead, Write};
use std::path::Path;

use base64::Engine;
use imhotep_core::{describe_document, lint_design, new_id, Document, Operation, ScreenSpec};
use imhotep_export::{export_code, render_png, CodeFormat};
use imhotep_storage::{compare_docs, MutateRequest, SqliteStore};
use serde_json::{json, Value};

pub fn tool_definitions() -> Value {
    json!([
        {
            "name": "list_projects",
            "description": "Lista os projetos persistidos no banco SQLite local do Imhotep.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
        },
        {
            "name": "create_project",
            "description": "Cria um projeto persistido no Imhotep; devolve ID, revisão e documento.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": { "type": "string" },
                    "document": { "type": "object" }
                },
                "required": ["name"],
                "additionalProperties": false
            }
        },
        {
            "name": "describe_document",
            "description": "Resumo compacto do documento: páginas, frames raiz, contagem de nós, textos e tokens.",
            "inputSchema": {
                "type": "object",
                "properties": { "projectId": { "type": "string" } },
                "required": ["projectId"],
                "additionalProperties": false
            }
        },
        {
            "name": "get_document_tree",
            "description": "Retorna o documento completo e a revisão atual.",
            "inputSchema": {
                "type": "object",
                "properties": { "projectId": { "type": "string" } },
                "required": ["projectId"],
                "additionalProperties": false
            }
        },
        {
            "name": "get_node",
            "description": "Consulta um nó e seus filhos diretos no documento persistido.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "projectId": { "type": "string" },
                    "nodeId": { "type": "string" }
                },
                "required": ["projectId", "nodeId"],
                "additionalProperties": false
            }
        },
        {
            "name": "list_pages",
            "description": "Lista páginas do projeto.",
            "inputSchema": {
                "type": "object",
                "properties": { "projectId": { "type": "string" } },
                "required": ["projectId"],
                "additionalProperties": false
            }
        },
        {
            "name": "get_design_system",
            "description": "Lista componentes reutilizáveis, variantes, modos e tokens.",
            "inputSchema": {
                "type": "object",
                "properties": { "projectId": { "type": "string" } },
                "required": ["projectId"],
                "additionalProperties": false
            }
        },
        {
            "name": "get_studio",
            "description": "Comentários, tarefas, temas e conexões React.",
            "inputSchema": {
                "type": "object",
                "properties": { "projectId": { "type": "string" } },
                "required": ["projectId"],
                "additionalProperties": false
            }
        },
        {
            "name": "create_screen",
            "description": "Cria uma tela inteira a partir de spec de alto nível.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "projectId": { "type": "string" },
                    "baseRevision": { "type": "integer" },
                    "operationId": { "type": "string" },
                    "author": { "type": "string" },
                    "spec": { "type": "object" }
                },
                "required": ["projectId", "baseRevision", "operationId", "author", "spec"],
                "additionalProperties": false
            }
        },
        {
            "name": "apply_patch",
            "description": "Aplica um lote transacional de operações com controle de concorrência otimista.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "projectId": { "type": "string" },
                    "baseRevision": { "type": "integer" },
                    "operationId": { "type": "string" },
                    "author": { "type": "string" },
                    "operations": { "type": "array" }
                },
                "required": ["projectId", "baseRevision", "operationId", "author", "operations"],
                "additionalProperties": false
            }
        },
        {
            "name": "lint_design",
            "description": "Crítica determinística de contraste WCAG, limites do pai, sobreposição de texto, fonte pequena e alvos de toque.",
            "inputSchema": {
                "type": "object",
                "properties": { "projectId": { "type": "string" } },
                "required": ["projectId"],
                "additionalProperties": false
            }
        },
        {
            "name": "render_frame",
            "description": "Renderiza um frame (ou documento) para PNG nativo (base64) sem navegador.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "projectId": { "type": "string" },
                    "frameId": { "type": "string" }
                },
                "required": ["projectId"],
                "additionalProperties": false
            }
        },
        {
            "name": "export_code",
            "description": "Exporta HTML responsivo, React/TSX ou Tailwind/TSX.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "projectId": { "type": "string" },
                    "format": { "type": "string", "enum": ["html", "react", "tailwind"] },
                    "frameId": { "type": "string" }
                },
                "required": ["projectId", "format"],
                "additionalProperties": false
            }
        },
        {
            "name": "get_prototype_graph",
            "description": "Consulta fluxos e interações do protótipo.",
            "inputSchema": {
                "type": "object",
                "properties": { "projectId": { "type": "string" } },
                "required": ["projectId"],
                "additionalProperties": false
            }
        },
        {
            "name": "get_animation_timeline",
            "description": "Consulta animações e keyframes.",
            "inputSchema": {
                "type": "object",
                "properties": { "projectId": { "type": "string" } },
                "required": ["projectId"],
                "additionalProperties": false
            }
        },
        {
            "name": "get_revision_history",
            "description": "Lista até 100 revisões recentes do projeto.",
            "inputSchema": {
                "type": "object",
                "properties": { "projectId": { "type": "string" } },
                "required": ["projectId"],
                "additionalProperties": false
            }
        },
        {
            "name": "restore_revision",
            "description": "Restaura uma revisão anterior como uma nova revisão.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "projectId": { "type": "string" },
                    "baseRevision": { "type": "integer" },
                    "operationId": { "type": "string" },
                    "author": { "type": "string" },
                    "restoreRevision": { "type": "integer" }
                },
                "required": ["projectId", "baseRevision", "operationId", "author", "restoreRevision"],
                "additionalProperties": false
            }
        },
        {
            "name": "compare_revision",
            "description": "Compara uma revisão anterior com o documento atual.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "projectId": { "type": "string" },
                    "from": { "type": "integer" }
                },
                "required": ["projectId", "from"],
                "additionalProperties": false
            }
        }
    ])
}

/// Handles a single JSON-RPC 2.0 MCP message directly against `SqliteStore`.
pub fn handle_rpc_message(store: &SqliteStore, msg: &Value) -> Option<Value> {
    let id = msg.get("id").cloned();
    let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
    let params = msg.get("params").cloned().unwrap_or(json!({}));

    if method == "notifications/initialized" || id.is_none() {
        return None;
    }

    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": "2024-11-05",
            "capabilities": { "tools": {} },
            "serverInfo": {
                "name": "imhotep-native",
                "version": env!("CARGO_PKG_VERSION")
            }
        })),
        "tools/list" => Ok(json!({ "tools": tool_definitions() })),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            match call_tool(store, name, &args) {
                Ok(content) => Ok(content),
                Err(err) => Ok(json!({
                    "isError": true,
                    "content": [{ "type": "text", "text": err }]
                })),
            }
        }
        _ => Err(format!("Método MCP desconhecido: {method}")),
    };

    Some(match result {
        Ok(res) => json!({ "jsonrpc": "2.0", "id": id, "result": res }),
        Err(err) => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": err }
        }),
    })
}

fn call_tool(store: &SqliteStore, name: &str, args: &Value) -> Result<Value, String> {
    let str_arg = |k: &str| -> Result<&str, String> {
        args.get(k)
            .and_then(Value::as_str)
            .ok_or_else(|| format!("Parâmetro obrigatório ausente: {k}"))
    };

    match name {
        "list_projects" => {
            let list = store.list().map_err(|e| e.to_string())?;
            ok_json(&list)
        }
        "create_project" => {
            let pname = str_arg("name")?;
            let doc: Option<Document> = args
                .get("document")
                .map(|v| serde_json::from_value(v.clone()))
                .transpose()
                .map_err(|e| e.to_string())?;
            let rec = store.create(pname, doc).map_err(|e| e.to_string())?;
            ok_json(&rec)
        }
        "describe_document" => {
            let pid = str_arg("projectId")?;
            let rec = store.get(pid).map_err(|e| e.to_string())?;
            ok_json(&json!({
                "projectId": rec.id,
                "revision": rec.revision,
                "summary": describe_document(&rec.document)
            }))
        }
        "get_document_tree" => {
            let pid = str_arg("projectId")?;
            let rec = store.get(pid).map_err(|e| e.to_string())?;
            ok_json(&rec)
        }
        "get_node" => {
            let pid = str_arg("projectId")?;
            let nid = str_arg("nodeId")?;
            let rec = store.get(pid).map_err(|e| e.to_string())?;
            let node = rec
                .document
                .node(nid)
                .ok_or_else(|| "Nó não encontrado".to_string())?;
            let children = rec.document.children_of(nid);
            ok_json(&json!({ "node": node, "children": children }))
        }
        "list_pages" => {
            let pid = str_arg("projectId")?;
            let rec = store.get(pid).map_err(|e| e.to_string())?;
            ok_json(&rec.document.pages)
        }
        "get_design_system" => {
            let pid = str_arg("projectId")?;
            let rec = store.get(pid).map_err(|e| e.to_string())?;
            let components: Vec<_> = rec
                .document
                .nodes
                .iter()
                .filter(|n| n.component_main == Some(true))
                .collect();
            ok_json(&json!({
                "components": components,
                "tokens": rec.document.tokens,
                "variableModes": rec.document.variable_modes,
                "activeMode": rec.document.active_mode
            }))
        }
        "get_studio" => {
            let pid = str_arg("projectId")?;
            let rec = store.get(pid).map_err(|e| e.to_string())?;
            ok_json(&rec.document.studio)
        }
        "create_screen" => {
            let pid = str_arg("projectId")?;
            let base_revision = args
                .get("baseRevision")
                .and_then(Value::as_i64)
                .ok_or("baseRevision obrigatório")?;
            let operation_id = args
                .get("operationId")
                .and_then(Value::as_str)
                .map(String::from)
                .unwrap_or_else(new_id);
            let author = str_arg("author")?.to_string();
            let spec: ScreenSpec = serde_json::from_value(
                args.get("spec").cloned().ok_or("spec obrigatório")?,
            )
            .map_err(|e| e.to_string())?;
            let res = store
                .mutate(
                    pid,
                    &MutateRequest {
                        base_revision,
                        operation_id,
                        author,
                        operations: None,
                        restore_revision: None,
                        spec: Some(spec),
                    },
                )
                .map_err(|e| e.to_string())?;
            ok_json(&res)
        }
        "apply_patch" => {
            let pid = str_arg("projectId")?;
            let base_revision = args
                .get("baseRevision")
                .and_then(Value::as_i64)
                .ok_or("baseRevision obrigatório")?;
            let operation_id = str_arg("operationId")?.to_string();
            let author = str_arg("author")?.to_string();
            let operations: Vec<Operation> = serde_json::from_value(
                args.get("operations")
                    .cloned()
                    .ok_or("operations obrigatório")?,
            )
            .map_err(|e| e.to_string())?;
            let res = store
                .mutate(
                    pid,
                    &MutateRequest {
                        base_revision,
                        operation_id,
                        author,
                        operations: Some(operations),
                        restore_revision: None,
                        spec: None,
                    },
                )
                .map_err(|e| e.to_string())?;
            ok_json(&res)
        }
        "lint_design" => {
            let pid = str_arg("projectId")?;
            let rec = store.get(pid).map_err(|e| e.to_string())?;
            ok_json(&lint_design(&rec.document))
        }
        "render_frame" => {
            let pid = str_arg("projectId")?;
            let frame_id = args.get("frameId").and_then(Value::as_str);
            let rec = store.get(pid).map_err(|e| e.to_string())?;
            let png_bytes = render_png(&rec.document, frame_id).map_err(|e| e.to_string())?;
            let b64 = base64::engine::general_purpose::STANDARD.encode(png_bytes);
            Ok(json!({
                "content": [{
                    "type": "image",
                    "mimeType": "image/png",
                    "data": b64
                }]
            }))
        }
        "export_code" => {
            let pid = str_arg("projectId")?;
            let fmt = match str_arg("format")? {
                "html" => CodeFormat::Html,
                "react" => CodeFormat::React,
                "tailwind" => CodeFormat::Tailwind,
                other => return Err(format!("Formato inválido: {other}")),
            };
            let frame_id = args.get("frameId").and_then(Value::as_str);
            let rec = store.get(pid).map_err(|e| e.to_string())?;
            let code = export_code(&rec.document, fmt, frame_id).map_err(|e| e.to_string())?;
            Ok(json!({ "content": [{ "type": "text", "text": code }] }))
        }
        "get_prototype_graph" => {
            let pid = str_arg("projectId")?;
            let rec = store.get(pid).map_err(|e| e.to_string())?;
            ok_json(&json!({
                "flows": rec.document.flows,
                "interactions": rec.document.interactions,
                "variables": rec.document.prototype_variables
            }))
        }
        "get_animation_timeline" => {
            let pid = str_arg("projectId")?;
            let rec = store.get(pid).map_err(|e| e.to_string())?;
            ok_json(&rec.document.animations)
        }
        "get_revision_history" => {
            let pid = str_arg("projectId")?;
            let hist = store.history(pid).map_err(|e| e.to_string())?;
            ok_json(&hist)
        }
        "restore_revision" => {
            let pid = str_arg("projectId")?;
            let base_revision = args
                .get("baseRevision")
                .and_then(Value::as_i64)
                .ok_or("baseRevision obrigatório")?;
            let restore_revision = args
                .get("restoreRevision")
                .and_then(Value::as_i64)
                .ok_or("restoreRevision obrigatório")?;
            let operation_id = str_arg("operationId")?.to_string();
            let author = str_arg("author")?.to_string();
            let res = store
                .mutate(
                    pid,
                    &MutateRequest {
                        base_revision,
                        operation_id,
                        author,
                        operations: None,
                        restore_revision: Some(restore_revision),
                        spec: None,
                    },
                )
                .map_err(|e| e.to_string())?;
            ok_json(&res)
        }
        "compare_revision" => {
            let pid = str_arg("projectId")?;
            let from = args
                .get("from")
                .and_then(Value::as_i64)
                .ok_or("from obrigatório")?;
            let cur = store.get(pid).map_err(|e| e.to_string())?;
            let prev = store.snapshot(pid, from).map_err(|e| e.to_string())?;
            let diff = compare_docs(&prev, &cur.document).map_err(|e| e.to_string())?;
            ok_json(&diff)
        }
        _ => Err(format!("Ferramenta desconhecida: {name}")),
    }
}

fn ok_json<T: serde::Serialize>(val: &T) -> Result<Value, String> {
    let text = serde_json::to_string_pretty(val).map_err(|e| e.to_string())?;
    Ok(json!({ "content": [{ "type": "text", "text": text }] }))
}

/// Runs the MCP server over stdio until EOF.
pub fn run_stdio_server(data_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let store = SqliteStore::open(data_dir)?;
    let stdin = io::stdin();
    let mut stdout = io::stdout().lock();

    for line in stdin.lock().lines() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(msg) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        if let Some(resp) = handle_rpc_message(&store, &msg) {
            writeln!(stdout, "{}", serde_json::to_string(&resp)?)?;
            stdout.flush()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_lifecycle_and_render_frame() {
        let tmp = std::env::temp_dir().join(format!("imhotep-mcp-test-{}", new_id()));
        let store = SqliteStore::open(&tmp).unwrap();
        let proj = store.ensure_default_project().unwrap();

        let init = handle_rpc_message(
            &store,
            &json!({"jsonrpc": "2.0", "id": 1, "method": "initialize"}),
        )
        .unwrap();
        assert_eq!(init["result"]["serverInfo"]["name"], "imhotep-native");

        let list = handle_rpc_message(
            &store,
            &json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "list_projects", "arguments": {}}}),
        )
        .unwrap();
        assert!(list["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains(&proj.id));

        let png = handle_rpc_message(
            &store,
            &json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "render_frame", "arguments": {"projectId": proj.id, "frameId": "frame-login"}}}),
        )
        .unwrap();
        assert_eq!(png["result"]["content"][0]["mimeType"], "image/png");
        assert!(png["result"]["content"][0]["data"].as_str().unwrap().len() > 200);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
