use super::*;
use std::{
    fs,
    time::{Duration, Instant},
};

pub fn tools() -> [Value; 2] {
    [
        json!({"name":"get_active_canvas","description":"Ask the running desktop editor which canvas is open. If editorOpen is false ask the user to open a canvas. Never guess a project.","inputSchema":{"type":"object","properties":{},"additionalProperties":false}}),
        json!({"name":"draw_on_canvas","description":"Create one editable Frame on the open canvas and ask the desktop to select it. Copy sessionId, projectId, pageId and baseRevision from get_active_canvas. Use unique operationId. Example jsx: <Frame name=\"Dashboard\" width={390} height={600} layout=\"vertical\"><Text>Olá</Text></Frame>. Use render_frame with returned frameId to inspect. saved is persistence; editorConfirmed means the app selected the frame. Never retry a saved operation with a new id.","inputSchema":{"type":"object","properties":{"sessionId":{"type":"string"},"projectId":{"type":"string"},"pageId":{"type":"string"},"baseRevision":{"type":"integer"},"operationId":{"type":"string"},"author":{"type":"string"},"jsx":{"type":"string","maxLength":128000}},"required":["sessionId","projectId","pageId","baseRevision","operationId","author","jsx"],"additionalProperties":false}}),
    ]
}

fn probe(store: &SqliteStore, request: Value) -> Result<Value, String> {
    let dir = store.directory.join("bridge");
    let id = publish(store, "probe", request)?;
    let path = dir.join(format!("answer-{id}.json"));
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(4) {
        if let Ok(bytes) = fs::read(&path) {
            let _ = fs::remove_file(path);
            return serde_json::from_slice(&bytes).map_err(|e| e.to_string());
        }
        std::thread::sleep(Duration::from_millis(45));
    }
    let _ = fs::remove_file(dir.join(format!("probe-{id}.json")));
    Err("O editor não respondeu. Abra o Imhotep com a mesma pasta de dados da ponte.".into())
}
pub fn run(store: &SqliteStore, args: &Value, draw: bool) -> Result<Value, String> {
    if !draw {
        return ok_json(&probe(store, json!({}))?);
    }
    save(store, args, false)
}
pub fn save(store: &SqliteStore, args: &Value, board: bool) -> Result<Value, String> {
    let active = probe(store, json!({"sessionId":args["sessionId"]}))?;
    if active["editorOpen"] != true
        || ["sessionId", "projectId", "pageId"]
            .iter()
            .any(|&k| active[k] != args[k])
    {
        return Err("Canvas mudou ou está fechado. Consulte get_active_canvas.".into());
    }

    let mut input = args.clone();
    input["liveReceipt"] = json!(true);
    input["mode"] = json!("commit");
    let result = if board {
        let capture = super::call_tool(
            store,
            "browser_view",
            &json!({"projectId":args["projectId"],"action":"inspect"}),
        )?;
        let info: Value = serde_json::from_str(
            capture["content"][0]["text"]
                .as_str()
                .ok_or("Dados de referência ausentes")?,
        )
        .map_err(|e| e.to_string())?;
        let image = capture["content"][1]["data"]
            .as_str()
            .ok_or("Captura ausente")?;
        design::draw_layers(store, &input, Some(moodboard(&info, image)?))?
    } else {
        input["chunks"] = json!([args["jsx"].as_str().ok_or("jsx obrigatório")?]);
        design::draw(store, &input)?
    };
    let receipt: Value = serde_json::from_str(
        result["content"][0]["text"]
            .as_str()
            .ok_or("Resposta inválida")?,
    )
    .map_err(|e| e.to_string())?;
    let frame = &receipt["frameId"];
    let ack=probe(store,json!({"sessionId":args["sessionId"],"projectId":args["projectId"],"pageId":args["pageId"],"frameId":frame,"revision":receipt["revision"]})).unwrap_or(Value::Null);
    ok_json(
        &json!({"saved":true,"projectId":args["projectId"],"pageId":args["pageId"],"operationId":args["operationId"],"revision":receipt["revision"],"replayed":receipt["replayed"],"frameId":frame,"editorConfirmed":ack["confirmed"]==true,"editorRevision":ack["baseRevision"]}),
    )
}

pub fn delivery_tool(mut draw: Value) -> Value {
    draw["name"] = json!("deliver_screen");
    draw["description"]=json!("When asked to draw and export, use this instead of draw_on_canvas. Copy active session, page, project and revision from get_active_canvas. Save one JSX Frame, confirm editor selection, export PNG and React into a dedicated local folder, audit layout and verify React against the same revision. Inspect saved, editorConfirmed, delivery and targetMet separately. Retry identical arguments and operationId after transport failures. Never draw a duplicate to fix export errors.");
    let fields = &mut draw["inputSchema"]["properties"];
    fields["widths"] = json!({"type":"array","maxItems":3,"items":{"type":"integer","minimum":240,"maximum":4096}});
    fields["target"] = json!({"type":"number","minimum":0,"maximum":100});
    fields["includeCode"] = json!({"type":"boolean"});
    draw
}

pub fn deliver(store: &SqliteStore, args: &Value) -> Result<Value, String> {
    let target = args
        .get("target")
        .map_or(Some(100.), Value::as_f64)
        .filter(|n| (0.0..=100.).contains(n))
        .ok_or("Meta de 0 a 100")?;
    if let Some(v) = args.get("widths") {
        let list = v.as_array().ok_or("Larguras inválidas")?;
        if list.len() > 3 || list.iter().any(|w| !matches!(w.as_u64(), Some(240..=4096))) {
            return Err("Use até três larguras de 240 a 4096".into());
        }
    }
    let raw = run(store, args, true)?;
    let mut receipt: Value = serde_json::from_str(
        raw["content"][0]["text"]
            .as_str()
            .ok_or("Recibo inválido")?,
    )
    .map_err(|e| e.to_string())?;
    let export = || -> Result<Value, String> {
        let rev = receipt["revision"].as_i64().ok_or("Revisão ausente")?;
        let doc = store
            .snapshot(args["projectId"].as_str().ok_or("Projeto ausente")?, rev)
            .map_err(|e| e.to_string())?;
        let id = receipt["frameId"].as_str().ok_or("Quadro ausente")?;
        let frame = doc.node(id).ok_or("Quadro não encontrado na revisão")?;
        let widths = if args["widths"].is_array() {
            args["widths"].clone()
        } else {
            json!([390, 768]
                .into_iter()
                .filter(|w| (*w as f64) < frame.width)
                .collect::<Vec<_>>())
        };
        let png = render_png(&doc, Some(id)).map_err(|e| e.to_string())?;
        let mut code = export_code(&doc, CodeFormat::React, Some(id)).map_err(|e| e.to_string())?;
        let mut report = json!({"projectId":receipt["projectId"],"revision":rev,"frameId":id,"target":target,"targetMet":null,"verified":false,"widths":widths});
        match verify_react(&doc, id, &widths, true, true) {
            Ok(mut qa) => {
                if let Some(s) = qa["code"].take().as_str() {
                    code = s.to_owned()
                }
                let views = qa["after"].as_array().ok_or("Sem resultados visuais")?;
                report["verified"] = json!(true);
                report["targetMet"] = json!(
                    !views.is_empty()
                        && views
                            .iter()
                            .all(|v| v["exactPercent"].as_f64().is_some_and(|p| p >= target))
                );
                report["views"]=json!(views.iter().map(|v|json!({"width":v["width"],"exactPercent":v["exactPercent"],"changed":v["changed"],"sizeMismatch":v["sizeMismatch"]})).collect::<Vec<_>>());
                report["comparison"] = qa;
            }
            Err(e) => report["verificationError"] = e.into(),
        }
        let folder = store
            .directory
            .join("exports")
            .join(format!("r{rev}-{}", new_id()));
        fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let mut scoped = doc.clone();
        let mut children = std::collections::HashMap::new();
        for node in &doc.nodes {
            if let Some(parent) = node.parent_id.as_deref() {
                children
                    .entry(parent)
                    .or_insert_with(Vec::new)
                    .push(node.id.as_str())
            }
        }
        let mut ids = std::collections::HashSet::new();
        let mut pending = vec![id];
        while let Some(key) = pending.pop() {
            if ids.insert(key) {
                if let Some(nodes) = children.get(key) {
                    pending.extend(nodes.iter().copied())
                }
            }
        }
        scoped.nodes.retain(|node| ids.contains(node.id.as_str()));
        report["layout"] = imhotep_export::review::audit(&scoped, None);
        report["layoutIssues"] = json!(report["layout"]["issues"].as_array().map(Vec::len));
        fs::write(folder.join("Canvas.png"), png)
            .and_then(|_| fs::write(folder.join("Design.tsx"), &code))
            .and_then(|_| fs::write(folder.join("Report.json"), report.to_string()))
            .and_then(|_| fs::write(folder.join("index.html"), report_html(&frame.name, &report)))
            .map_err(|e| e.to_string())?;
        report["directory"] = folder.to_string_lossy().as_ref().into();
        for key in ["comparison", "layout"] {
            report.as_object_mut().unwrap().remove(key);
        }
        if args["includeCode"] == true {
            report["code"] = code.into()
        }
        Ok(report)
    };
    receipt["delivery"] = export().unwrap_or_else(|e| json!({"error":e,"verified":false}));
    ok_json(&receipt)
}

fn report_html(title: &str, report: &Value) -> String {
    use imhotep_export::escape_xml;
    let mut cards = String::new();
    let status = match report["targetMet"].as_bool() {
        Some(true) => "Meta visual atingida",
        Some(false) => "Revisão visual necessária",
        None => "Comparação indisponível",
    };
    for v in report["comparison"]["after"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let percent = v["exactPercent"]
            .as_f64()
            .map(|p| format!("{p:.2}%"))
            .unwrap_or_else(|| "Tamanho divergente".into());
        let heat = escape_xml(v["heatmap"].as_str().unwrap_or(""));
        let w = v["width"].as_u64().unwrap_or_default();
        let count = v["changed"].as_u64().unwrap_or_default();
        cards.push_str(&format!(r#"<article><div><small>{w} px</small><strong>{percent}</strong><small>{count} pixels diferentes</small></div><img src="{heat}" alt="Mapa de diferenças em {w} px"></article>"#));
    }
    let summary = if report["verified"] == true {
        format!("Meta de {}% de pixels idênticos. Os mapas destacam as regiões com diferenças. Alertas de layout no quadro: {}.",report["target"],report["layoutIssues"])
    } else {
        "O desenho foi salvo. O React está disponível sem verificação visual. Consulte o relatório para ver a causa.".into()
    };
    include_str!("receipt.html")
        .replace("__REV__", &report["revision"].to_string())
        .replace("__STATUS__", status)
        .replace("__SUMMARY__", &summary)
        .replace("__VIEWS__", &cards)
        .replace("__TITLE__", &escape_xml(title))
}

fn moodboard(info: &Value, jpeg: &str) -> Result<Value, String> {
    if jpeg.is_empty() || jpeg.len() > 999_970 {
        return Err("Captura indisponível ou muito grande".into());
    }
    let mut layers = vec![
        json!({"key":0,"autoPosition":true,"type":"frame","name":"Referências","x":0,"y":0,"width":840,"height":720,"fill":"#F6F5F2"}),
        json!({"key":1,"parent":0,"type":"image","name":"Página compartilhada","x":40,"y":40,"width":400,"height":640,"src":format!("data:image/jpeg;base64,{jpeg}")}),
    ];
    fn label(nodes: &mut Vec<Value>, text: &str, x: i32, y: i32, size: i32) {
        nodes.push(json!({"key":nodes.len(),"parent":0,"type":"text","name":"Referência","text":text.chars().take(42).collect::<String>(),"x":x,"y":y,"width":800-x,"height":size*2,"fontSize":size,"fill":"#24231F"}));
    }
    label(&mut layers, "Referências", 476, 46, 28);
    label(
        &mut layers,
        info["origin"].as_str().unwrap_or(""),
        476,
        96,
        13,
    );
    label(&mut layers, "Paleta", 476, 152, 18);
    let mut count = 0;
    for item in info["colors"].as_array().into_iter().flatten() {
        let Some(raw) = item[0]
            .as_str()
            .and_then(|c| c.strip_prefix("rgb("))
            .and_then(|c| c.strip_suffix(')'))
        else {
            continue;
        };
        let Ok(rgb) = raw
            .split(',')
            .map(|s| s.trim().parse::<u8>())
            .collect::<Result<Vec<_>, _>>()
        else {
            continue;
        };
        let [r, g, b] = rgb.as_slice() else { continue };
        let hex = format!("#{r:02X}{g:02X}{b:02X}");
        let (x, y) = (476 + 110 * (count % 3), 192 + 86 * (count / 3));
        layers.push(json!({"key":layers.len(),"parent":0,"type":"rectangle","name":hex,"x":x,"y":y,"width":96,"height":48,"radius":8,"fill":hex}));
        label(&mut layers, &hex, x, y + 52, 12);
        count += 1;
        if count == 6 {
            break;
        }
    }
    for (key, title, y) in [
        ("fonts", "Tipografia", 390),
        ("spacing", "Espaçamentos", 548),
    ] {
        label(&mut layers, title, 476, y, 18);
        for (i, item) in info[key]
            .as_array()
            .into_iter()
            .flatten()
            .take(4)
            .enumerate()
        {
            if let Some(value) = item[0].as_str() {
                label(&mut layers, value, 476, y + 34 + i as i32 * 25, 13);
            }
        }
    }
    Ok(json!({"nodes":layers}))
}

#[test]
fn shared_capture_is_data_only() {
    let layers=moodboard(&json!({"origin":"https://example.org","colors":[["rgb(22, 88, 255)",3],["invalid",2]],"fonts":[["Inter 14px",5]]}),"abc").unwrap();
    let nodes = layers["nodes"].as_array().unwrap();
    assert!(nodes.iter().any(|n| n["fill"] == "#1658FF"));
    assert!(nodes.iter().any(|n| n["text"] == "Inter 14px"));
    for n in nodes {
        let mut node = n.clone();
        node["id"] = json!(format!("board-{}", n["key"]));
        serde_json::from_value::<imhotep_core::Node>(node).unwrap();
    }
}
