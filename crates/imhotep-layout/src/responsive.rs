use imhotep_core::{Document, HorizontalConstraint, LayoutMode, Node};

fn px(value: &str) -> Option<f64> {
    let v: f64 = value.trim().strip_suffix("px")?.parse().ok()?;
    (v.is_finite() && v >= 0.).then_some(v)
}
fn size(value: &str, width: f64) -> Option<f64> {
    if let Some(v) = px(value) {
        return Some(v);
    }
    let mut args = value.strip_prefix("clamp(")?.strip_suffix(')')?.split(',');
    let lo = px(args.next()?)?;
    let vw = args
        .next()?
        .trim()
        .strip_suffix("vw")?
        .parse::<f64>()
        .ok()?;
    let hi = px(args.next()?)?;
    (lo <= hi && vw.is_finite()).then(|| (width * vw / 100.).clamp(lo, hi))
}

// Viewport styles are resolved on a copy. Resizing never mutates the source design.
pub fn viewport(source: &Document, width: f64) -> Document {
    let mut doc = source.clone();
    for n in &mut doc.nodes {
        let Some(s) = &n.semantic else { continue };
        if let Some(limit) = s.layout.get("stackAt").and_then(|v| v.as_u64()) {
            if width <= limit as f64 {
                n.layout = Some(LayoutMode::Vertical);
            }
        }
        for i in 0..3 {
            let read = |key: &str| {
                match i {
                    0 => s.layout.get(key),
                    1 if width <= 960. => s.layout.get("tablet")?.get(key),
                    2 if width <= 600. => s.layout.get("mobile")?.get(key),
                    _ => None,
                }
                .and_then(|v| v.as_str())
            };
            if let Some(v) = read("padding").and_then(px) {
                n.padding = Some(v)
            }
            if let Some(v) = read("gap").and_then(px) {
                n.gap = Some(v)
            }
            if let Some(v) = read("fontSize").and_then(|v| size(v, width)) {
                n.font_size = Some(v)
            }
            if read("flexDirection") == Some("column") && !s.layout.contains_key("stackAt") {
                n.layout = Some(LayoutMode::Vertical)
            }
        }
    }
    let roots: Vec<_> = source
        .nodes
        .iter()
        .filter(|n| n.parent_id.is_none())
        .collect();
    for root in roots {
        fit(&mut doc, source, root, width.min(root.width));
    }
    doc
}
fn fit(doc: &mut Document, src: &Document, original: &Node, width: f64) {
    let Some(parent) = doc.node_mut(&original.id) else {
        return;
    };
    parent.width = width;
    let pad = parent.padding.unwrap_or_default();
    let gap = parent.gap.unwrap_or_default();
    let mode = parent.layout.unwrap_or(LayoutMode::None);
    let children = src.children_of(&original.id);
    if children.is_empty() {
        return;
    }
    let inner = (width - 2. * pad).max(1.);
    let remaining = inner - gap * (children.len() - 1) as f64;
    let row = parent.semantic_tag.as_deref() == Some("tr");
    let grow = |n: &Node| {
        n.semantic
            .as_ref()
            .and_then(|s| s.layout.get("flexGrow"))
            .is_some()
    };
    let rigid: f64 = children
        .iter()
        .filter(|c| c.node_type == imhotep_core::NodeType::Avatar)
        .map(|c| c.width)
        .sum();
    let flex = children.iter().filter(|c| grow(c)).count();
    let fixed = children
        .iter()
        .filter(|c| !grow(c))
        .map(|c| c.width)
        .sum::<f64>();
    for child in &children {
        let mut w = match mode {
            LayoutMode::Vertical => inner,
            LayoutMode::Horizontal if row => remaining / children.len() as f64,
            LayoutMode::Horizontal if grow(child) => (remaining - fixed) / flex as f64,
            LayoutMode::Horizontal if child.node_type == imhotep_core::NodeType::Text => {
                child.width.min(remaining - rigid)
            }
            LayoutMode::Horizontal => child.width.min(remaining),
            _ => child.width,
        };
        if mode == LayoutMode::None {
            let delta = width - original.width;
            if let (Some(c), Some(n)) = (&child.constraints, doc.node_mut(&child.id)) {
                match c.horizontal {
                    HorizontalConstraint::Right => n.x += delta,
                    HorizontalConstraint::Center => n.x += delta / 2.,
                    HorizontalConstraint::Stretch => w += delta,
                    HorizontalConstraint::Scale if original.width > 0. => {
                        let ratio = width / original.width;
                        n.x *= ratio;
                        w *= ratio;
                    }
                    _ => {}
                }
            }
        }
        fit(doc, src, child, w.max(1.));
    }
    if mode == LayoutMode::Vertical {
        let needed = 2. * pad
            + gap * (children.len() - 1) as f64
            + children
                .iter()
                .filter_map(|c| doc.node(&c.id))
                .map(|c| c.height)
                .sum::<f64>();
        doc.node_mut(&original.id).unwrap().height = original.height.max(needed);
    }
}
/// Offset the glyphs inside a table cell, retaining the complete hit rectangle.
pub fn cell_origin(node: &Node, height: f64, fs: f64) -> (f64, f64) {
    if !matches!(node.semantic_tag.as_deref(), Some("th" | "td")) {
        return (0., 0.);
    }
    let padding = node
        .padding
        .filter(|v| *v > 0.)
        .or_else(|| {
            node.semantic
                .as_ref()
                .and_then(|s| s.layout.get("padding")?.as_str())
                .and_then(px)
        })
        .unwrap_or_default();
    (padding, ((height - fs * 1.2) * 0.5).round().max(0.))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn viewport_resolves_units_and_keeps_original() {
        assert_eq!(size("clamp(20px, 4vw, 36px)", 390.), Some(20.));
        assert_eq!(size("clamp(20px, 4vw, 36px)", 768.), Some(30.72));
        assert_eq!(size("clamp(20px, 4vw, 36px)", 1080.), Some(36.));
        let original = Document::blank("Test");
        let resized = viewport(&original, 390.);
        assert_eq!(original.nodes[0].width, 960.);
        assert_eq!(resized.nodes[0].width, 390.);
    }
}
