use crate::{ExportError, ExportResult};
use imhotep_core::{Document, Node, NodeType};
use imhotep_layout::{compute_layout, ComputedRect};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

pub fn clip(m: &Node, parent: &Node, layout: &HashMap<String, ComputedRect>) -> Option<String> {
    let r = layout.get(&m.id)?;
    let p = layout.get(&parent.id)?;
    let local = imhotep_core::shapes::node_local_path(m, r.width, r.height);
    let tf = kurbo::Affine::translate((r.x - p.x, r.y - p.y))
        * kurbo::Affine::rotate_about(
            m.rotation.unwrap_or_default().to_radians(),
            (r.width / 2., r.height / 2.),
        );
    Some(imhotep_core::vector::serialize_svg_path(&(tf * local)))
}

fn sample(doc: &Document, root: &Node, ids: &HashSet<&str>, width: f64) -> Value {
    let d = imhotep_layout::responsive::viewport(doc, width);
    let layout = compute_layout(&d);
    let mut boxes = serde_json::Map::new();
    let mut masks = serde_json::Map::new();
    for n in d.nodes.iter().filter(|n| ids.contains(n.id.as_str())) {
        let Some(r) = layout.get(&n.id) else { continue };
        let parent = n.parent_id.as_deref().and_then(|id| d.node(id));
        if n.is_mask {
            if let Some(path) = parent.and_then(|p| clip(n, p, &layout)) {
                masks.insert(n.id.clone(), path.into());
            }
            continue;
        }
        let (x, y) = if n.id == root.id {
            (0., 0.)
        } else {
            parent
                .and_then(|p| layout.get(&p.id))
                .map(|p| (r.x - p.x, r.y - p.y))
                .unwrap_or((n.x, n.y))
        };
        boxes.insert(
            n.id.clone(),
            json!([x, y, r.width, r.height, d.resolve_number(n, "fontSize")]),
        );
    }
    json!({"width":width,"boxes":boxes,"masks":masks})
}

pub fn component(
    doc: &Document,
    root: Option<&Node>,
    fonts: &str,
    body: &str,
) -> ExportResult<String> {
    let mut ids = HashSet::new();
    let mut stack: Vec<_> = root.into_iter().collect();
    while let Some(n) = stack.pop() {
        if ids.insert(n.id.as_str()) {
            stack.extend(doc.children_of(&n.id));
        }
    }
    let selected = |n: &&Node| ids.contains(n.id.as_str());
    let adaptive = doc.nodes.iter().filter(selected).any(|n| {
        n.semantic.as_ref().is_some_and(|s| {
            ["mobile", "tablet", "responsive"]
                .iter()
                .any(|k| s.layout.contains_key(*k))
        })
    });
    let mut sizes = Vec::new();
    if let Some(root) = root.filter(|_| adaptive) {
        let mut widths = vec![
            240., 320., 390., 480., 600., 601., 768., 960., 961., 1024., 1280., 1440.,
        ];
        for n in doc.nodes.iter().filter(selected) {
            if let Some(at) = n
                .semantic
                .as_ref()
                .and_then(|s| s.layout.get("stackAt")?.as_u64())
                .filter(|v| (240..=1920).contains(v))
            {
                widths.extend([at as f64, at as f64 + 1.]);
            }
        }
        widths.sort_by(f64::total_cmp);
        widths.dedup();
        if widths.len() > 76 {
            return Err(ExportError::Svg(
                "Limite de 32 pontos de quebra personalizados".into(),
            ));
        }
        for w in widths
            .into_iter()
            .filter(|w| *w < root.width)
            .chain([root.width])
        {
            sizes.push(sample(doc, root, &ids, w));
        }
    }
    let mut avatars = serde_json::Map::new();
    let mut tracks = Vec::new();
    if doc
        .nodes
        .iter()
        .filter(selected)
        .any(|n| n.node_type == NodeType::Avatar)
        || !doc.animations.is_empty()
    {
        let bundle = crate::semantic::bundle(doc).map_err(ExportError::Svg)?;
        for n in doc.nodes.iter().filter(selected) {
            if let Some(a) = bundle["avatars"].get(&n.id) {
                avatars.insert(n.id.clone(), a.clone());
            }
        }
        for t in bundle["tracks"].as_array().into_iter().flatten() {
            if ids.contains(t["id"].as_str().unwrap_or("")) {
                tracks.push(t.clone());
            }
        }
    }
    emit(
        fonts,
        body,
        json!({"events":imhotep_core::semantic::EVENTS.into_iter().map(|(e,s)|(e,s.as_str())).collect::<std::collections::BTreeMap<_,_>>(),"sizes":sizes,"avatars":avatars,"tracks":tracks,"links":links(doc,&ids)}),
    )
}
fn links(doc: &Document, ids: &HashSet<&str>) -> Value {
    json!(doc
        .interactions
        .iter()
        .filter(|i| ids.contains(i.source_id.as_str()))
        .collect::<Vec<_>>())
}
fn emit(fonts: &str, body: &str, data: Value) -> ExportResult<String> {
    let runtime = include_str!("react-runtime.tsx")
        .replace("{/* layers */}", &format!("\n{fonts}\n{body}\n"));
    Ok(format!("// Imhotep Studio\n'use client';\nimport * as React from 'react';\nconst scene: Scene = {};\n{runtime}\n",serde_json::to_string(&data)?))
}
