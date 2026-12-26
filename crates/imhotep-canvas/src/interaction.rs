use std::collections::{HashMap, HashSet};

use imhotep_core::{Document, NodeType};
use imhotep_layout::ComputedRect;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub offset_x: f64,
    pub offset_y: f64,
    pub zoom: f64,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            offset_x: 40.0,
            offset_y: 40.0,
            zoom: 0.72,
        }
    }
}

impl Camera {
    pub fn world_to_screen(&self, wx: f64, wy: f64) -> (f64, f64) {
        (
            wx * self.zoom + self.offset_x,
            wy * self.zoom + self.offset_y,
        )
    }

    pub fn screen_to_world(&self, sx: f64, sy: f64) -> (f64, f64) {
        (
            (sx - self.offset_x) / self.zoom,
            (sy - self.offset_y) / self.zoom,
        )
    }

    pub fn zoom_around(&mut self, sx: f64, sy: f64, factor: f64) {
        let (wx, wy) = self.screen_to_world(sx, sy);
        self.zoom = (self.zoom * factor).clamp(0.08, 16.0);
        self.offset_x = sx - wx * self.zoom;
        self.offset_y = sy - wy * self.zoom;
    }

    pub fn fit_bounds(&mut self, min_x: f64, min_y: f64, max_x: f64, max_y: f64, vw: f64, vh: f64) {
        let bw = (max_x - min_x).max(100.0);
        let bh = (max_y - min_y).max(100.0);
        let pad = 64.0;
        let zx = ((vw - pad * 2.0) / bw).max(0.1);
        let zy = ((vh - pad * 2.0) / bh).max(0.1);
        self.zoom = zx.min(zy).clamp(0.15, 2.0);
        self.offset_x = (vw - bw * self.zoom) / 2.0 - min_x * self.zoom;
        self.offset_y = (vh - bh * self.zoom) / 2.0 - min_y * self.zoom;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeHandle {
    TopLeft,
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
    Rotate,
}

impl ResizeHandle {
    pub fn handle_positions(r: ComputedRect, zoom: f64) -> [(ResizeHandle, f64, f64); 9] {
        let rot_offset = 24.0 / zoom.max(0.1);
        [
            (ResizeHandle::TopLeft, r.x, r.y),
            (ResizeHandle::Top, r.center_x(), r.y),
            (ResizeHandle::TopRight, r.right(), r.y),
            (ResizeHandle::Right, r.right(), r.center_y()),
            (ResizeHandle::BottomRight, r.right(), r.bottom()),
            (ResizeHandle::Bottom, r.center_x(), r.bottom()),
            (ResizeHandle::BottomLeft, r.x, r.bottom()),
            (ResizeHandle::Left, r.x, r.center_y()),
            (ResizeHandle::Rotate, r.center_x(), r.y - rot_offset),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmartGuide {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub label: Option<f64>,
}

/// Computes snapping deltas and alignment smart guides against sibling/other nodes.
pub fn compute_smart_snap(
    moving_ids: &HashSet<String>,
    candidate: ComputedRect,
    layout: &HashMap<String, ComputedRect>,
    snap_grid: bool,
    zoom: f64,
) -> (f64, f64, Vec<SmartGuide>) {
    let mut dx = 0.0;
    let mut dy = 0.0;
    let mut guides = Vec::new();
    let threshold = (6.0 / zoom.max(0.1)).clamp(2.0, 12.0);

    let mut best_dx = threshold;
    let mut best_dy = threshold;
    let mut snapped_x: Option<(f64, SmartGuide)> = None;
    let mut snapped_y: Option<(f64, SmartGuide)> = None;

    let c_xs = [candidate.x, candidate.center_x(), candidate.right()];
    let c_ys = [candidate.y, candidate.center_y(), candidate.bottom()];

    for (id, other) in layout {
        if moving_ids.contains(id) {
            continue;
        }
        let o_xs = [other.x, other.center_x(), other.right()];
        for &cx in &c_xs {
            for &ox in &o_xs {
                let diff = ox - cx;
                if diff.abs() < best_dx {
                    best_dx = diff.abs();
                    snapped_x = Some((
                        diff,
                        SmartGuide {
                            x1: ox,
                            y1: candidate.y.min(other.y) - 12.0,
                            x2: ox,
                            y2: candidate.bottom().max(other.bottom()) + 12.0,
                            label: None,
                        },
                    ));
                }
            }
        }
        let o_ys = [other.y, other.center_y(), other.bottom()];
        for &cy in &c_ys {
            for &oy in &o_ys {
                let diff = oy - cy;
                if diff.abs() < best_dy {
                    best_dy = diff.abs();
                    snapped_y = Some((
                        diff,
                        SmartGuide {
                            x1: candidate.x.min(other.x) - 12.0,
                            y1: oy,
                            x2: candidate.right().max(other.right()) + 12.0,
                            y2: oy,
                            label: None,
                        },
                    ));
                }
            }
        }
    }

    // Center a layer in the gap between the nearest overlapping neighbours.
    for vertical in [false, true] {
        let axis = |r: &ComputedRect| {
            if vertical {
                (r.y, r.bottom(), r.x, r.right())
            } else {
                (r.x, r.right(), r.y, r.bottom())
            }
        };
        let (lo, hi, a, b) = axis(&candidate);
        let mut left = f64::NEG_INFINITY;
        let mut right = f64::INFINITY;
        for (id, r) in layout {
            if moving_ids.contains(id) {
                continue;
            }
            let (start, end, min, max) = axis(r);
            if max <= a || min >= b {
                continue;
            }
            if end <= lo {
                left = left.max(end)
            }
            if start >= hi {
                right = right.min(start)
            }
        }
        let delta = (left + right - lo - hi) / 2.;
        let gap = lo + delta - left;
        if gap.is_finite() && gap > 0. && delta.abs() < if vertical { best_dy } else { best_dx } {
            let c = (a + b) / 2.;
            let guide = if vertical {
                SmartGuide {
                    x1: c,
                    x2: c,
                    y1: left,
                    y2: right,
                    label: Some(gap),
                }
            } else {
                SmartGuide {
                    x1: left,
                    x2: right,
                    y1: c,
                    y2: c,
                    label: Some(gap),
                }
            };
            if vertical {
                snapped_y = Some((delta, guide))
            } else {
                snapped_x = Some((delta, guide))
            }
        }
    }
    if let Some((sx, g)) = snapped_x {
        dx = sx;
        guides.push(g);
    } else if snap_grid {
        let grid = 8.0;
        dx = (candidate.x / grid).round() * grid - candidate.x;
    }

    if let Some((sy, g)) = snapped_y {
        dy = sy;
        guides.push(g);
    } else if snap_grid {
        let grid = 8.0;
        dy = (candidate.y / grid).round() * grid - candidate.y;
    }

    (dx, dy, guides)
}

/// Hit-tests nodes in reverse paint order (top-most first).
/// When `deep_select` is true (Ctrl/Cmd + click), selects the deepest leaf directly;
/// otherwise prefers top-level frames first or children of already-selected frames.
pub fn hit_test_node(
    doc: &Document,
    layout: &HashMap<String, ComputedRect>,
    active_page: &str,
    wx: f64,
    wy: f64,
    deep_select: bool,
) -> Option<String> {
    let mut hits: Vec<(&imhotep_core::Node, usize)> = Vec::new();
    for (idx, n) in doc.nodes.iter().enumerate() {
        if !n.visible || n.locked {
            continue;
        }
        if n.page_id.as_deref().unwrap_or("page-1") != active_page {
            continue;
        }
        if let Some(r) = layout.get(&n.id) {
            if r.contains(wx, wy) {
                hits.push((n, idx));
            }
        }
    }
    if hits.is_empty() {
        return None;
    }
    if deep_select {
        return hits.last().map(|(n, _)| n.id.clone());
    }
    // Prefer non-root non-frame children or top-most hit
    if let Some((leaf, _)) = hits
        .iter()
        .rev()
        .find(|(n, _)| n.node_type != NodeType::Frame)
    {
        return Some(leaf.id.clone());
    }
    hits.last().map(|(n, _)| n.id.clone())
}

pub fn hit_test_handle(rect: ComputedRect, wx: f64, wy: f64, zoom: f64) -> Option<ResizeHandle> {
    let hit_r = 8.0 / zoom.max(0.1);
    for (h, hx, hy) in ResizeHandle::handle_positions(rect, zoom) {
        if (wx - hx).abs() <= hit_r && (wy - hy).abs() <= hit_r {
            return Some(h);
        }
    }
    None
}

pub fn selection_bounds(
    selected: &HashSet<String>,
    layout: &HashMap<String, ComputedRect>,
) -> Option<ComputedRect> {
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    let mut any = false;
    for id in selected {
        if let Some(r) = layout.get(id) {
            any = true;
            min_x = min_x.min(r.x);
            min_y = min_y.min(r.y);
            max_x = max_x.max(r.right());
            max_y = max_y.max(r.bottom());
        }
    }
    if !any {
        return None;
    }
    Some(ComputedRect {
        x: min_x,
        y: min_y,
        width: (max_x - min_x).max(1.0),
        height: (max_y - min_y).max(1.0),
    })
}
