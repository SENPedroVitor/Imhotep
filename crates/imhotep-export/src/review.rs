// Layout inspection uses resolved world bounds. Text width is only an estimate.
use imhotep_core::{lint_design, Document, NodeType, Operation};
use imhotep_layout::{compute_layout, responsive::viewport};
use serde_json::{json, Value};
use std::collections::BTreeMap;
pub fn audit(source: &Document, width: Option<f64>) -> Value {
    let resized = width.map(|w| viewport(source, w));
    let doc = resized.as_ref().unwrap_or(source);
    let rects = compute_layout(doc);
    let mut issues = Vec::new();
    let mut accessibility = Vec::new();
    let mut palette = BTreeMap::<String, usize>::new();
    let mut typography = BTreeMap::<String, usize>::new();
    let mut spacing = BTreeMap::<String, usize>::new();
    let mut resolved = doc.clone();
    for n in &mut resolved.nodes {
        let Some(r) = rects.get(&n.id) else { continue };
        n.width = r.width;
        n.height = r.height;
        if let Some(parent) = n.parent_id.as_ref().and_then(|p| rects.get(p)) {
            n.x = r.x - parent.x;
            n.y = r.y - parent.y
        }
    }
    let mut siblings = std::collections::HashMap::<&str, Vec<&imhotep_core::Node>>::new();
    for n in doc.nodes.iter().filter(|n| n.visible) {
        let Some(r) = rects.get(&n.id) else { continue };
        if let Some(tag @ ("button" | "input" | "a")) = n.semantic_tag.as_deref() {
            if r.width < 24. || r.height < 24. {
                accessibility.push(json!({"kind":"smallTarget","nodeId":n.id,"width":r.width,"height":r.height,"minimum":24}));
            }
            let label = n
                .semantic
                .as_ref()
                .and_then(|s| s.props.get("aria-label"))
                .and_then(Value::as_str);
            let has_text = doc.children_of(&n.id).iter().any(|child| {
                child.visible && child.text.as_ref().is_some_and(|s| !s.trim().is_empty())
            });
            if label.is_none_or(|s| s.trim().is_empty())
                && (tag == "input"
                    || !has_text && n.text.as_ref().is_none_or(|s| s.trim().is_empty()))
            {
                accessibility
                    .push(json!({"kind":"missingAccessibleLabel","nodeId":n.id,"tag":tag}));
            }
        }
        if let Some(fill) = doc.resolve_color(n, "fill").filter(|f| f != "none") {
            *palette.entry(fill).or_default() += 1;
        }
        for name in ["gap", "padding"] {
            if let Some(v) = doc.resolve_number(n, name) {
                *spacing.entry(v.to_string()).or_default() += 1
            }
        }
        for (prop, id) in &n.token_bindings {
            if doc.resolve_token_value(id).is_none() {
                issues.push(json!({"kind":"missingToken","nodeId":n.id,"property":prop,"token":id}))
            }
        }
        if n.node_type == NodeType::Text {
            let fs = doc.resolve_number(n, "fontSize").unwrap_or(16.);
            *typography
                .entry(format!(
                    "{} {}px {}",
                    n.font_family.as_deref().unwrap_or("Inter"),
                    fs,
                    n.font_weight.unwrap_or(400)
                ))
                .or_default() += 1;
            let text = n.text.as_deref().unwrap_or("");
            let lines = text.lines().count().max(1);
            let height = fs * (1. + 1.35 * (lines - 1) as f64);
            let width = text
                .lines()
                .map(|l| l.chars().count())
                .max()
                .unwrap_or_default() as f64
                * fs
                * 0.53;
            if height > r.height + 0.5 || width > r.width + 1. {
                issues.push(json!({"kind":"possibleTextOverflow","nodeId":n.id,"estimatedWidth":width.ceil(),"minimumHeight":height.ceil()}))
            }
        }
        if let Some(pid) = n.parent_id.as_deref() {
            let group = siblings.entry(pid).or_default();
            if issues.len() < 500 {
                for other in group.iter().filter(|other| {
                    n.node_type == NodeType::Text && other.node_type == NodeType::Text
                        || n.node_type == NodeType::Frame && other.node_type == NodeType::Frame
                }) {
                    let b = rects[&other.id];
                    let dx = r.right().min(b.right()) - r.x.max(b.x);
                    let dy = r.bottom().min(b.bottom()) - r.y.max(b.y);
                    if dx > 1. && dy > 1. {
                        issues.push(json!({"kind":"siblingOverlap","nodeId":n.id,"otherId":other.id,"area":dx*dy}));
                        if issues.len() >= 500 {
                            break;
                        }
                    }
                }
            }
            group.push(n);
        }
    }
    let mut lint = lint_design(&resolved);
    lint.issues.truncate(250);
    let truncated = issues.len() >= 500;
    issues.truncate(500);
    json!({"viewport":width,"accessibility":accessibility,"lint":lint,"issues":issues,"truncated":truncated,"palette":palette,"typography":typography,"spacing":spacing})
}
pub fn text_fixes(doc: &Document) -> Vec<Operation> {
    doc.nodes
        .iter()
        .filter(|n| {
            n.visible
                && !n.locked
                && n.node_type == NodeType::Text
                && n.source_id.is_none()
                && n.component_main != Some(true)
        })
        .filter_map(|n| {
            let lines = n.text.as_deref()?.lines().count().max(1);
            let height = (doc.resolve_number(n, "fontSize").unwrap_or(16.)
                * (1. + 1.35 * (lines - 1) as f64))
                .ceil();
            if height <= n.height || n.token_bindings.contains_key("height") {
                return None;
            }
            let mut p = n.parent_id.as_deref();
            while let Some(parent) = p.and_then(|pid| doc.node(pid)) {
                if parent.locked
                    || !parent.visible
                    || parent.component_main == Some(true)
                    || parent.source_id.is_some()
                {
                    return None;
                }
                p = parent.parent_id.as_deref();
            }
            Some(Operation::UpdateNode {
                id: n.id.clone(),
                changes: serde_json::Map::from_iter([("height".into(), json!(height))]),
            })
        })
        .collect()
}
