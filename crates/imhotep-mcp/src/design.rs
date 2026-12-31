use super::*;
use imhotep_core::{apply_operations, Node};
use std::process::{Command, Stdio};

pub fn tools() -> [Value; 2] {
    [
        json!({"name":"design_jsx","description":"OpenPencil JSX. Send cumulative chunks on every call with same operationId and baseRevision. preview (default) is transient, cancel clears, commit saves one validated revision. Root Frame. Children Frame, Rectangle, Ellipse, Text, Button, Form, Input, Navigation, Card, Avatar. Give Input field, label, inputType and required={1}. Use stackAt={800}, tabletGap, tabletPadding, tabletFontSize, mobileFontSize for custom breakpoints. Literal attributes only. Use responsive='stack' with layout='horizontal' to stack at 600px, mobileGap={12}, mobilePadding={16} or responsive='fluid' for vertical layouts. Example: <Frame width={390} height={500} layout=\"vertical\"><Text>Hello</Text></Frame>","inputSchema":{"type":"object","required":["projectId","author","operationId","baseRevision"],"properties":{
          "projectId":{"type":"string"},"author":{"type":"string"},"baseRevision":{"type":"integer"},"operationId":{"type":"string"},"pageId":{"type":"string"},"mode":{"enum":["preview","commit","cancel"]},"chunks":{"type":"array","items":{"type":"string"},"maxItems":64}
        }}}),
        json!({"name":"compare_frames","description":"Desigma: compare two PNG renders of frames in this project. Strict pixel counts, SSIM and anti-aliasing estimate.","inputSchema":{"type":"object","required":["projectId","referenceId","actualId"],"properties":{"projectId":{"type":"string"},"referenceId":{"type":"string"},"actualId":{"type":"string"}}}}),
    ]
}
pub fn compare(store: &SqliteStore, args: &Value) -> Result<Value, String> {
    let record = store
        .get(args["projectId"].as_str().ok_or("projectId")?)
        .map_err(|e| e.to_string())?;
    ok_json(&imhotep_export::compare_frames(
        &record.document,
        args["referenceId"].as_str().ok_or("referenceId")?,
        args["actualId"].as_str().ok_or("actualId")?,
    )?)
}

fn parse(chunks: &Value, commit: bool) -> Result<Value, String> {
    let parts = chunks.as_array().ok_or("chunks obrigatório")?;
    if parts.len() > 64
        || parts.iter().any(|v| !v.is_string())
        || parts
            .iter()
            .map(|v| v.as_str().unwrap().len())
            .sum::<usize>()
            > 128000
    {
        return Err("JSX inválido ou muito longo".into());
    }
    invoke("design-jsx", &json!({"chunks":chunks,"commit":commit}))
}
fn worker(name: &str) -> Result<Command, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let engine = exe.parent().ok_or("Pasta inválida")?.join("engine");
    let script = engine.join(format!("scripts/{name}.js"));
    let (runtime, entry) = if script.is_file() {
        (
            engine.join(if cfg!(windows) { "bun.exe" } else { "bun" }),
            script,
        )
    } else {
        (
            "bun".into(),
            Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../scripts/{name}.ts")),
        )
    };
    if !entry.is_file() {
        return Err(format!(
            "Instale o pacote completo com engine/scripts/{name}.js"
        ));
    }
    let mut command = Command::new(runtime);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    command
        .current_dir(entry.parent().unwrap())
        .arg("--no-env-file")
        .arg(entry);
    Ok(command)
}
pub fn harness(request: &Value) -> Result<(), String> {
    let mut child = worker("harness")?
        .current_dir(std::env::current_dir().map_err(|e| e.to_string())?)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(request.to_string().as_bytes())
        .map_err(|e| e.to_string())?;
    if !child.wait().map_err(|e| e.to_string())?.success() {
        return Err("Falha no Harness".into());
    }
    Ok(())
}
pub fn import_source(
    data: &[u8],
    format: &str,
    width: u32,
    height: u32,
) -> Result<Document, String> {
    if data.len() > 32 * 1024 * 1024 {
        return Err("Máximo de 32 MiB".into());
    }
    let parsed = invoke(
        "import-design",
        &json!({"format":format,"width":width,"height":height,"data":base64::engine::general_purpose::STANDARD.encode(data)}),
    )?;
    imhotep_core::validate_document(serde_json::from_value(parsed).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())
}
pub(crate) fn invoke(name: &str, request: &Value) -> Result<Value, String> {
    let mut child = worker(name)?
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Motor {name}: {e}"))?;
    let sent = child
        .stdin
        .take()
        .unwrap()
        .write_all(request.to_string().as_bytes());
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr)
            .chars()
            .take(350)
            .collect());
    }
    sent.map_err(|e| e.to_string())?;
    serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())
}

pub fn draw(store: &SqliteStore, args: &Value) -> Result<Value, String> {
    draw_layers(store, args, None)
}
pub(super) fn draw_layers(
    store: &SqliteStore,
    args: &Value,
    board: Option<Value>,
) -> Result<Value, String> {
    let pid = args["projectId"].as_str().ok_or("projectId")?;
    let op = args["operationId"].as_str().ok_or("operationId")?;
    if op.is_empty()
        || op.len() > 64
        || !op
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err("operationId inválido".into());
    }
    let revision = args["baseRevision"].as_i64().ok_or("baseRevision")?;
    let mode = args["mode"].as_str().unwrap_or("preview");
    let record = store.get(pid).map_err(|e| e.to_string())?;
    let preview = |nodes: Value| {
        publish(
            store,
            "jsx",
            json!({"project":pid,"revision":revision,"op":op,"author":args["author"],"nodes":nodes,"time":std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_micros() as u64}),
        )
    };
    if mode == "cancel" {
        preview(Value::Null)?;
        return ok_json(&"cancelled");
    }
    if !matches!(mode, "preview" | "commit") {
        return Err("Modo inválido".into());
    }
    if mode == "preview" && revision != record.revision {
        return Err("Atualize a revisão antes de desenhar".into());
    }
    let page = args["pageId"]
        .as_str()
        .or_else(|| record.document.pages.first().map(|p| p.id.as_str()))
        .ok_or("Página ausente")?;
    if !record.document.pages.iter().any(|p| p.id == page) {
        return Err("Página inexistente".into());
    }
    let parsed = match board {
        Some(layers) => layers,
        None => parse(&args["chunks"], mode == "commit")?,
    };
    let mut ops = Vec::new();
    let mut nodes = vec![];
    for item in parsed["nodes"].as_array().ok_or("Sem camadas")? {
        let id = |k: &Value| {
            format!(
                "jsx-{}-{}",
                op,
                k.as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| k.to_string())
            )
        };
        let mut v = item.clone();
        v["id"] = id(&item["key"]).into();
        v["pageId"] = page.into();
        if item["parent"].is_null() && item["autoPosition"] == true {
            // Position against the original snapshot so a retry has the same fingerprint.
            let base = store.snapshot(pid, revision).map_err(|e| e.to_string())?;
            let right = base
                .nodes
                .iter()
                .filter(|n| {
                    n.parent_id.is_none() && n.page_id.as_deref().unwrap_or("page-1") == page
                })
                .map(|n| n.x + n.width + 64.)
                .fold(0_f64, f64::max);
            v["x"] = json!(right);
        }
        v.as_object_mut()
            .ok_or("Camada inválida")?
            .remove("autoPosition");
        if !item["parent"].is_null() {
            v["parentId"] = id(&item["parent"]).into()
        }
        if v["type"] == "avatar" {
            let def = avatar_presets()
                .into_iter()
                .find(|a| Some(a.id.as_str()) == v["preset"].as_str())
                .ok_or("Preset desconhecido")?;
            let mut props = AvatarProps::from_definition(&def);
            if let Some(fill) = v["fill"].as_str() {
                props.color = fill.into()
            }
            v["avatar"] = json!(props);
            v["semantic"] = json!({"agent":true});
        }
        let node: Node = serde_json::from_value(v).map_err(|e| e.to_string())?;
        nodes.push(node.clone());
        ops.push(Operation::CreateNode { node });
    }
    if mode == "commit" {
        let response = mutate_ops(store, args, ops)?;
        let _ = preview(Value::Null);
        if args["liveReceipt"] == true {
            let value: Value = serde_json::from_str(
                response["content"][0]["text"]
                    .as_str()
                    .ok_or("Recibo inválido")?,
            )
            .map_err(|e| e.to_string())?;
            return ok_json(
                &json!({"revision":value["revision"],"replayed":value["replayed"],"frameId":nodes.first().map(|n|&n.id)}),
            );
        }
        return Ok(response);
    }
    apply_operations(&record.document, &ops).map_err(|e| e.to_string())?;
    preview(json!(nodes))?;
    ok_json(
        &json!({"preview":true,"layers":nodes.len(),"pending":parsed["pending"],"revision":revision}),
    )
}

pub fn verify_react(
    doc: &Document,
    id: &str,
    widths: &Value,
    repair: bool,
    include_code: bool,
) -> Result<Value, String> {
    let root = doc
        .node(id)
        .filter(|n| n.node_type == NodeType::Frame && n.visible && n.parent_id.is_none())
        .ok_or("Escolha um quadro raiz visível")?;
    let mut list = vec![root.width.ceil() as u64];
    if !widths.is_null() {
        let values = widths.as_array().ok_or("widths inválido")?;
        if values.len() > 3 {
            return Err("Use até três larguras adicionais".into());
        }
        for v in values {
            let w = v
                .as_u64()
                .filter(|w| *w >= 240 && *w <= list[0])
                .ok_or("Largura fora do quadro")?;
            if !list.contains(&w) {
                list.push(w)
            }
        }
    }
    let mut cases = vec![];
    for w in list {
        let adapted;
        let d = if w == root.width.ceil() as u64 {
            doc
        } else {
            adapted = imhotep_layout::responsive::viewport(doc, w as f64);
            &adapted
        };
        let layout = imhotep_layout::compute_layout(d);
        let r = layout.get(id).ok_or("Sem geometria")?;
        if r.width > 4096. || r.height > 4096. || r.width * r.height > 5000000. {
            return Err("Quadro grande demais para comparação".into());
        }
        let png = render_png(d, Some(id)).map_err(|e| e.to_string())?;
        let dim = |i| u32::from_be_bytes(png[i..i + 4].try_into().unwrap());
        let boxes: Vec<_> = d
            .nodes
            .iter()
            .filter(|n| n.visible)
            .filter_map(|n| {
                layout
                    .get(&n.id)
                    .map(|b| json!([n.id, [b.x - r.x, b.y - r.y, b.width, b.height]]))
            })
            .take(5000)
            .collect();
        cases.push(json!({"boxes":boxes,"width":dim(16),"height":dim(20),"native":base64::engine::general_purpose::STANDARD.encode(png)}));
    }
    let code = export_code(doc, CodeFormat::React, Some(id)).map_err(|e| e.to_string())?;
    if code.len() > 8_000_000 {
        return Err("React acima de 8 MB".into());
    }
    invoke(
        "visual-react",
        &json!({"code":code,"cases":cases,"repair":repair,"includeCode":include_code}),
    )
}
