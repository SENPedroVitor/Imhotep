//! A Yjs v1 exchange anchored to a validated revision. Only the field map is writable.
use super::*;
use yrs::{updates::decoder::Decode, Doc, Map, ReadTxn, StateVector, Transact, Update};
const KEYS: &[&str] = &[
    "x",
    "y",
    "width",
    "height",
    "rotation",
    "opacity",
    "radius",
    "fill",
    "stroke",
    "text",
    "fontSize",
    "fontWeight",
    "name",
    "visible",
    "locked",
    "padding",
    "gap",
];
pub fn tools() -> [Value; 2] {
    [
        json!({"name":"collab_state","description":"Return baseRevision and a base64 Yjs v1 snapshot. Edit the fields map using nodeId:property keys and JSON-encoded string values. Send incremental updates with collab_merge. Refresh after merging.","inputSchema":{"type":"object","properties":{"projectId":{"type":"string"}},"required":["projectId"]}}),
        json!({"name":"collab_merge","description":"Merge base64 Yjs v1 updates against the given snapshot. Disjoint fields rebase onto latest; overlapping local changes fail. One revision per batch.","inputSchema":{"type":"object","properties":{"projectId":{"type":"string"},"baseRevision":{"type":"integer"},"author":{"type":"string"},"operationId":{"type":"string"},"updates":{"type":"array","items":{"type":"string"}}},"required":["projectId","baseRevision","author","operationId","updates"]}}),
    ]
}
fn snapshot(doc: &Document) -> Result<Doc, String> {
    let y = Doc::with_client_id(1);
    let fields = y.get_or_insert_map("fields");
    let mut tx = y.transact_mut();
    for n in &doc.nodes {
        let v = json!(n);
        for k in KEYS {
            if !v[k].is_null() {
                fields.insert(&mut tx, format!("{}:{k}", n.id), v[k].to_string());
            }
        }
    }
    drop(tx);
    Ok(y)
}
pub fn run(store: &SqliteStore, args: &Value, merge: bool) -> Result<Value, String> {
    let pid = args["projectId"].as_str().ok_or("projectId")?;
    let current = store.get(pid).map_err(|e| e.to_string())?;
    let b64 = base64::engine::general_purpose::STANDARD;
    if !merge {
        let y = snapshot(&current.document)?;
        let update = y
            .transact()
            .encode_state_as_update_v1(&StateVector::default());
        return ok_json(
            &json!({"baseRevision":current.revision,"update":b64.encode(update),"properties":KEYS}),
        );
    }
    let rev = args["baseRevision"].as_i64().ok_or("baseRevision")?;
    let base = store.snapshot(pid, rev).map_err(|e| e.to_string())?;
    let y = snapshot(&base)?;
    let fields = y.get_or_insert_map("fields");
    let mut originals = std::collections::HashMap::new();
    for n in &base.nodes {
        let node = json!(n);
        for k in KEYS {
            if !node[k].is_null() {
                originals.insert(format!("{}:{k}", n.id), node[k].clone());
            }
        }
    }
    let latest_nodes: std::collections::HashMap<_, _> = current
        .document
        .nodes
        .iter()
        .map(|n| (n.id.as_str(), n))
        .collect();
    let updates = args["updates"].as_array().ok_or("updates")?;
    if updates.is_empty() || updates.len() > 32 || args["updates"].to_string().len() > 2_000_000 {
        return Err("Lote Yjs excedeu o limite".into());
    }
    for raw in updates {
        let bytes = b64
            .decode(raw.as_str().ok_or("Base64 inválido")?)
            .map_err(|e| e.to_string())?;
        let update = Update::decode_v1(&bytes).map_err(|e| e.to_string())?;
        y.transact_mut()
            .apply_update(update)
            .map_err(|e| e.to_string())?;
    }
    let tx = y.transact();
    let mut batch = std::collections::BTreeMap::<String, serde_json::Map<String, Value>>::new();
    for (key, value) in fields.iter(&tx) {
        let (id, k) = key.rsplit_once(':').ok_or("Campo Yjs inválido")?;
        if !KEYS.contains(&k) {
            return Err("Campo Yjs protegido".into());
        }
        let yrs::Out::Any(yrs::Any::String(text)) = value else {
            return Err("Valor deve ser uma string JSON".into());
        };
        let next: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        let previous = originals.remove(key).ok_or("Campo ausente na origem")?;
        if previous == next {
            continue;
        }
        let latest = &json!(latest_nodes.get(id).ok_or("Camada removida")?)[k];
        if latest == &next {
            continue;
        }
        if latest != &previous {
            return Err(format!("Conflito em {key}. Sincronize novamente."));
        }
        batch
            .entry(id.to_string())
            .or_default()
            .insert(k.into(), next);
    }
    if !originals.is_empty() {
        return Err("Remoção de campos Yjs não suportada".into());
    }
    if batch.is_empty() {
        return ok_json(&json!({"revision":current.revision,"changed":false}));
    }
    let mut request = args.clone();
    request["baseRevision"] = json!(current.revision);
    mutate_ops(
        store,
        &request,
        batch
            .into_iter()
            .map(|(id, changes)| Operation::UpdateNode { id, changes })
            .collect(),
    )
}
