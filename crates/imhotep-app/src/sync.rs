// This is a deliberately data-only TypeScript subset. Never evaluate project code.
use imhotep_core::{new_id, Operation};
use imhotep_storage::{MutateRequest, SqliteStore};
use serde_json::{json, Map, Value};
use std::path::Path;
const KEYS: &[&str] = &[
    "name",
    "x",
    "y",
    "width",
    "height",
    "rotation",
    "opacity",
    "fill",
    "radius",
    "text",
    "fontSize",
    "fontFamily",
    "fontWeight",
    "gap",
    "padding",
    "layout",
    "visible",
];
const PREFIX: &str = "export const imhotep = ";
const SUFFIX: &str = " as const;";
pub fn sync(
    store: &SqliteStore,
    id: &str,
    file: &Path,
    apply: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let record = store.get(id)?;
    let mut layers = Map::new();
    for node in &record.document.nodes {
        if node.locked {
            continue;
        }
        let v = json!(node);
        let values = KEYS
            .iter()
            .filter(|k| !v[**k].is_null())
            .map(|k| (k.to_string(), v[*k].clone()))
            .collect();
        layers.insert(node.id.clone(), Value::Object(values));
    }
    if !apply {
        let snapshot = json!({"projectId":id,"baseRevision":record.revision,"layers":layers});
        let mut out = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(file)?;
        use std::io::Write;
        writeln!(
            out,
            "{PREFIX}{}{SUFFIX}",
            serde_json::to_string_pretty(&snapshot)?
        )?;
        return Ok(());
    }
    if std::fs::metadata(file)?.len() > 16 * 1024 * 1024 {
        return Err("Módulo grande demais".into());
    }
    let data = std::fs::read_to_string(file)?;
    let next: Value = serde_json::from_str(
        data.trim()
            .strip_prefix(PREFIX)
            .and_then(|s| s.strip_suffix(SUFFIX))
            .ok_or("Módulo inválido. Preserve a declaração gerada.")?,
    )?;
    if next["projectId"] != id || next["baseRevision"] != record.revision {
        return Err(
            "Projeto ou revisão divergente. Exporte a versão atual antes de sincronizar.".into(),
        );
    }
    let mut ops = Vec::new();
    for (node, props) in next["layers"].as_object().ok_or("layers ausente")? {
        let old = layers.get(node).ok_or("Camada ausente ou bloqueada")?;
        let mut changes = Map::new();
        for (key, value) in props.as_object().ok_or("Propriedades inválidas")? {
            if !KEYS.contains(&key.as_str()) {
                return Err(format!("Propriedade não permitida: {key}").into());
            }
            if old[key] != *value {
                changes.insert(key.clone(), value.clone());
            }
        }
        if !changes.is_empty() {
            ops.push(Operation::UpdateNode {
                id: node.to_owned(),
                changes,
            });
        }
    }
    if ops.is_empty() {
        println!("Sem alterações");
        return Ok(());
    }
    let saved = store.mutate(
        id,
        &MutateRequest {
            author: "TypeScript".into(),
            operation_id: new_id(),
            base_revision: record.revision,
            operations: Some(ops),
            restore_revision: None,
            spec: None,
        },
    )?;
    println!("Sincronizado na revisão {}", saved.revision);
    Ok(())
}
