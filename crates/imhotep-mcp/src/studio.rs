use super::*;
use serde_json::json;
use std::fs;
pub fn plugins(store: &SqliteStore) -> Vec<Value> {
    let mut files = fs::read_dir(store.directory.join("extensions"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .collect::<Vec<_>>();
    files.sort();
    files
        .into_iter()
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .take(32)
        .filter_map(|p| load(&p).ok())
        .collect()
}
fn load(path: &Path) -> Result<Value, String> {
    if fs::metadata(path).map_err(|e| e.to_string())?.len() > 1024 * 1024 {
        return Err("Extensão acima de 1 MiB".into());
    }
    let v: Value = serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let id = v["id"].as_str().ok_or("id ausente")?;
    if v["version"] != 1
        || id.is_empty()
        || id.len() > 48
        || !id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
    {
        return Err("Manifesto inválido".into());
    }
    if let Some(t) = v.get("tokens") {
        serde_json::from_value::<Vec<imhotep_core::Token>>(t.clone()).map_err(|e| e.to_string())?;
    }
    if let Some(t) = v.get("template") {
        imhotep_core::validate_document(
            serde_json::from_value(t.clone()).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
    }
    if v.get("wasm").is_some() {
        transform(&v, &[])?;
    } else if v.get("template").is_none()
        && v.get("tokens").is_none()
        && v["skill"].as_str().is_none()
    {
        return Err("Inclua skill, template ou tokens".into());
    }
    Ok(v)
}
pub fn install(store: &SqliteStore, path: &Path) -> Result<String, String> {
    use std::io::Write;
    let v = load(path)?;
    let dir = store.directory.join("extensions");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let id = v["id"].as_str().unwrap();
    fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(dir.join(format!("{id}.json")))
        .and_then(|mut f| f.write_all(v.to_string().as_bytes()))
        .map_err(|e| e.to_string())?;
    Ok(id.into())
}
pub fn design(store: &SqliteStore, id: &str, note: Option<&str>) -> Result<Value, String> {
    let rec = store.get(id).map_err(|e| e.to_string())?;
    let d = &rec.document;
    let mut names = std::collections::BTreeMap::<String, Vec<&str>>::new();
    let mut library = vec![];
    for n in &d.nodes {
        if n.component_main == Some(true) {
            names
                .entry(n.name.trim().to_lowercase())
                .or_default()
                .push(&n.id);
            library.push(
                json!({"id":n.id,"name":n.name,"variant":n.variant,"family":n.component_set_id}),
            );
        }
    }
    names.retain(|_, v| v.len() > 1);
    let stats = imhotep_export::review::audit(d, None);
    let pref = store.preferences(id, note).map_err(|e| e.to_string())?;
    let web = fs::read(
        store
            .directory
            .join("design")
            .join(format!("{id}.web.json")),
    )
    .ok()
    .and_then(|v| serde_json::from_slice::<Value>(&v).ok());
    let ext=plugins(store).into_iter().map(|v|json!({"id":v["id"],"skill":v["skill"],"tokens":v["tokens"],"template":v["template"]["name"]})).collect::<Vec<_>>();
    let data = json!({"project":d.name,"revision":rec.revision,"preferences":pref,"components":library,"possibleDuplicates":names,"tokens":d.tokens,"palette":stats["palette"],"typography":stats["typography"],"spacing":stats["spacing"],"webReference":web,"extensions":ext,"claims":store.claims(id).map_err(|e|e.to_string())?});
    let dir = store.directory.join("design").join(id);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut md = format!(
        "# {}\n\nRevisão {}\n\n## Preferências\n\n{}\n",
        d.name, rec.revision, pref
    );
    for (key, title) in [
        ("components", "Componentes"),
        ("tokens", "Tokens"),
        ("palette", "Cores"),
        ("typography", "Tipografia"),
        ("spacing", "Espaçamento"),
        ("possibleDuplicates", "Nomes repetidos"),
        ("webReference", "Referência web"),
    ] {
        md.push_str(&format!(
            "\n## {}\n\n```json\n{}\n```\n",
            title,
            serde_json::to_string_pretty(&data[key]).unwrap()
        ));
    }
    fs::write(dir.join("DESIGN.md"), md).map_err(|e| e.to_string())?;
    Ok(data)
}
pub fn run(store: &SqliteStore, name: &str, a: &Value) -> Result<Value, String> {
    let id = a["projectId"].as_str().ok_or("projectId")?;
    if name == "design_memory" {
        return ok_json(&design(store, id, a["preferences"].as_str())?);
    }
    let rec = store.get(id).map_err(|e| e.to_string())?;
    if name == "apply_extension" {
        let plugin = plugins(store)
            .into_iter()
            .find(|v| v["id"] == a["extensionId"])
            .ok_or("Extensão ausente")?;
        if plugin.get("wasm").is_some() {
            let ids = a["nodeIds"]
                .as_array()
                .filter(|v| !v.is_empty() && v.len() <= 256)
                .ok_or("Selecione de 1 a 256 nós")?;
            let mut seen = std::collections::HashSet::new();
            let mut nodes = vec![];
            for key in ids {
                let key = key.as_str().ok_or("ID inválido")?;
                if !seen.insert(key) {
                    return Err("ID duplicado".into());
                }
                nodes.push(rec.document.node(key).ok_or("Nó ausente")?);
            }
            let ops = transform(&plugin, &nodes)?;
            if a["preview"] == true || ops.is_empty() {
                return ok_json(&json!({"revision":rec.revision,"operations":ops}));
            }
            return mutate_ops(store, a, ops);
        }
        let mut tokens = rec.document.tokens;
        for t in serde_json::from_value::<Vec<imhotep_core::Token>>(plugin["tokens"].clone())
            .map_err(|e| e.to_string())?
        {
            if let Some(existing) = tokens.iter().find(|old| old.id == t.id) {
                if existing != &t {
                    return Err(format!("Token conflitante: {}", t.id));
                }
            } else {
                tokens.push(t)
            }
        }
        return mutate_ops(
            store,
            a,
            vec![Operation::SetProjectData {
                field: "tokens".into(),
                value: json!(tokens),
            }],
        );
    }
    if a["action"] != "list" {
        let frame = a["frameId"].as_str().ok_or("frameId")?;
        rec.document
            .node(frame)
            .filter(|n| n.parent_id.is_none() && n.node_type == NodeType::Frame)
            .ok_or("Selecione quadro raiz")?;
        if a["action"] != "claim" && a["action"] != "release" {
            return Err("Ação inválida".into());
        }
        store
            .claim(
                id,
                frame,
                a["author"].as_str().ok_or("author")?,
                a["action"] == "release",
            )
            .map_err(|e| e.to_string())?;
    }
    ok_json(&json!(store.claims(id).map_err(|e| e.to_string())?))
}

// Numeric ABI only. No WASI, host functions, filesystem or project contents.
fn transform(plugin: &Value, nodes: &[&imhotep_core::Node]) -> Result<Vec<Operation>, String> {
    use base64::Engine as _;
    use wasmi::{Config, Engine, Linker, Module, Store, StoreLimitsBuilder};
    let raw = base64::engine::general_purpose::STANDARD
        .decode(plugin["wasm"].as_str().ok_or("wasm base64")?)
        .map_err(|e| e.to_string())?;
    if raw.len() > 65536 {
        return Err("Módulo maior que 64 KiB".into());
    }
    let engine = Engine::new(Config::default().consume_fuel(true));
    let module = Module::new(&engine, &raw[..]).map_err(|e| e.to_string())?;
    if module.imports().next().is_some() {
        return Err("Imports não permitidos".into());
    }
    let mut store = Store::new(
        &engine,
        StoreLimitsBuilder::new()
            .memories(1)
            .memory_size(1048576)
            .tables(1)
            .table_elements(1024)
            .build(),
    );
    store.limiter(|s| s);
    store.set_fuel(500000).map_err(|e| e.to_string())?;
    let instance = Linker::new(&engine)
        .instantiate(&mut store, &module)
        .map_err(|e| e.to_string())?
        .ensure_no_start(&mut store)
        .map_err(|e| e.to_string())?;
    let f = instance
        .get_typed_func::<(i32, i32, i32), i32>(&store, "transform")
        .map_err(|e| e.to_string())?;
    let mut ops = vec![];
    for (index, n) in nodes.iter().enumerate() {
        let mut changes = serde_json::Map::new();
        for (axis, (key, value)) in [
            ("x", n.x),
            ("y", n.y),
            ("width", n.width),
            ("height", n.height),
        ]
        .into_iter()
        .enumerate()
        {
            if !value.is_finite() || value.abs() > 1e6 {
                return Err("Fora do intervalo".into());
            }
            let input = (value * 1000.).round() as i32;
            let out = f
                .call(&mut store, (axis as i32, index as i32, input))
                .map_err(|e| e.to_string())?;
            if out.unsigned_abs() > 1000000000 || (axis >= 2 && out <= 0 && out != input) {
                return Err("Geometria inválida".into());
            }
            if input != out {
                changes.insert(key.into(), json!(out as f64 / 1000.));
            }
        }
        if !changes.is_empty() {
            ops.push(Operation::UpdateNode {
                id: n.id.clone(),
                changes,
            });
        }
    }
    Ok(ops)
}
