use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use kurbo::{Affine, BezPath, PathEl, Point};
use serde::{Deserialize, Serialize};

use crate::model::{Node, NodeType};
use crate::shapes::node_local_path;
use crate::vector::serialize_svg_path;
use crate::{CoreError, CoreResult};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum BooleanKind {
    Union,
    Subtract,
    Intersect,
    Exclude,
}

/// Flattens a `BezPath` in world space into closed polygon rings `Vec<Vec<[f64; 2]>>`.
fn flatten_to_contours(path: &BezPath, tolerance: f64) -> Vec<Vec<[f64; 2]>> {
    let mut contours: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut current: Vec<[f64; 2]> = Vec::new();

    kurbo::flatten(path.elements().iter().copied(), tolerance, |el| match el {
        PathEl::MoveTo(p) => {
            if current.len() >= 3 {
                contours.push(std::mem::take(&mut current));
            } else {
                current.clear();
            }
            current.push([p.x, p.y]);
        }
        PathEl::LineTo(p) => {
            let pt = [p.x, p.y];
            if current.last() != Some(&pt) {
                current.push(pt);
            }
        }
        PathEl::ClosePath => {
            if current.len() >= 3 {
                contours.push(std::mem::take(&mut current));
            } else {
                current.clear();
            }
        }
        _ => {}
    });

    if current.len() >= 3 {
        contours.push(current);
    }
    contours
}

fn node_world_contours(node: &Node) -> Vec<Vec<[f64; 2]>> {
    let mut path = node_local_path(node, node.width, node.height);
    let mut affine = Affine::translate((node.x, node.y));
    if let Some(rot) = node.rotation {
        if rot.abs() > 1e-6 {
            let cx = node.width / 2.0;
            let cy = node.height / 2.0;
            affine = Affine::translate((node.x + cx, node.y + cy))
                * Affine::rotate(rot.to_radians())
                * Affine::translate((-cx, -cy));
        }
    }
    path.apply_affine(affine);
    flatten_to_contours(&path, 0.25)
}

/// Executes a 2D boolean operation on 2+ nodes and returns a new `Path` node with normalized bounds.
pub fn boolean_combine(nodes: &[&Node], kind: BooleanKind, new_id: String) -> CoreResult<Node> {
    if nodes.len() < 2 {
        return Err(CoreError::bad_request(
            "Operação booleana requer pelo menos 2 elementos",
        ));
    }
    let rule = match kind {
        BooleanKind::Union => OverlayRule::Union,
        BooleanKind::Subtract => OverlayRule::Difference,
        BooleanKind::Intersect => OverlayRule::Intersect,
        BooleanKind::Exclude => OverlayRule::Xor,
    };

    let mut acc: Vec<Vec<[f64; 2]>> = node_world_contours(nodes[0]);
    for n in &nodes[1..] {
        let clip = node_world_contours(n);
        let shapes = acc.overlay(&clip, rule, FillRule::NonZero);
        acc = shapes.into_iter().flatten().collect();
    }

    if acc.is_empty() {
        return Err(CoreError::bad_request(
            "Operação booleana resultou em geometria vazia",
        ));
    }

    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for ring in &acc {
        for &[x, y] in ring {
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
    }
    let w = (max_x - min_x).max(1.0);
    let h = (max_y - min_y).max(1.0);

    let mut result_path = BezPath::new();
    for ring in acc {
        if ring.len() < 3 {
            continue;
        }
        result_path.move_to(Point::new(ring[0][0] - min_x, ring[0][1] - min_y));
        for &[x, y] in &ring[1..] {
            result_path.line_to(Point::new(x - min_x, y - min_y));
        }
        result_path.close_path();
    }

    let first = nodes[0];
    let mut out = Node::base(
        NodeType::Path,
        format!("Boolean {:?}", kind),
        min_x,
        min_y,
        w,
        h,
    );
    out.id = new_id;
    out.parent_id = first.parent_id.clone();
    out.page_id = first.page_id.clone();
    out.fill = first.fill.clone().or_else(|| Some("#565BFF".into()));
    out.stroke = first.stroke.clone();
    out.stroke_width = first.stroke_width;
    out.opacity = first.opacity;
    out.fills = first.fills.clone();
    out.strokes = first.strokes.clone();
    out.path_data = Some(serialize_svg_path(&result_path));
    out.path_width = Some(w);
    out.path_height = Some(h);
    Ok(out)
}
