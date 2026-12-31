pub mod responsive;
use std::collections::HashMap;

use imhotep_core::{Document, LayoutMode, Node, NodeType};
use taffy::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComputedRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl ComputedRect {
    pub fn right(&self) -> f64 {
        self.x + self.width
    }
    pub fn bottom(&self) -> f64 {
        self.y + self.height
    }
    pub fn center_x(&self) -> f64 {
        self.x + self.width / 2.0
    }
    pub fn center_y(&self) -> f64 {
        self.y + self.height / 2.0
    }
    pub fn contains(&self, px: f64, py: f64) -> bool {
        px >= self.x && px <= self.right() && py >= self.y && py <= self.bottom()
    }
}

pub fn sizing(n: &Node, axis: &str) -> &'static str {
    match n
        .semantic
        .as_ref()
        .and_then(|s| s.layout.get(axis)?.as_str())
    {
        Some("hug") => "hug",
        Some("fill") => "fill",
        _ => "fixed",
    }
}
fn measure(doc: &Document, node: &Node, values: &mut HashMap<String, (f64, f64)>) -> (f64, f64) {
    let mut size = (node.width, node.height);
    let children = doc.children_of(&node.id);
    let gap = doc.resolve_number(node, "gap").unwrap_or_default();
    let pad = doc.resolve_number(node, "padding").unwrap_or_default();
    let count = children.len();
    let mut sum = (0., 0.);
    let mut max = (0_f64, 0_f64);
    for c in children {
        let (w, h) = measure(doc, c, values);
        sum.0 += w;
        sum.1 += h;
        max.0 = max.0.max(w);
        max.1 = max.1.max(h);
    }
    let gaps = count.saturating_sub(1) as f64 * gap;
    let natural = match node.layout {
        Some(LayoutMode::Horizontal) => (sum.0 + gaps, max.1),
        Some(LayoutMode::Vertical) => (max.0, sum.1 + gaps),
        Some(LayoutMode::Grid) => {
            let cols = node.columns.unwrap_or(2).clamp(1, 24) as usize;
            let rows = count.div_ceil(cols);
            (
                max.0 * cols as f64 + gap * (cols - 1) as f64,
                max.1 * rows as f64 + gap * rows.saturating_sub(1) as f64,
            )
        }
        _ => size,
    };
    if count > 0
        && matches!(
            node.layout,
            Some(LayoutMode::Horizontal | LayoutMode::Vertical | LayoutMode::Grid)
        )
    {
        if sizing(node, "widthMode") == "hug" {
            size.0 = (natural.0 + pad * 2.).max(1.)
        }
        if sizing(node, "heightMode") == "hug" {
            size.1 = (natural.1 + pad * 2.).max(1.)
        }
    }
    values.insert(node.id.clone(), size);
    size
}

/// Computes resolved world-space bounding rectangles for every node in `doc`
/// using Taffy (Flexbox & CSS Grid) for Auto Layout frames and preserving free coordinates otherwise.
pub fn compute_layout(doc: &Document) -> HashMap<String, ComputedRect> {
    let mut world = HashMap::with_capacity(doc.nodes.len());
    let roots: Vec<&Node> = doc.nodes.iter().filter(|n| n.parent_id.is_none()).collect();

    let mut sizes = HashMap::new();
    let hug = doc
        .nodes
        .iter()
        .any(|n| sizing(n, "widthMode") == "hug" || sizing(n, "heightMode") == "hug");
    for root in roots {
        let (rw, rh) = if hug {
            measure(doc, root, &mut sizes)
        } else {
            (root.width, root.height)
        };
        layout_subtree(doc, root, root.x, root.y, rw, rh, &sizes, &mut world);
    }

    world
}

fn layout_subtree(
    doc: &Document,
    node: &Node,
    wx: f64,
    wy: f64,
    w: f64,
    h: f64,
    sizes: &HashMap<String, (f64, f64)>,
    out: &mut HashMap<String, ComputedRect>,
) {
    out.insert(
        node.id.clone(),
        ComputedRect {
            x: wx,
            y: wy,
            width: w,
            height: h,
        },
    );

    if node.node_type != NodeType::Frame {
        return;
    }

    let children: Vec<&Node> = doc.children_of(&node.id);
    if children.is_empty() {
        return;
    }

    let mode = node.layout.unwrap_or(LayoutMode::None);
    if mode == LayoutMode::None {
        for child in children {
            layout_subtree(
                doc,
                child,
                wx + child.x,
                wy + child.y,
                sizes.get(&child.id).map_or(child.width, |r| r.0),
                sizes.get(&child.id).map_or(child.height, |r| r.1),
                sizes,
                out,
            );
        }
        return;
    }

    // Use Taffy for Auto Layout (Horizontal, Vertical, Grid)
    let mut tree: TaffyTree<()> = TaffyTree::new();
    if node.semantic_tag.as_deref() == Some("tr") {
        tree.disable_rounding();
    }
    let pad = doc.resolve_number(node, "padding").unwrap_or(0.0) as f32;
    let gap = doc.resolve_number(node, "gap").unwrap_or(0.0) as f32;

    let mut child_taffy_ids = Vec::with_capacity(children.len());
    for child in &children {
        let (cw, ch) = sizes
            .get(&child.id)
            .copied()
            .unwrap_or((child.width, child.height));
        let fill_w = sizing(child, "widthMode") == "fill";
        let fill_h = sizing(child, "heightMode") == "fill";
        let grow =
            mode == LayoutMode::Horizontal && fill_w || mode == LayoutMode::Vertical && fill_h;
        let style = Style {
            flex_grow: if grow { 1. } else { 0. },
            flex_basis: if grow {
                Dimension::Length(0.)
            } else {
                Dimension::Auto
            },
            size: Size {
                width: if fill_w {
                    Dimension::Auto
                } else {
                    Dimension::Length(cw as f32)
                },
                height: if fill_h {
                    Dimension::Auto
                } else {
                    Dimension::Length(ch as f32)
                },
            },
            flex_shrink: 0.0,
            ..Default::default()
        };
        if let Ok(cid) = tree.new_leaf(style) {
            child_taffy_ids.push((*child, cid));
        }
    }

    let mut parent_style = Style {
        align_items: node
            .semantic
            .as_ref()
            .and_then(|s| s.layout.get("alignItems")?.as_str())
            .filter(|v| *v == "center")
            .map(|_| AlignItems::Center),
        size: Size {
            width: Dimension::Length(w as f32),
            height: Dimension::Length(h as f32),
        },
        padding: Rect::length(pad),
        gap: Size {
            width: LengthPercentage::Length(gap),
            height: LengthPercentage::Length(gap),
        },
        ..Default::default()
    };

    match mode {
        LayoutMode::Horizontal => {
            parent_style.display = Display::Flex;
            parent_style.flex_direction = FlexDirection::Row;
            parent_style.flex_wrap = if node.wrap == Some(true) {
                FlexWrap::Wrap
            } else {
                FlexWrap::NoWrap
            };
        }
        LayoutMode::Vertical => {
            parent_style.display = Display::Flex;
            parent_style.flex_direction = FlexDirection::Column;
            parent_style.flex_wrap = if node.wrap == Some(true) {
                FlexWrap::Wrap
            } else {
                FlexWrap::NoWrap
            };
        }
        LayoutMode::Grid => {
            let cols = node.columns.unwrap_or(2).clamp(1, 24) as u16;
            parent_style.display = Display::Grid;
            parent_style.grid_template_columns =
                vec![repeat(GridTrackRepetition::Count(cols), vec![fr(1.0_f32)])];
        }
        LayoutMode::None => {}
    }

    let leaf_ids: Vec<NodeId> = child_taffy_ids.iter().map(|(_, id)| *id).collect();
    if let Ok(root_id) = tree.new_with_children(parent_style, &leaf_ids) {
        let available = Size {
            width: AvailableSpace::Definite(w as f32),
            height: AvailableSpace::Definite(h as f32),
        };
        if tree.compute_layout(root_id, available).is_ok() {
            for (child, cid) in child_taffy_ids {
                if let Ok(layout) = tree.layout(cid) {
                    let cx = wx + layout.location.x as f64;
                    let cy = wy + layout.location.y as f64;
                    let cw = (layout.size.width as f64).max(1.0);
                    let ch = (layout.size.height as f64).max(1.0);
                    layout_subtree(doc, child, cx, cy, cw, ch, sizes, out);
                }
            }
            return;
        }
    }

    // Fallback if taffy fails
    for child in children {
        layout_subtree(
            doc,
            child,
            wx + child.x,
            wy + child.y,
            child.width,
            child.height,
            sizes,
            out,
        );
    }
}

/// Returns a copy of `doc` with child `x/y/width/height` updated to their computed Taffy positions.
pub fn apply_computed_layout(doc: &Document) -> Document {
    let world = compute_layout(doc);
    let mut out = doc.clone();
    for node in &mut out.nodes {
        if let Some(r) = world.get(&node.id) {
            if let Some(pid) = &node.parent_id {
                if let Some(pr) = world.get(pid) {
                    node.x = r.x - pr.x;
                    node.y = r.y - pr.y;
                    node.width = r.width;
                    node.height = r.height;
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use imhotep_core::Document;

    #[test]
    fn taffy_vertical_and_grid_layout() {
        let doc = Document::sample_studio();
        let rects = compute_layout(&doc);
        let badge = rects.get("node-badge").unwrap();
        let heading = rects.get("node-heading").unwrap();
        // Login frame is at (60, 60) with padding 28, gap 18
        assert!((badge.x - 88.0).abs() < 1.0);
        assert!((badge.y - 88.0).abs() < 1.0);
        assert!((heading.y - (88.0 + 52.0 + 18.0)).abs() < 1.0);

        // Grid 2 columns
        let c1 = rects.get("node-card-1").unwrap();
        let c2 = rects.get("node-card-2").unwrap();
        assert!(c2.x > c1.x);
        assert!((c1.y - c2.y).abs() < 1.0);
    }
}

#[test]
fn hug_and_fill_respect_siblings_and_padding() {
    let mut doc = Document::blank("flow");
    doc.nodes.clear();
    let mut parent = Node::new_frame("row", 0., 0., 300., 140.);
    parent.layout = Some(LayoutMode::Horizontal);
    parent.padding = Some(10.);
    parent.gap = Some(8.);
    parent
        .semantic
        .get_or_insert_default()
        .layout
        .insert("heightMode".into(), "hug".into());
    let mut a = Node::new_rect("left", 0., 0., 72., 30.);
    a.parent_id = Some(parent.id.clone());
    let mut b = Node::new_rect("right", 0., 0., 10., 22.);
    b.parent_id = a.parent_id.clone();
    for key in ["widthMode", "heightMode"] {
        b.semantic
            .get_or_insert_default()
            .layout
            .insert(key.into(), "fill".into());
    }
    doc.nodes = vec![parent, a, b];
    let m = compute_layout(&doc);
    assert_eq!(m[&doc.nodes[0].id].height, 50.);
    assert_eq!(m[&doc.nodes[2].id].width, 200.);
    assert_eq!(m[&doc.nodes[2].id].height, 30.);
}
