use kurbo::{BezPath, CubicBez, PathEl, Point, QuadBez};
use serde::{Deserialize, Serialize};
use svgtypes::{PathParser, PathSegment};

use crate::{CoreError, CoreResult};

/// Editable Bezier anchor for the interactive vector/pen tool.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VectorAnchor {
    pub x: f64,
    pub y: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handle_in: Option<(f64, f64)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handle_out: Option<(f64, f64)>,
}

/// Editable contour composed of anchors.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VectorContour {
    pub anchors: Vec<VectorAnchor>,
    pub closed: bool,
}

impl VectorContour {
    pub fn to_bez_path(&self) -> BezPath {
        let mut path = BezPath::new();
        if self.anchors.is_empty() {
            return path;
        }
        let first = &self.anchors[0];
        path.move_to(Point::new(first.x, first.y));
        let count = if self.closed {
            self.anchors.len()
        } else {
            self.anchors.len().saturating_sub(1)
        };
        for i in 0..count {
            let a = &self.anchors[i];
            let b = &self.anchors[(i + 1) % self.anchors.len()];
            match (a.handle_out, b.handle_in) {
                (Some((c1x, c1y)), Some((c2x, c2y))) => {
                    path.curve_to(
                        Point::new(c1x, c1y),
                        Point::new(c2x, c2y),
                        Point::new(b.x, b.y),
                    );
                }
                (Some((c1x, c1y)), None) => {
                    path.curve_to(
                        Point::new(c1x, c1y),
                        Point::new(b.x, b.y),
                        Point::new(b.x, b.y),
                    );
                }
                (None, Some((c2x, c2y))) => {
                    path.curve_to(
                        Point::new(a.x, a.y),
                        Point::new(c2x, c2y),
                        Point::new(b.x, b.y),
                    );
                }
                (None, None) => {
                    path.line_to(Point::new(b.x, b.y));
                }
            }
        }
        if self.closed {
            path.close_path();
        }
        path
    }

    pub fn to_svg_d(&self) -> String {
        serialize_svg_path(&self.to_bez_path())
    }

    /// Subdivides segment `seg_idx` at parameter `t` in `(0, 1)` using de Casteljau's algorithm.
    pub fn subdivide_segment(&mut self, seg_idx: usize, t: f64) -> CoreResult<()> {
        let len = self.anchors.len();
        if len < 2 || (!self.closed && seg_idx + 1 >= len) || (self.closed && seg_idx >= len) {
            return Err(CoreError::bad_request("Segmento inválido para subdivisão"));
        }
        let t = t.clamp(0.05, 0.95);
        let next_idx = (seg_idx + 1) % len;
        let a = self.anchors[seg_idx].clone();
        let b = self.anchors[next_idx].clone();
        let p0 = Point::new(a.x, a.y);
        let p3 = Point::new(b.x, b.y);
        let p1 = a.handle_out.map(|(x, y)| Point::new(x, y)).unwrap_or(p0);
        let p2 = b.handle_in.map(|(x, y)| Point::new(x, y)).unwrap_or(p3);

        let is_curve = a.handle_out.is_some() || b.handle_in.is_some();
        let (left_c1, mid_in, mid, mid_out, right_c2) = if is_curve {
            let p01 = p0.lerp(p1, t);
            let p12 = p1.lerp(p2, t);
            let p23 = p2.lerp(p3, t);
            let p012 = p01.lerp(p12, t);
            let p123 = p12.lerp(p23, t);
            let p0123 = p012.lerp(p123, t);
            (
                Some((p01.x, p01.y)),
                Some((p012.x, p012.y)),
                p0123,
                Some((p123.x, p123.y)),
                Some((p23.x, p23.y)),
            )
        } else {
            (None, None, p0.lerp(p3, t), None, None)
        };

        self.anchors[seg_idx].handle_out = left_c1;
        self.anchors[next_idx].handle_in = right_c2;
        self.anchors.insert(
            seg_idx + 1,
            VectorAnchor {
                x: mid.x,
                y: mid.y,
                handle_in: mid_in,
                handle_out: mid_out,
            },
        );
        Ok(())
    }
}

/// Parses an SVG `d` string into a `kurbo::BezPath`.
pub fn parse_svg_path(d: &str) -> CoreResult<BezPath> {
    let mut path = BezPath::new();
    let mut cur = Point::ZERO;
    let mut start = Point::ZERO;
    let mut last_ctrl: Option<Point> = None;

    for seg in PathParser::from(d) {
        let seg = seg.map_err(|e| CoreError::bad_request(format!("Path SVG inválido: {e}")))?;
        match seg {
            PathSegment::MoveTo { abs, x, y } => {
                cur = if abs {
                    Point::new(x, y)
                } else {
                    Point::new(cur.x + x, cur.y + y)
                };
                start = cur;
                path.move_to(cur);
                last_ctrl = None;
            }
            PathSegment::LineTo { abs, x, y } => {
                cur = if abs {
                    Point::new(x, y)
                } else {
                    Point::new(cur.x + x, cur.y + y)
                };
                path.line_to(cur);
                last_ctrl = None;
            }
            PathSegment::HorizontalLineTo { abs, x } => {
                cur = Point::new(if abs { x } else { cur.x + x }, cur.y);
                path.line_to(cur);
                last_ctrl = None;
            }
            PathSegment::VerticalLineTo { abs, y } => {
                cur = Point::new(cur.x, if abs { y } else { cur.y + y });
                path.line_to(cur);
                last_ctrl = None;
            }
            PathSegment::CurveTo {
                abs,
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => {
                let (c1, c2, end) = if abs {
                    (Point::new(x1, y1), Point::new(x2, y2), Point::new(x, y))
                } else {
                    (
                        Point::new(cur.x + x1, cur.y + y1),
                        Point::new(cur.x + x2, cur.y + y2),
                        Point::new(cur.x + x, cur.y + y),
                    )
                };
                path.curve_to(c1, c2, end);
                last_ctrl = Some(c2);
                cur = end;
            }
            PathSegment::SmoothCurveTo { abs, x2, y2, x, y } => {
                let c1 = match last_ctrl {
                    Some(prev) => Point::new(2.0 * cur.x - prev.x, 2.0 * cur.y - prev.y),
                    None => cur,
                };
                let (c2, end) = if abs {
                    (Point::new(x2, y2), Point::new(x, y))
                } else {
                    (
                        Point::new(cur.x + x2, cur.y + y2),
                        Point::new(cur.x + x, cur.y + y),
                    )
                };
                path.curve_to(c1, c2, end);
                last_ctrl = Some(c2);
                cur = end;
            }
            PathSegment::Quadratic { abs, x1, y1, x, y } => {
                let (c1, end) = if abs {
                    (Point::new(x1, y1), Point::new(x, y))
                } else {
                    (
                        Point::new(cur.x + x1, cur.y + y1),
                        Point::new(cur.x + x, cur.y + y),
                    )
                };
                let cb: CubicBez = QuadBez::new(cur, c1, end).raise();
                path.curve_to(cb.p1, cb.p2, cb.p3);
                last_ctrl = Some(c1);
                cur = end;
            }
            PathSegment::SmoothQuadratic { abs, x, y } => {
                let c1 = match last_ctrl {
                    Some(prev) => Point::new(2.0 * cur.x - prev.x, 2.0 * cur.y - prev.y),
                    None => cur,
                };
                let end = if abs {
                    Point::new(x, y)
                } else {
                    Point::new(cur.x + x, cur.y + y)
                };
                let cb: CubicBez = QuadBez::new(cur, c1, end).raise();
                path.curve_to(cb.p1, cb.p2, cb.p3);
                last_ctrl = Some(c1);
                cur = end;
            }
            PathSegment::EllipticalArc {
                abs,
                rx,
                ry,
                x_axis_rotation,
                large_arc,
                sweep,
                x,
                y,
            } => {
                let end = if abs {
                    Point::new(x, y)
                } else {
                    Point::new(cur.x + x, cur.y + y)
                };
                let svg_arc = kurbo::SvgArc {
                    from: cur,
                    to: end,
                    radii: kurbo::Vec2::new(rx, ry),
                    x_rotation: x_axis_rotation.to_radians(),
                    large_arc,
                    sweep,
                };
                if let Some(arc) = kurbo::Arc::from_svg_arc(&svg_arc) {
                    arc.to_cubic_beziers(0.1, |p1, p2, p3| {
                        path.curve_to(p1, p2, p3);
                    });
                } else {
                    path.line_to(end);
                }
                cur = end;
                last_ctrl = None;
            }
            PathSegment::ClosePath { .. } => {
                path.close_path();
                cur = start;
                last_ctrl = None;
            }
        }
    }

    Ok(path)
}

/// Serializes a `kurbo::BezPath` to canonical SVG `d` syntax.
pub fn serialize_svg_path(path: &BezPath) -> String {
    let mut out = String::new();
    for el in path.elements() {
        if !out.is_empty() {
            out.push(' ');
        }
        match *el {
            PathEl::MoveTo(p) => out.push_str(&format!("M {:.2} {:.2}", p.x, p.y)),
            PathEl::LineTo(p) => out.push_str(&format!("L {:.2} {:.2}", p.x, p.y)),
            PathEl::QuadTo(p1, p2) => {
                out.push_str(&format!("Q {:.2} {:.2} {:.2} {:.2}", p1.x, p1.y, p2.x, p2.y))
            }
            PathEl::CurveTo(p1, p2, p3) => out.push_str(&format!(
                "C {:.2} {:.2} {:.2} {:.2} {:.2} {:.2}",
                p1.x, p1.y, p2.x, p2.y, p3.x, p3.y
            )),
            PathEl::ClosePath => out.push('Z'),
        }
    }
    out
}

/// Extracts editable contours from a `kurbo::BezPath`.
pub fn path_to_contours(path: &BezPath) -> Vec<VectorContour> {
    let mut contours = Vec::new();
    let mut current: Option<VectorContour> = None;

    for el in path.elements() {
        match *el {
            PathEl::MoveTo(p) => {
                if let Some(c) = current.take() {
                    if !c.anchors.is_empty() {
                        contours.push(c);
                    }
                }
                current = Some(VectorContour {
                    anchors: vec![VectorAnchor {
                        x: p.x,
                        y: p.y,
                        handle_in: None,
                        handle_out: None,
                    }],
                    closed: false,
                });
            }
            PathEl::LineTo(p) => {
                if let Some(c) = current.as_mut() {
                    c.anchors.push(VectorAnchor {
                        x: p.x,
                        y: p.y,
                        handle_in: None,
                        handle_out: None,
                    });
                }
            }
            PathEl::CurveTo(c1, c2, p) => {
                if let Some(c) = current.as_mut() {
                    if let Some(prev) = c.anchors.last_mut() {
                        prev.handle_out = Some((c1.x, c1.y));
                    }
                    c.anchors.push(VectorAnchor {
                        x: p.x,
                        y: p.y,
                        handle_in: Some((c2.x, c2.y)),
                        handle_out: None,
                    });
                }
            }
            PathEl::QuadTo(q, p) => {
                if let Some(c) = current.as_mut() {
                    let prev_pt = c
                        .anchors
                        .last()
                        .map(|a| Point::new(a.x, a.y))
                        .unwrap_or(Point::ZERO);
                    let cb = QuadBez::new(prev_pt, q, p).raise();
                    if let Some(prev) = c.anchors.last_mut() {
                        prev.handle_out = Some((cb.p1.x, cb.p1.y));
                    }
                    c.anchors.push(VectorAnchor {
                        x: p.x,
                        y: p.y,
                        handle_in: Some((cb.p2.x, cb.p2.y)),
                        handle_out: None,
                    });
                }
            }
            PathEl::ClosePath => {
                if let Some(mut c) = current.take() {
                    c.closed = true;
                    if c.anchors.len() > 1 {
                        let first = c.anchors[0].clone();
                        let last = c.anchors.last().unwrap().clone();
                        if (first.x - last.x).abs() < 1e-3 && (first.y - last.y).abs() < 1e-3 {
                            c.anchors[0].handle_in = last.handle_in;
                            c.anchors.pop();
                        }
                    }
                    if !c.anchors.is_empty() {
                        contours.push(c);
                    }
                }
            }
        }
    }
    if let Some(c) = current {
        if !c.anchors.is_empty() {
            contours.push(c);
        }
    }
    contours
}

/// Translate all branches meeting at one point without changing their tangents.
pub fn move_junction(paths:&mut [VectorContour],from:(f64,f64),to:(f64,f64)){
    for a in paths.iter_mut().flat_map(|p|&mut p.anchors){
        if (a.x,a.y)==from {
            for h in [&mut a.handle_in,&mut a.handle_out].into_iter().flatten(){
                h.0+=to.0-from.0;
                h.1+=to.1-from.1;
            }
            (a.x,a.y)=to;
        }
    }
}
