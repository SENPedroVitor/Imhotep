use super::*;
use std::collections::{BTreeMap, BTreeSet};
pub fn definitions() -> [Value; 3] {
    [
        json!({"name":"studio_review","description":"Audit layout at desktop and mobile widths. Simulate text fixes, reject new issues, optionally verify React against native renders. Never edits the source. Pass suggested operations to apply_patch only after approval.","inputSchema":{"type":"object","required":["projectId"],"properties":{"projectId":{"type":"string"},"frameId":{"type":"string"},"widths":{"type":"array","items":{"type":"integer"}},"target":{"type":"number"},"includeCode":{"type":"boolean"}}}}),
        json!({"name":"design_branch","description":"fork creates an independent project at revision. preview compares branch revision 0, branch head and parent head. merge saves a conflict-free result as a NEW canvas only. Supply both reviewed revisions for merge.","inputSchema":{"type":"object","required":["projectId","action"],"properties":{"projectId":{"type":"string"},"action":{"enum":["fork","preview","merge"]},"revision":{"type":"integer"},"branchId":{"type":"string"},"baseRevision":{"type":"integer"},"branchRevision":{"type":"integer"}}}}),
        json!({"name":"layout_grid","description":"Arrange selected free-layout siblings in a grid with row heights and column widths calculated from contents. Preview by default.","inputSchema":{"type":"object","required":["projectId","nodeIds","columns"],"properties":{"projectId":{"type":"string"},"columns":{"type":"integer"},"gap":{"type":"number"},"nodeIds":{"type":"array","items":{"type":"string"}},"apply":{"type":"boolean"},"baseRevision":{"type":"integer"},"author":{"type":"string"},"operationId":{"type":"string"}}}}),
    ]
}
fn audit(d: &Document, widths: &[Value]) -> Vec<Value> {
    std::iter::once(None)
        .chain(widths.iter().map(Value::as_f64))
        .map(|w| imhotep_export::review::audit(d, w))
        .collect()
}
fn problems(r: &Value) -> BTreeSet<String> {
    let mut result = BTreeSet::new();
    for issue in r["issues"].as_array().into_iter().flatten() {
        result.insert(
            json!([
                issue["kind"],
                issue["nodeId"],
                issue["otherId"],
                issue["property"]
            ])
            .to_string(),
        );
    }
    for issue in r["accessibility"].as_array().into_iter().flatten() {
        result.insert(issue.to_string());
    }
    for issue in r["lint"]["issues"].as_array().into_iter().flatten() {
        result.insert(issue.to_string());
    }
    result
}
fn indexed(doc: &Document) -> BTreeMap<&str, &imhotep_core::Node> {
    doc.nodes.iter().map(|n| (n.id.as_str(), n)).collect()
}
pub fn run(store: &SqliteStore, tool: &str, a: &Value) -> Result<Value, String> {
    let id = a["projectId"].as_str().ok_or("Projeto obrigatório")?;
    let rec = store.get(id).map_err(|e| e.to_string())?;
    let d = &rec.document;
    let rev = rec.revision;
    if tool == "studio_review" {
        let widths = if a["widths"].is_null() {
            let max = a["frameId"]
                .as_str()
                .and_then(|id| d.node(id))
                .map(|n| n.width)
                .unwrap_or(1440.);
            json!([390, 768]
                .into_iter()
                .filter(|&w| (w as f64) < max)
                .collect::<Vec<_>>())
        } else {
            a["widths"].clone()
        };
        let list = widths
            .as_array()
            .filter(|v| v.len() <= 3 && v.iter().all(|w| matches!(w.as_u64(), Some(240..=4096))))
            .ok_or("Use até três larguras de 240 a 4096")?;
        let before = audit(d, list);
        let fixes = imhotep_export::review::text_fixes(d);
        let mut candidate = d.clone();
        let mut after = before.clone();
        let mut ops = vec![];
        if !fixes.is_empty() {
            let test = imhotep_core::apply_operations(d, &fixes).map_err(|e| e.to_string())?;
            let reports = audit(&test, list);
            let safe = reports.iter().zip(&before).all(|(n, o)| {
                n["truncated"] == false
                    && o["truncated"] == false
                    && problems(n).is_subset(&problems(o))
            });
            if safe
                && reports
                    .iter()
                    .zip(&before)
                    .any(|(n, o)| problems(n).len() < problems(o).len())
            {
                candidate = test;
                after = reports;
                ops = fixes;
            }
        }
        let target = a["target"].as_f64().unwrap_or(100.);
        if !(0.0..=100.).contains(&target) {
            return Err("Meta inválida".into());
        }
        let mut report = json!({"revision":rev,"before":before,"after":after,"operations":ops,"target":target,"applied":false});
        if let Some(frame) = a["frameId"].as_str() {
            let visual = verify_react(&candidate, frame, &widths, true, a["includeCode"] == true)?;
            report["targetMet"] = json!(visual["after"].as_array().is_some_and(|views| !views
                .is_empty()
                && views
                    .iter()
                    .all(|v| v["exactPercent"].as_f64().is_some_and(|p| p >= target))));
            report["react"] = visual;
        }
        return ok_json(&report);
    }
    if tool == "layout_grid" {
        let ids = a["nodeIds"]
            .as_array()
            .filter(|v| (2..=256).contains(&v.len()))
            .ok_or("Selecione 2 a 256 camadas")?;
        let cols = a["columns"]
            .as_u64()
            .filter(|&v| v > 0 && v <= ids.len() as u64)
            .ok_or("Colunas inválidas")? as usize;
        let gap = a["gap"].as_f64().unwrap_or(16.);
        if !(0.0..=4096.).contains(&gap) {
            return Err("Espaço inválido".into());
        }
        let mut nodes = vec![];
        let mut seen = BTreeSet::new();
        let mut widths = vec![0f64; cols];
        for (i, key) in ids.iter().enumerate() {
            let n = d.node(key.as_str().ok_or("ID")?).ok_or("Nó ausente")?;
            if n.locked || !seen.insert(&n.id) {
                return Err("Nó bloqueado ou repetido".into());
            }
            widths[i % cols] = widths[i % cols].max(n.width);
            nodes.push(n);
        }
        let first = nodes[0];
        if nodes
            .iter()
            .any(|n| n.parent_id != first.parent_id || n.page_id != first.page_id)
            || first
                .parent_id
                .as_deref()
                .and_then(|id| d.node(id))
                .is_some_and(|p| !matches!(p.layout, None | Some(imhotep_core::LayoutMode::None)))
        {
            return Err("Selecione irmãos em posicionamento livre".into());
        }
        let mut ops = vec![];
        let mut y = first.y;
        for row in nodes.chunks(cols) {
            let mut x = first.x;
            let mut height = 0f64;
            for (i, n) in row.iter().enumerate() {
                ops.push(Operation::UpdateNode {
                    id: n.id.clone(),
                    changes: serde_json::Map::from_iter([
                        ("x".into(), json!(x)),
                        ("y".into(), json!(y)),
                    ]),
                });
                height = height.max(n.height);
                x += widths[i] + gap;
            }
            y += height + gap;
        }
        if a["apply"] == true {
            return mutate_ops(store, a, ops);
        }
        return ok_json(&json!({"revision":rev,"operations":ops}));
    }
    if a["action"] == "fork" {
        let origin = a["revision"].as_i64().unwrap_or(rev);
        let mut branch = store.snapshot(id, origin).map_err(|e| e.to_string())?;
        branch.name = format!("{} · proposta r{}", branch.name, origin);
        let created = store.create("", Some(branch)).map_err(|e| e.to_string())?;
        return ok_json(&json!({"branchId":created.id,"projectId":id,"revision":origin}));
    }
    if a["action"] != "preview" && a["action"] != "merge" {
        return Err("Ação inválida".into());
    }
    let other = store
        .get(a["branchId"].as_str().ok_or("branchId")?)
        .map_err(|e| e.to_string())?;
    let mut base = store.snapshot(&other.id, 0).map_err(|e| e.to_string())?;
    let mut origin = store
        .snapshot(
            id,
            a["revision"]
                .as_i64()
                .ok_or("Revisão de origem obrigatória")?,
        )
        .map_err(|e| e.to_string())?;
    origin.name = base.name.clone();
    if origin != base {
        return Err("A origem não corresponde à proposta".into());
    }
    let mut proposal = other.document;
    let proposed_nodes = std::mem::take(&mut proposal.nodes);
    let base_nodes = std::mem::take(&mut base.nodes);
    if proposal != base {
        return Err(
            "A mesclagem aceita mudanças de camadas. Revise os metadados separadamente.".into(),
        );
    }
    base.nodes = base_nodes;
    proposal.nodes = proposed_nodes;
    let map = indexed(&base);
    let incoming = indexed(&proposal);
    let current = indexed(d);
    let mut merged = d.clone();
    let mut changes = vec![];
    let mut conflicts = vec![];
    let mut combined = BTreeMap::new();
    for id in map
        .keys()
        .chain(incoming.keys())
        .copied()
        .collect::<BTreeSet<_>>()
    {
        let (old, new, ours) = (map.get(id), incoming.get(id), current.get(id));
        if old == new || ours == new {
            continue;
        }
        if old != ours {
            if let (Some(base), Some(local), Some(remote)) = (old, ours, new) {
                if let Some(node) = merge_fields(base, local, remote) {
                    combined.insert(id, node);
                    changes.push(id);
                    continue;
                }
            }
            conflicts.push(id);
            continue;
        }
        changes.push(id);
    }
    let selected: BTreeSet<_> = changes.iter().copied().collect();
    merged.nodes.retain_mut(|n| {
        if !selected.contains(n.id.as_str()) {
            return true;
        }
        if let Some(v) = incoming.get(n.id.as_str()) {
            *n = combined
                .get(n.id.as_str())
                .cloned()
                .unwrap_or_else(|| (**v).clone());
            true
        } else {
            false
        }
    });
    merged.nodes.extend(
        proposal
            .nodes
            .iter()
            .filter(|n| selected.contains(n.id.as_str()) && !current.contains_key(n.id.as_str()))
            .cloned(),
    );
    let mut result = json!({"baseRevision":rev,"branchRevision":other.revision,"changes":changes,"combined":combined.keys().collect::<Vec<_>>(),"conflicts":conflicts});
    if a["action"] == "merge" {
        if !conflicts.is_empty()
            || a["baseRevision"] != rev
            || a["branchRevision"] != other.revision
        {
            return Err("Conflito ou revisão alterada. Revise a proposta.".into());
        }
        merged.name = format!("{} · integrado", d.name);
        result["projectId"] = store
            .create("", Some(merged))
            .map_err(|e| e.to_string())?
            .id
            .into();
    }
    ok_json(&result)
}

// Keep arrays and structured properties atomic. Never guess when both sides
// change the same field or either side changes node identity.
fn merge_fields(
    base: &imhotep_core::Node,
    local: &imhotep_core::Node,
    remote: &imhotep_core::Node,
) -> Option<imhotep_core::Node> {
    if base.node_type != local.node_type
        || base.node_type != remote.node_type
        || local.locked
        || remote.locked
    {
        return None;
    }
    let (b, l, r) = (json!(base), json!(local), json!(remote));
    let mut out = l.clone();
    for key in b.as_object()?.keys().chain(r.as_object()?.keys()) {
        if b.get(key) == r.get(key) || l.get(key) == r.get(key) {
            continue;
        }
        if b.get(key) != l.get(key) {
            return None;
        }
        if let Some(value) = r.get(key) {
            out[key] = value.clone()
        } else {
            out.as_object_mut()?.remove(key);
        }
    }
    serde_json::from_value(out).ok()
}
#[test]
fn merge_disjoint_edits() {
    let base = imhotep_core::Node::new_rect("A", 0., 0., 64., 48.);
    let mut a = base.clone();
    a.x = 10.;
    let mut b = base.clone();
    b.fill = Some("#334455".into());
    let m = merge_fields(&base, &a, &b).unwrap();
    assert_eq!(m.x, 10.);
    assert_eq!(m.fill, b.fill);
    b.x = 22.;
    assert!(merge_fields(&base, &a, &b).is_none());
}
