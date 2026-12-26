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
    if v.get("template").is_none() && v.get("tokens").is_none() && v["skill"].as_str().is_none() {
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
