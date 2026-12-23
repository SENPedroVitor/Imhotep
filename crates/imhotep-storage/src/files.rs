use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::Path;

use imhotep_core::{new_id, validate_document, Document};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{StorageError, StorageResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ImhotepEnvelope {
    format: String,
    version: u32,
    document: Document,
}

fn canonicalize(val: Value) -> Value {
    match val {
        Value::Object(map) => {
            let mut sorted = BTreeMap::new();
            for (k, v) in map {
                sorted.insert(k, canonicalize(v));
            }
            let mut out = serde_json::Map::new();
            for (k, v) in sorted {
                out.insert(k, v);
            }
            Value::Object(out)
        }
        Value::Array(arr) => Value::Array(arr.into_iter().map(canonicalize).collect()),
        other => other,
    }
}

pub fn encode_imhotep(doc: &Document) -> StorageResult<String> {
    let valid = validate_document(doc.clone())?;
    let env = ImhotepEnvelope {
        format: "imhotep".into(),
        version: 1,
        document: valid,
    };
    let val = canonicalize(serde_json::to_value(env)?);
    Ok(format!("{}\n", serde_json::to_string_pretty(&val)?))
}

pub fn decode_imhotep(raw: &str) -> StorageResult<Document> {
    let env: ImhotepEnvelope = serde_json::from_str(raw)?;
    if env.format != "imhotep" || env.version != 1 {
        return Err(StorageError::bad_request("Formato .imhotep inválido"));
    }
    Ok(validate_document(env.document)?)
}

pub fn save_imhotep(doc: &Document, file: impl AsRef<Path>) -> StorageResult<()> {
    let path = file.as_ref();
    if path.extension().and_then(|e| e.to_str()) != Some("imhotep") {
        return Err(StorageError::bad_request("Use a extensão .imhotep"));
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("imhotep.{}.tmp", new_id()));
    let encoded = encode_imhotep(doc)?;
    fs::write(&tmp, encoded)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

pub fn load_imhotep(file: impl AsRef<Path>) -> StorageResult<Document> {
    let raw = fs::read_to_string(file)?;
    decode_imhotep(&raw)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeChange {
    pub id: String,
    pub properties: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocDiff {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub changed: Vec<NodeChange>,
    pub order_changed: bool,
}

pub fn compare_docs(a: &Document, b: &Document) -> StorageResult<DocDiff> {
    let map_a: HashMap<&str, Value> = a
        .nodes
        .iter()
        .map(|n| (n.id.as_str(), serde_json::to_value(n).unwrap_or(Value::Null)))
        .collect();
    let map_b: HashMap<&str, Value> = b
        .nodes
        .iter()
        .map(|n| (n.id.as_str(), serde_json::to_value(n).unwrap_or(Value::Null)))
        .collect();

    let all_ids: HashSet<&str> = map_a.keys().chain(map_b.keys()).copied().collect();
    let mut added = Vec::new();
    let mut removed = Vec::new();
    let mut changed = Vec::new();

    for id in all_ids {
        match (map_a.get(id), map_b.get(id)) {
            (None, Some(_)) => added.push(id.to_string()),
            (Some(_), None) => removed.push(id.to_string()),
            (Some(va), Some(vb)) if va != vb => {
                let mut props = Vec::new();
                if let (Some(oa), Some(ob)) = (va.as_object(), vb.as_object()) {
                    let keys: HashSet<&String> = oa.keys().chain(ob.keys()).collect();
                    for k in keys {
                        if oa.get(k) != ob.get(k) {
                            props.push(k.clone());
                        }
                    }
                    props.sort();
                }
                changed.push(NodeChange {
                    id: id.to_string(),
                    properties: props,
                });
            }
            _ => {}
        }
    }
    added.sort();
    removed.sort();
    changed.sort_by(|x, y| x.id.cmp(&y.id));

    let order_a: Vec<&str> = a.nodes.iter().map(|n| n.id.as_str()).collect();
    let order_b: Vec<&str> = b.nodes.iter().map(|n| n.id.as_str()).collect();

    Ok(DocDiff {
        added,
        removed,
        changed,
        order_changed: order_a != order_b,
    })
}
