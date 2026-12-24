//! Implied volume: stacked cross-sections inferred from the silhouette.

use super::contract::{eyes_fit, AvatarEyes, EYE_H, EYE_W};
use super::geom::{
    bounds_of, contour_field, edge_distance, is_inside, loops_to_path, signed_distance, Bounds, Pt,
};

pub const EYE_BOOST: f64 = 1.45;
pub const EYE_BOOST_PAD: f64 = 3.0;
const MAX_PART_DEPTH: f64 = 30.0;

#[derive(Debug, Clone)]
pub struct VolumeSlice {
    pub axis: SliceAxis,
    pub at: f64,
    pub d: String,
    pub even_odd: bool,
    pub inset: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SliceAxis {
    Z,
    X,
}

#[derive(Debug, Clone, Copy)]
pub struct EyePlane {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub dzdx: f64,
    pub dzdy: f64,
}

#[derive(Debug, Clone)]
pub struct Volume {
    pub polys: Vec<Vec<Pt>>,
    pub bounds: Bounds,
    pub depth: f64,
    pub z_slices: Vec<VolumeSlice>,
    pub x_slices: Vec<VolumeSlice>,
    pub eye_scale: f64,
    pub eye_planes: [EyePlane; 2],
    heights: HeightField,
}

#[derive(Debug, Clone)]
struct HeightField {
    x0: f64,
    y0: f64,
    step: f64,
    nx: usize,
    ny: usize,
    h: Vec<f64>,
}

impl HeightField {
    fn height(&self, x: f64, y: f64) -> f64 {
        let fx = (x - self.x0) / self.step;
        let fy = (y - self.y0) / self.step;
        if fx < 0.0 || fy < 0.0 || fx > (self.nx - 1) as f64 || fy > (self.ny - 1) as f64 {
            return 0.0;
        }
        let i = fx.floor() as usize;
        let j = fy.floor() as usize;
        let i1 = (i + 1).min(self.nx - 1);
        let j1 = (j + 1).min(self.ny - 1);
        let tx = fx - i as f64;
        let ty = fy - j as f64;
        let h00 = self.h[j * self.nx + i];
        let h10 = self.h[j * self.nx + i1];
        let h01 = self.h[j1 * self.nx + i];
        let h11 = self.h[j1 * self.nx + i1];
        let a = h00 + (h10 - h00) * tx;
        let b = h01 + (h11 - h01) * tx;
        a + (b - a) * ty
    }
}

fn part_depth(thickness: f64, b: Bounds, volume: f64) -> f64 {
    let long = b.width().max(b.height());
    let raw = 0.8 * thickness.max((0.4 * long).min(2.4 * thickness));
    raw.clamp(3.0, MAX_PART_DEPTH) * volume
}

fn surface_z(depth: f64, rxy: f64, rz: f64, dist: f64) -> f64 {
    let half = depth / 2.0;
    if rxy <= 0.0 || dist >= rxy {
        return half;
    }
    let k = 1.0 - dist.max(0.0) / rxy;
    half - rz + (1.0 - k * k).max(0.0).sqrt() * rz
}

fn inset_at(depth: f64, rxy: f64, rz: f64, level: f64) -> f64 {
    let half = depth / 2.0;
    if rxy <= 0.0 || rz <= 0.0 || level <= half - rz {
        return 0.0;
    }
    if level >= half {
        return rxy;
    }
    let s = (level - (half - rz)) / rz;
    rxy * (1.0 - (1.0 - s * s).max(0.0).sqrt())
}

fn boosted_eye_scale(polys: &[Vec<Pt>], eyes: &AvatarEyes) -> f64 {
    for k in [EYE_BOOST, 1.38, 1.3, 1.22, 1.15, 1.08] {
        let mut trial = *eyes;
        trial.scale = eyes.scale * k;
        if eyes_fit(polys, &trial, 0.0, 0.0, EYE_BOOST_PAD).is_none() {
            return eyes.scale * k;
        }
    }
    eyes.scale
}

pub fn build_volume(path: &str, eyes: &AvatarEyes, depth_opt: f64) -> Result<Volume, String> {
    let analysis = super::contract::analyze_body(path)?;
    let polys = analysis.polys;
    let bounds = analysis.bounds;
    let volume = (depth_opt / super::contract::DEFAULT_DEPTH)
        .clamp(0.0, super::contract::MAX_DEPTH / super::contract::DEFAULT_DEPTH);
    let step = 0.45;
    let pad = 1.0;
    let x0 = bounds.min_x - pad;
    let y0 = bounds.min_y - pad;
    let nx = ((bounds.width() + 2.0 * pad) / step).ceil() as usize + 1;
    let ny = ((bounds.height() + 2.0 * pad) / step).ceil() as usize + 1;

    let mut sd = vec![0.0; nx * ny];
    let mut max_in = 0.0;
    for j in 0..ny {
        for i in 0..nx {
            let x = x0 + i as f64 * step;
            let y = y0 + j as f64 * step;
            let d = signed_distance(&polys, x, y);
            sd[j * nx + i] = d;
            if d > max_in {
                max_in = d;
            }
        }
    }
    let thickness = (2.0 * max_in).max(1.0);
    let depth = if volume <= 0.0 {
        0.0
    } else {
        part_depth(thickness, bounds, volume)
    };
    let rxy = (thickness / 2.0).min(depth / 2.0) * 0.9;
    let rz = (depth / 2.0) * 0.85;

    let mut heights = vec![0.0; nx * ny];
    for j in 0..ny {
        for i in 0..nx {
            let d = sd[j * nx + i];
            if d > 0.0 {
                heights[j * nx + i] = if depth <= 0.0 {
                    0.0
                } else {
                    surface_z(depth, rxy, rz, d)
                };
            }
        }
    }

    let core_d = loops_to_path(&polys);
    let mut z_slices = vec![VolumeSlice {
        axis: SliceAxis::Z,
        at: 0.0,
        d: if core_d.is_empty() {
            path.to_string()
        } else {
            core_d
        },
        even_odd: false,
        inset: 0.0,
    }];
    let mut x_slices = Vec::new();

    if depth > 0.1 {
        let half = depth / 2.0;
        let mut levels = vec![half - rz];
        let steps = ((rz / 0.9).round() as i32).clamp(3, 8);
        for k in 1..steps {
            let u = (k as f64 / steps as f64) * std::f64::consts::FRAC_PI_2;
            levels.push((half - rz) + rz * u.sin());
        }
        for level in levels {
            if level < 0.05 {
                continue;
            }
            let drop = inset_at(depth, rxy, rz, level);
            let loops = contour_field(&sd, nx, ny, x0, y0, step, drop);
            if loops.is_empty() {
                continue;
            }
            let d = loops_to_path(&loops);
            let mut inset = f64::INFINITY;
            for lp in &loops {
                for (k, p) in lp.iter().enumerate() {
                    if k % 3 == 0 {
                        inset = inset.min(edge_distance(&polys, p[0], p[1]));
                    }
                }
            }
            let slice = VolumeSlice {
                axis: SliceAxis::Z,
                at: level,
                d,
                even_odd: true,
                inset: if inset.is_finite() { inset } else { 0.0 },
            };
            z_slices.push(slice.clone());
            z_slices.push(VolumeSlice {
                at: -level,
                ..slice
            });
        }
        z_slices.sort_by(|a, b| a.at.partial_cmp(&b.at).unwrap_or(std::cmp::Ordering::Equal));

        let every = ((1.4 / step).round() as usize).max(1);
        let mut i = 1;
        while i + 1 < nx {
            if let Some(loops) = column_loops(&heights, &sd, nx, ny, x0, y0, step, i) {
                let d = loops_to_path(&loops);
                if !d.is_empty() {
                    x_slices.push(VolumeSlice {
                        axis: SliceAxis::X,
                        at: x0 + i as f64 * step,
                        d,
                        even_odd: true,
                        inset: 0.0,
                    });
                }
            }
            i += every;
        }
    }

    let field = HeightField {
        x0,
        y0,
        step,
        nx,
        ny,
        h: heights,
    };
    let eye_scale = boosted_eye_scale(&polys, eyes);
    let centers = super::contract::eye_centers(eyes);
    let mut eye_planes = [EyePlane {
        x: 0.0,
        y: 0.0,
        z: 0.0,
        dzdx: 0.0,
        dzdy: 0.0,
    }; 2];
    for (idx, [x, y]) in centers.iter().enumerate() {
        let e = 0.75;
        let z = field.height(*x, *y);
        let dzdx = (field.height(x + e, *y) - field.height(x - e, *y)) / (2.0 * e);
        let dzdy = (field.height(*x, y + e) - field.height(*x, y - e)) / (2.0 * e);
        eye_planes[idx] = EyePlane {
            x: *x,
            y: *y,
            z,
            dzdx,
            dzdy,
        };
    }

    let _ = (EYE_W, EYE_H, is_inside(&polys, eyes.x, eyes.y));

    Ok(Volume {
        polys,
        bounds,
        depth,
        z_slices,
        x_slices,
        eye_scale,
        eye_planes,
        heights: field,
    })
}

impl Volume {
    pub fn height_at(&self, x: f64, y: f64) -> f64 {
        self.heights.height(x, y)
    }
}

fn column_loops(
    heights: &[f64],
    sd: &[f64],
    nx: usize,
    ny: usize,
    _x0: f64,
    y0: f64,
    step: f64,
    col: usize,
) -> Option<Vec<Vec<Pt>>> {
    let mut loops = Vec::new();
    let mut j = 0;
    while j < ny {
        if sd[j * nx + col] <= 0.0 {
            j += 1;
            continue;
        }
        let j0 = j;
        while j < ny && sd[j * nx + col] > 0.0 {
            j += 1;
        }
        let j1 = j - 1;
        let mut right = Vec::new();
        for k in j0..=j1 {
            let h = heights[k * nx + col];
            if h > 0.05 {
                right.push([h, y0 + k as f64 * step]);
            }
        }
        if right.len() < 2 {
            continue;
        }
        let mut lp = right.clone();
        for p in right.iter().rev() {
            lp.push([-p[0], p[1]]);
        }
        loops.push(lp);
    }
    if loops.is_empty() {
        None
    } else {
        Some(loops)
    }
}

#[allow(dead_code)]
fn _bounds_touch(b: Bounds) -> f64 {
    bounds_of(&[]).width() + b.width()
}
