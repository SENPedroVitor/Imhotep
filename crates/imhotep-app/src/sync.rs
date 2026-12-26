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
    out: Option<&Path>,
    diff: bool,
    write: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let record = store.get(id)?;
    if file.extension().is_some_and(|x| x == "tsx" || x == "jsx") {
        if std::fs::metadata(file)?.len() > 2_000_000 {
            return Err("TSX grande demais".into());
        }
        let doc = &record.document;
        let instances:Vec<_>=doc.nodes.iter().filter(|n|!n.locked).filter_map(|n|{
            let main=doc.node(n.component_id.as_deref()?)?;
            let set=main.component_set_id.as_deref()?;
            let options:Vec<_>=doc.nodes.iter().filter(|v|v.component_main==Some(true)&&v.component_set_id.as_deref()==Some(set)).map(|v|json!({"variant":v.variant,"id":v.id})).collect();
            let name=main.semantic.as_ref().and_then(|s|s.component.as_deref()).unwrap_or(&main.name);
            Some(json!({"id":n.id,"name":name,"variant":main.variant,"component":main.id,"options":options}))
        }).collect();
        let source = std::fs::read_to_string(file)?;
        let report = imhotep_mcp::sync_components(
            &json!({"instances":instances,"source":source,"direction":if out.is_some()||diff||write{"out"}else{"in"}}),
        )?;
        if diff || write {
            use std::io::Write;
            println!("{}", report["changes"]);
            if diff || report["changes"].as_array().is_some_and(Vec::is_empty) {
                return Ok(());
            }
            if std::fs::symlink_metadata(file)?.file_type().is_symlink() {
                return Err("Escolha um arquivo regular".into());
            }
            let text = report["output"].as_str().ok_or("TSX ausente")?;
            let backup = file.with_extension(format!("{}.bak", new_id()));
            let temp = file.with_extension(format!("{}.tmp", new_id()));
            let mut f = std::fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&temp)?;
            f.set_permissions(std::fs::metadata(file)?.permissions())?;
            f.write_all(text.as_bytes())?;
            f.sync_all()?;
            drop(f);
            if std::fs::read_to_string(file)? != source
                || store.get(id)?.revision != record.revision
            {
                return Err("Arquivo ou projeto mudou. Refaça o diff.".into());
            }
            std::fs::copy(file, &backup)?;
            std::fs::rename(temp, file)?;
            println!("Backup: {}", backup.display());
            return Ok(());
        }
        if let Some(path) = out {
            use std::io::Write;
            let text = report["output"].as_str().ok_or("TSX ausente")?;
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)?
                .write_all(text.as_bytes())?;
            return Ok(());
        }
        println!("{}", report);
        if !apply {
            return Ok(());
        }
        let mut ops = Vec::new();
        for v in report["changes"].as_array().ok_or("changes")? {
            ops.push(Operation::SwitchVariant {
                id: v["id"].as_str().ok_or("id")?.into(),
                component_id: v["componentId"].as_str().ok_or("componentId")?.into(),
            });
        }
        return commit(store, id, record.revision, ops);
    }
    if out.is_some() || diff || write {
        return Err("Use --out com TSX ou JSX".into());
    }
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
    commit(store, id, record.revision, ops)
}
fn commit(
    store: &SqliteStore,
    id: &str,
    revision: i64,
    ops: Vec<Operation>,
) -> Result<(), Box<dyn std::error::Error>> {
    if ops.is_empty() {
        println!("Sem alterações");
        return Ok(());
    }
    let saved = store.mutate(
        id,
        &MutateRequest {
            author: "TypeScript".into(),
            operation_id: new_id(),
            base_revision: revision,
            operations: Some(ops),
            restore_revision: None,
            spec: None,
        },
    )?;
    println!("Sincronizado na revisão {}", saved.revision);
    Ok(())
}

pub fn index(
    store: &SqliteStore,
    id: &str,
    dir: &Path,
    apply: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let rec = store.get(id)?;
    let report = imhotep_mcp::index_project(dir)?;
    println!("{}", report);
    if !apply {
        return Ok(());
    }
    if report["truncated"] == true {
        return Err("Índice incompleto".into());
    }
    let mut tokens = rec.document.tokens;
    let mut added = false;
    for v in report["variables"].as_array().ok_or("Sem variáveis")? {
        let key = v["key"].as_str().ok_or("Nome inválido")?;
        let raw = v["value"].as_str().unwrap_or_default();
        let (kind, value) = if raw.starts_with('#') && imhotep_core::parse_hex_color(raw).is_some()
        {
            (imhotep_core::TokenType::Color, json!(raw))
        } else if let Some(num) = raw
            .strip_suffix("px")
            .and_then(|n| n.parse::<f64>().ok())
            .filter(|n| n.is_finite())
        {
            (imhotep_core::TokenType::Number, json!(num))
        } else {
            continue;
        };
        let tid = format!("css-{}", key.trim_start_matches('-'));
        if let Some(t) = tokens.iter().find(|t| t.id == tid) {
            if t.value != value {
                return Err(format!("Valores conflitantes: {key}").into());
            }
        } else {
            tokens.push(imhotep_core::Token {
                id: tid,
                name: key.into(),
                token_type: kind,
                value,
                modes: Default::default(),
            });
            added = true
        }
    }
    if added {
        commit(
            store,
            id,
            rec.revision,
            vec![Operation::SetProjectData {
                field: "tokens".into(),
                value: json!(tokens),
            }],
        )?
    }
    Ok(())
}
