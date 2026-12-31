use super::*;
pub fn tools() -> [Value; 4] {
    [
        json!({"name":"review_layout","description":"Inspect resolved geometry, suspected overlap, text overflow estimates, WCAG contrast, token links, palette, spacing and fonts. Optional viewport width for mobile, tablet or desktop. No edits.","inputSchema":{"type":"object","properties":{"projectId":{"type":"string"},"width":{"type":"integer","minimum":240,"maximum":4096}},"required":["projectId"]}}),
        json!({"name":"repair_text","description":"Preview increasing undersized multiline text boxes without touching components. Set apply=true with revision, author and operationId to commit and recheck.","inputSchema":{"type":"object","properties":{"projectId":{"type":"string"},"apply":{"type":"boolean"},"baseRevision":{"type":"integer"},"author":{"type":"string"},"operationId":{"type":"string"}},"required":["projectId"]}}),
        json!({"name":"edit_vector","description":"Inspect Bézier contours or edit one anchor or subdivide a segment at t (0..1). Set junction=true to translate all coincident anchors with handles. Positions and handles are absolute path coordinates. Writes require baseRevision, operationId and author.","inputSchema":{"type":"object","properties":{"projectId":{"type":"string"},"nodeId":{"type":"string"},"contour":{"type":"integer","minimum":0},"index":{"type":"integer","minimum":0},"junction":{"type":"boolean"},"t":{"type":"number"},"anchor":{"type":"object","properties":{"x":{"type":"number"},"y":{"type":"number"},"handleIn":{"type":"array","items":{"type":"number"}},"handleOut":{"type":"array","items":{"type":"number"}}},"required":["x","y"]},"baseRevision":{"type":"integer"},"author":{"type":"string"},"operationId":{"type":"string"}},"required":["projectId","nodeId"]}}),
        json!({"name":"copy_component","description":"Copy a reusable main component and descendants from a project as an independent local component. Resolve a source project and component ID with get_design_system.","inputSchema":{"type":"object","properties":{"projectId":{"type":"string"},"sourceProjectId":{"type":"string"},"componentId":{"type":"string"},"pageId":{"type":"string"},"baseRevision":{"type":"integer"},"author":{"type":"string"},"operationId":{"type":"string"}},"required":["projectId","sourceProjectId","componentId","baseRevision","author","operationId"]}}),
    ]
}
pub fn run(store: &SqliteStore, name: &str, a: &Value) -> Result<Value, String> {
    let key = |k: &str| a[k].as_str().ok_or_else(|| format!("{k} obrigatório"));
    let rec = store.get(key("projectId")?).map_err(|e| e.to_string())?;
    let doc = &rec.document;
    match name {
        "review_layout" => {
            let width = if a["width"].is_null() {
                None
            } else {
                Some(
                    a["width"]
                        .as_u64()
                        .filter(|w| (240..=4096).contains(w))
                        .ok_or("Largura inválida")? as f64,
                )
            };
            let mut report = imhotep_export::review::audit(doc, width);
            report["revision"] = rec.revision.into();
            ok_json(&report)
        }
        "repair_text" => {
            let ops = imhotep_export::review::text_fixes(doc);
            if a["apply"] != true || ops.is_empty() {
                return ok_json(&json!({"revision":rec.revision,"operations":ops,"applied":false}));
            }
            mutate_ops(store, a, ops)?;
            let latest = store.get(&rec.id).map_err(|e| e.to_string())?;
            ok_json(
                &json!({"revision":latest.revision,"applied":true,"review":imhotep_export::review::audit(&latest.document,None)}),
            )
        }
        "edit_vector" => {
            use imhotep_core::vector::*;
            let n = doc.node(key("nodeId")?).ok_or("Camada inexistente")?;
            if n.node_type != NodeType::Path {
                return Err("Selecione um caminho".into());
            }
            let mut paths = path_to_contours(
                &parse_svg_path(n.path_data.as_deref().ok_or("Sem vetor")?)
                    .map_err(|e| e.to_string())?,
            );
            if a["anchor"].is_null() && a["t"].is_null() {
                return ok_json(&json!({"contours":paths,"revision":rec.revision}));
            }
            if n.locked {
                return Err("Caminho bloqueado".into());
            }
            let c = paths
                .get_mut(a["contour"].as_u64().unwrap_or(0) as usize)
                .ok_or("Contorno inválido")?;
            let i = a["index"].as_u64().ok_or("Índice inválido")? as usize;
            if !a["t"].is_null() {
                let t = a["t"]
                    .as_f64()
                    .filter(|t| *t > 0. && *t < 1.)
                    .ok_or("t deve estar entre 0 e 1")?;
                if i >= c.anchors.len() || (!c.closed && i + 1 >= c.anchors.len()) {
                    return Err("Segmento inválido".into());
                }
                c.subdivide_segment(i, t).map_err(|e| e.to_string())?
            } else if a["junction"] == true {
                let point = c.anchors.get(i).ok_or("Âncora inválida")?;
                let from = (point.x, point.y);
                let to: imhotep_core::vector::VectorAnchor =
                    serde_json::from_value(a["anchor"].clone()).map_err(|e| e.to_string())?;
                imhotep_core::vector::move_junction(&mut paths, from, (to.x, to.y));
            } else {
                *c.anchors.get_mut(i).ok_or("Âncora inválida")? =
                    serde_json::from_value(a["anchor"].clone()).map_err(|e| e.to_string())?;
            }
            let d = paths
                .iter()
                .map(|c| c.to_svg_d())
                .collect::<Vec<_>>()
                .join(" ");
            mutate_ops(
                store,
                a,
                vec![Operation::UpdateNode {
                    id: n.id.clone(),
                    changes: serde_json::Map::from_iter([("pathData".into(), d.into())]),
                }],
            )
        }
        "copy_component" => {
            let src = store
                .get(key("sourceProjectId")?)
                .map_err(|e| e.to_string())?;
            let component = key("componentId")?;
            let page = a["pageId"]
                .as_str()
                .or_else(|| doc.pages.first().map(|p| p.id.as_str()))
                .ok_or("Página ausente")?;
            if !doc.pages.iter().any(|p| p.id == page) {
                return Err("Página inválida".into());
            }
            let mut queue = vec![(
                src.document
                    .node(component)
                    .filter(|n| n.component_main == Some(true))
                    .ok_or("Componente ausente")?,
                None,
            )];
            let mut ops = vec![];
            let mut tokens = doc.tokens.clone();
            while let Some((original, parent)) = queue.pop() {
                let mut n = original.clone();
                n.id = format!("lib-{}-{}", key("operationId")?, ops.len());
                n.parent_id = parent;
                n.page_id = Some(page.into());
                n.source_id = None;
                n.component_id = None;
                n.instance_overrides.clear();
                n.component_set_id = None;
                if n.parent_id.is_none() {
                    n.x = doc
                        .nodes
                        .iter()
                        .filter(|x| x.parent_id.is_none())
                        .map(|x| x.x + x.width + 64.)
                        .fold(0., f64::max);
                    n.y = 0.;
                }
                for tid in n.token_bindings.values() {
                    let token = src
                        .document
                        .tokens
                        .iter()
                        .find(|t| t.id == *tid)
                        .ok_or("Token de origem ausente")?;
                    match tokens.iter().find(|t| t.id == *tid) {
                        Some(old) if old != token => {
                            return Err(format!("Conflito de token {tid}"))
                        }
                        None => tokens.push(token.clone()),
                        _ => {}
                    }
                }
                for child in src.document.children_of(&original.id).into_iter().rev() {
                    queue.push((child, Some(n.id.clone())))
                }
                ops.push(Operation::CreateNode { node: n });
            }
            if tokens != doc.tokens {
                ops.insert(
                    0,
                    Operation::SetProjectData {
                        field: "tokens".into(),
                        value: json!(tokens),
                    },
                )
            }
            mutate_ops(store, a, ops)
        }
        _ => Err("Ferramenta inválida".into()),
    }
}
