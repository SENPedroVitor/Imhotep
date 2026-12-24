//! Geometry helpers for open-bot-avatar silhouettes: flatten, winding, distance, contours.

use kurbo::{BezPath, PathEl, Point, Shape};

use crate::vector::parse_svg_path;

pub type Pt = [f64; 2];

#[derive(Debug, Clone, Copy)]
pub struct Bounds {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl Bounds {
    pub fn width(self) -> f64 {
        self.max_x - self.min_x
    }
    pub fn height(self) -> f64 {
        self.max_y - self.min_y
    }
}

pub fn flatten_svg_path(d: &str) -> Result<Vec<Vec<Pt>>, String> {
    let path = parse_svg_path(d).map_err(|e| e.to_string())?;
    Ok(flatten_bez(&path, 0.08))
}

pub fn flatten_bez(path: &BezPath, tolerance: f64) -> Vec<Vec<Pt>> {
    let mut flat = BezPath::new();
    kurbo::flatten(path.iter(), tolerance, |el| flat.push(el));
    let path = &flat;
    let mut polys = Vec::new();
    let mut cur: Vec<Pt> = Vec::new();
    let mut start = Point::ZERO;
    let flush = |cur: &mut Vec<Pt>, polys: &mut Vec<Vec<Pt>>| {
        if cur.len() >= 3 {
            polys.push(std::mem::take(cur));
        } else {
            cur.clear();
        }
    };
    for el in path.elements() {
        match *el {
            PathEl::MoveTo(p) => {
                flush(&mut cur, &mut polys);
                start = p;
                cur.push([p.x, p.y]);
            }
            PathEl::LineTo(p) => cur.push([p.x, p.y]),
            PathEl::QuadTo(_, _) | PathEl::CurveTo(_, _, _) => {
                // Handled by flattening the whole path below when curves appear.
                let _ = (tolerance, start);
            }
            PathEl::ClosePath => {
                if let Some(first) = cur.first().copied() {
                    if cur.last().copied() != Some(first) {
                        cur.push(first);
                    }
                }
                flush(&mut cur, &mut polys);
            }
        }
    }
    flush(&mut cur, &mut polys);
    polys
}

pub fn bounds_of(polys: &[Vec<Pt>]) -> Bounds {
    let mut b = Bounds {
        min_x: f64::INFINITY,
        min_y: f64::INFINITY,
        max_x: f64::NEG_INFINITY,
        max_y: f64::NEG_INFINITY,
    };
    for poly in polys {
        for p in poly {
            b.min_x = b.min_x.min(p[0]);
            b.min_y = b.min_y.min(p[1]);
            b.max_x = b.max_x.max(p[0]);
            b.max_y = b.max_y.max(p[1]);
        }
    }
    if !b.min_x.is_finite() {
        b = Bounds {
            min_x: 0.0,
            min_y: 0.0,
            max_x: 0.0,
            max_y: 0.0,
        };
    }
    b
}

/// Nonzero winding, SVG default fill rule.
pub fn winding(polys: &[Vec<Pt>], x: f64, y: f64) -> i32 {
    let mut w = 0;
    for poly in polys {
        if poly.len() < 2 {
            continue;
        }
        for i in 0..poly.len() {
            let p = poly[i];
            let q = poly[(i + 1) % poly.len()];
            if p[1] <= y {
                if q[1] > y && is_left(p, q, x, y) > 0.0 {
                    w += 1;
                }
            } else if q[1] <= y && is_left(p, q, x, y) < 0.0 {
                w -= 1;
            }
        }
    }
    w
}

fn is_left(p: Pt, q: Pt, x: f64, y: f64) -> f64 {
    (q[0] - p[0]) * (y - p[1]) - (x - p[0]) * (q[1] - p[1])
}

pub fn is_inside(polys: &[Vec<Pt>], x: f64, y: f64) -> bool {
    winding(polys, x, y) != 0
}

fn seg_dist(px: f64, py: f64, ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    let dx = bx - ax;
    let dy = by - ay;
    let len2 = dx * dx + dy * dy;
    let t = if len2 <= 1e-18 {
        0.0
    } else {
        (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0)
    };
    let qx = ax + t * dx;
    let qy = ay + t * dy;
    (px - qx).hypot(py - qy)
}

pub fn edge_distance(polys: &[Vec<Pt>], x: f64, y: f64) -> f64 {
    let mut best = f64::INFINITY;
    for poly in polys {
        if poly.len() < 2 {
            continue;
        }
        for i in 0..poly.len() {
            let a = poly[i];
            let b = poly[(i + 1) % poly.len()];
            best = best.min(seg_dist(x, y, a[0], a[1], b[0], b[1]));
        }
    }
    if best.is_finite() {
        best
    } else {
        0.0
    }
}

pub fn signed_distance(polys: &[Vec<Pt>], x: f64, y: f64) -> f64 {
    let d = edge_distance(polys, x, y);
    if is_inside(polys, x, y) {
        d
    } else {
        -d
    }
}

pub fn filled_area(polys: &[Vec<Pt>], b: Bounds) -> f64 {
    let step = 0.5;
    let mut area = 0.0;
    let mut y = b.min_y + step * 0.5;
    while y < b.max_y {
        let mut x = b.min_x + step * 0.5;
        while x < b.max_x {
            if is_inside(polys, x, y) {
                area += step * step;
            }
            x += step;
        }
        y += step;
    }
    area
}

fn fmt(n: f64) -> String {
    let r = (n * 100.0).round() / 100.0;
    if r == 0.0 {
        "0".into()
    } else {
        let s = format!("{r}");
        s
    }
}

pub fn loops_to_path(loops: &[Vec<Pt>]) -> String {
    let mut d = String::new();
    for lp in loops {
        if lp.len() < 3 {
            continue;
        }
        d.push_str(&format!("M{} {}", fmt(lp[0][0]), fmt(lp[0][1])));
        for p in &lp[1..] {
            d.push_str(&format!("L{} {}", fmt(p[0]), fmt(p[1])));
        }
        d.push('Z');
    }
    d
}

/// Marching-squares contours of a scalar field, assembled into closed loops.
pub fn contour_field(
    values: &[f64],
    nx: usize,
    ny: usize,
    x0: f64,
    y0: f64,
    step: f64,
    level: f64,
) -> Vec<Vec<Pt>> {
    if nx < 2 || ny < 2 {
        return Vec::new();
    }
    let mut segs: Vec<(Pt, Pt)> = Vec::new();
    let at = |i: usize, j: usize| values[j * nx + i];
    let interp = |ax: f64, ay: f64, av: f64, bx: f64, by: f64, bv: f64| -> Pt {
        let t = if (bv - av).abs() < 1e-12 {
            0.5
        } else {
            ((level - av) / (bv - av)).clamp(0.0, 1.0)
        };
        [ax + (bx - ax) * t, ay + (by - ay) * t]
    };
    for j in 0..ny - 1 {
        for i in 0..nx - 1 {
            let v0 = at(i, j);
            let v1 = at(i + 1, j);
            let v2 = at(i + 1, j + 1);
            let v3 = at(i, j + 1);
            let mut case = 0u8;
            if v0 >= level {
                case |= 1;
            }
            if v1 >= level {
                case |= 2;
            }
            if v2 >= level {
                case |= 4;
            }
            if v3 >= level {
                case |= 8;
            }
            if case == 0 || case == 15 {
                continue;
            }
            let x = x0 + i as f64 * step;
            let y = y0 + j as f64 * step;
            let top = interp(x, y, v0, x + step, y, v1);
            let right = interp(x + step, y, v1, x + step, y + step, v2);
            let bottom = interp(x, y + step, v3, x + step, y + step, v2);
            let left = interp(x, y, v0, x, y + step, v3);
            let mut push = |a: Pt, b: Pt| segs.push((a, b));
            match case {
                1 | 14 => push(left, top),
                2 | 13 => push(top, right),
                3 | 12 => push(left, right),
                4 | 11 => push(right, bottom),
                6 | 9 => push(top, bottom),
                7 | 8 => push(left, bottom),
                5 => {
                    let center = (v0 + v1 + v2 + v3) * 0.25;
                    if center >= level {
                        push(left, top);
                        push(right, bottom);
                    } else {
                        push(left, bottom);
                        push(top, right);
                    }
                }
                10 => {
                    let center = (v0 + v1 + v2 + v3) * 0.25;
                    if center >= level {
                        push(top, right);
                        push(left, bottom);
                    } else {
                        push(left, top);
                        push(right, bottom);
                    }
                }
                _ => {}
            }
        }
    }
    stitch(segs)
}

fn key(p: Pt) -> (i64, i64) {
    ((p[0] * 1000.0).round() as i64, (p[1] * 1000.0).round() as i64)
}

fn stitch(segs: Vec<(Pt, Pt)>) -> Vec<Vec<Pt>> {
    use std::collections::HashMap;
    let mut adj: HashMap<(i64, i64), Vec<(usize, bool)>> = HashMap::new();
    for (i, (a, b)) in segs.iter().enumerate() {
        adj.entry(key(*a)).or_default().push((i, true));
        adj.entry(key(*b)).or_default().push((i, false));
    }
    let mut used = vec![false; segs.len()];
    let mut loops = Vec::new();
    for start in 0..segs.len() {
        if used[start] {
            continue;
        }
        used[start] = true;
        let (a, b) = segs[start];
        let mut lp = vec![a, b];
        let mut guard = 0;
        loop {
            guard += 1;
            if guard > segs.len() + 2 {
                break;
            }
            let tip = *lp.last().unwrap();
            let Some(cands) = adj.get(&key(tip)) else {
                break;
            };
            let mut next = None;
            for &(idx, from_a) in cands {
                if used[idx] {
                    continue;
                }
                let (p, q) = segs[idx];
                let cand = if from_a { q } else { p };
                next = Some((idx, cand));
                break;
            }
            let Some((idx, cand)) = next else {
                break;
            };
            used[idx] = true;
            if key(cand) == key(lp[0]) {
                break;
            }
            lp.push(cand);
        }
        if lp.len() >= 3 {
            loops.push(lp);
        }
    }
    loops
}

pub fn bez_from_loops(loops: &[Vec<Pt>]) -> BezPath {
    let mut path = BezPath::new();
    for lp in loops {
        if lp.len() < 3 {
            continue;
        }
        path.move_to(Point::new(lp[0][0], lp[0][1]));
        for p in &lp[1..] {
            path.line_to(Point::new(p[0], p[1]));
        }
        path.close_path();
    }
    path
}

#[allow(dead_code)]
pub fn path_area_hint(path: &BezPath) -> f64 {
    path.area().abs()
}
