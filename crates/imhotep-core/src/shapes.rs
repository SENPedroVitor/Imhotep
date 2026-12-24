use std::f64::consts::PI;

use kurbo::{BezPath, Ellipse, Point, Rect, RoundedRect, Shape};

use crate::model::{Node, NodeType};
use crate::vector::parse_svg_path;

/// Generates a `kurbo::BezPath` in local node coordinates `[0..width, 0..height]`.
pub fn node_local_path(node: &Node, width: f64, height: f64) -> BezPath {
    match node.node_type {
        NodeType::Frame | NodeType::Rectangle | NodeType::Image | NodeType::Text => {
            let r = node.radius.unwrap_or(0.0).min(width / 2.0).min(height / 2.0);
            if r > 0.01 {
                RoundedRect::new(0.0, 0.0, width, height, r).to_path(0.1)
            } else {
                Rect::new(0.0, 0.0, width, height).to_path(0.1)
            }
        }
        NodeType::Ellipse => {
            Ellipse::new(
                Point::new(width / 2.0, height / 2.0),
                (width / 2.0, height / 2.0),
                0.0,
            )
            .to_path(0.1)
        }
        NodeType::Line => {
            let mut p = BezPath::new();
            p.move_to(Point::new(0.0, height / 2.0));
            p.line_to(Point::new(width, height / 2.0));
            p
        }
        NodeType::Arrow => arrow_path(width, height),
        NodeType::Polygon => polygon_path(width, height, node.polygon_sides.unwrap_or(6)),
        NodeType::Star => star_path(
            width,
            height,
            node.polygon_sides.unwrap_or(5),
            node.star_inner_ratio.unwrap_or(0.45),
        ),
        NodeType::Avatar => Rect::new(0.0, 0.0, width, height).to_path(0.1),
        NodeType::Path => {
            let mut path = node
                .path_data
                .as_deref()
                .and_then(|d| parse_svg_path(d).ok())
                .unwrap_or_default();
            let pw = node.path_width.unwrap_or(width).max(1.0);
            let ph = node.path_height.unwrap_or(height).max(1.0);
            let sx = width / pw;
            let sy = height / ph;
            if (sx - 1.0).abs() > 1e-6 || (sy - 1.0).abs() > 1e-6 {
                path.apply_affine(kurbo::Affine::scale_non_uniform(sx, sy));
            }
            path
        }
        NodeType::Icon => Rect::new(0.0, 0.0, width, height).to_path(0.1),
    }
}

pub fn polygon_path(width: f64, height: f64, sides: u32) -> BezPath {
    let n = sides.clamp(3, 64);
    let cx = width / 2.0;
    let cy = height / 2.0;
    let rx = width / 2.0;
    let ry = height / 2.0;
    let mut path = BezPath::new();
    for i in 0..n {
        let angle = -PI / 2.0 + (2.0 * PI * (i as f64) / (n as f64));
        let pt = Point::new(cx + rx * angle.cos(), cy + ry * angle.sin());
        if i == 0 {
            path.move_to(pt);
        } else {
            path.line_to(pt);
        }
    }
    path.close_path();
    path
}

pub fn star_path(width: f64, height: f64, points: u32, inner_ratio: f64) -> BezPath {
    let n = points.clamp(3, 64);
    let ratio = inner_ratio.clamp(0.1, 0.95);
    let cx = width / 2.0;
    let cy = height / 2.0;
    let rx = width / 2.0;
    let ry = height / 2.0;
    let mut path = BezPath::new();
    for i in 0..(n * 2) {
        let angle = -PI / 2.0 + (PI * (i as f64) / (n as f64));
        let scale = if i % 2 == 0 { 1.0 } else { ratio };
        let pt = Point::new(cx + rx * scale * angle.cos(), cy + ry * scale * angle.sin());
        if i == 0 {
            path.move_to(pt);
        } else {
            path.line_to(pt);
        }
    }
    path.close_path();
    path
}

pub fn arrow_path(width: f64, height: f64) -> BezPath {
    let cy = height / 2.0;
    let head = (height * 0.45).min(width * 0.35).max(8.0);
    let mut p = BezPath::new();
    p.move_to(Point::new(0.0, cy));
    p.line_to(Point::new(width, cy));
    p.move_to(Point::new(width - head, cy - head * 0.7));
    p.line_to(Point::new(width, cy));
    p.line_to(Point::new(width - head, cy + head * 0.7));
    p
}
