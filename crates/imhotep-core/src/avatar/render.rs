//! Still-frame renderer shared by the native canvas and SVG/PNG export.
//! Cross-sections are projected orthographically and painted back to front,
//! matching the open-bot-avatar still pipeline (flat body color, two eyes).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use super::contract::{
    AvatarMood, AvatarProps, AvatarState, LookAt, DEFAULT_COLOR, DEFAULT_EYE_COLOR, EYE_H, EYE_W,
};
use super::geom::Bounds;
use super::volume::{build_volume, EyePlane, SliceAxis, Volume};

pub const BASE_YAW: f64 = -0.3;
pub const BASE_PITCH: f64 = 0.2;
const HAPPY_HALF: f64 = 0.72;
const HAPPY_BASE: f64 = 0.1;
const HAPPY_PEAK: f64 = 0.42;
const HAPPY_STROKE: f64 = 0.6;
const GAZE_X: f64 = 1.5;
const GAZE_Y: f64 = 1.1;

pub type Matrix = [f64; 6];

#[derive(Debug, Clone)]
pub struct FramePath {
    pub id: String,
    pub d: String,
    pub even_odd: bool,
}

#[derive(Debug, Clone)]
pub enum EyeMark {
    Pill {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        radius: f64,
    },
    Arc {
        d: String,
        stroke_width: f64,
    },
    Path {
        d: String,
    },
}

#[derive(Debug, Clone)]
pub enum FrameShape {
    Slice {
        path: String,
        matrix: Matrix,
    },
    Eye {
        matrix: Matrix,
        mark: EyeMark,
    },
}

#[derive(Debug, Clone)]
pub struct AvatarFrame {
    pub name: String,
    pub color: String,
    pub ink: String,
    pub paths: Vec<FramePath>,
    pub root: Matrix,
    pub shapes: Vec<FrameShape>,
}

#[derive(Clone)]
struct Pose {
    yaw: f64,
    pitch: f64,
    roll: f64,
    lift: f64,
    sx: f64,
    sy: f64,
    gaze_x: f64,
    gaze_y: f64,
    squint_l: f64,
    squint_r: f64,
    arc: f64,
    slit: f64,
    mark: Option<&'static str>,
}

fn still_pose(props: &AvatarProps) -> Pose {
    let mut pose = Pose {
        yaw: BASE_YAW,
        pitch: BASE_PITCH,
        roll: 0.0,
        lift: 0.0,
        sx: 1.0,
        sy: 1.0,
        gaze_x: 0.0,
        gaze_y: 0.0,
        squint_l: 0.0,
        squint_r: 0.0,
        arc: if props.mood == AvatarMood::Happy { 1.0 } else { 0.0 },
        slit: 0.0,
        mark: None,
    };
    match props.state {
        AvatarState::Idle => {}
        AvatarState::Thinking => {
            pose.yaw += 0.12;
            pose.pitch += 0.08;
            pose.roll = -5.0;
            pose.gaze_x = 0.55;
            pose.gaze_y = -0.8;
            pose.squint_l = 0.22;
            pose.squint_r = 0.32;
            pose.mark = Some("dots");
        }
        AvatarState::Working => {
            pose.pitch -= 0.05;
            pose.roll = 3.0;
            pose.gaze_x = 0.15;
            pose.gaze_y = 0.3;
            pose.squint_l = 0.25;
            pose.squint_r = 0.25;
        }
        AvatarState::Waiting => {
            pose.pitch += 0.02;
            pose.roll = 7.0;
            pose.gaze_x = 0.5;
            pose.gaze_y = 0.1;
            pose.slit = 1.0 - pose.arc;
        }
        AvatarState::Blocked => {
            pose.sx = 0.99;
            pose.sy = 1.02;
            pose.mark = Some("bang");
        }
        AvatarState::Done => {
            pose.roll = 0.0;
        }
    }
    if let Some(LookAt { x, y }) = props.look_at {
        let follow = 1.0 - pose.arc;
        pose.gaze_x = pose.gaze_x * (1.0 - follow) + x.clamp(-1.0, 1.0) * follow;
        pose.gaze_y = pose.gaze_y * (1.0 - follow) + y.clamp(-1.0, 1.0) * follow;
    }
    pose
}

struct View {
    cy: f64,
    sy: f64,
    cp: f64,
    sp: f64,
    facing: f64,
}

fn view_basis(yaw: f64, pitch: f64) -> View {
    let cy = yaw.cos();
    let cp = pitch.cos();
    View {
        cy,
        sy: yaw.sin(),
        cp,
        sp: pitch.sin(),
        facing: cy * cp,
    }
}

fn mul(m: Matrix, n: Matrix) -> Matrix {
    [
        m[0] * n[0] + m[2] * n[1],
        m[1] * n[0] + m[3] * n[1],
        m[0] * n[2] + m[2] * n[3],
        m[1] * n[2] + m[3] * n[3],
        m[0] * n[4] + m[2] * n[5] + m[4],
        m[1] * n[4] + m[3] * n[5] + m[5],
    ]
}

fn translate(x: f64, y: f64) -> Matrix {
    [1.0, 0.0, 0.0, 1.0, x, y]
}

fn about(x: f64, y: f64, m: Matrix) -> Matrix {
    mul(translate(x, y), mul(m, translate(-x, -y)))
}

fn plane_matrix(v: &View, z: f64, pivot: [f64; 2]) -> Matrix {
    let [cx, cy] = pivot;
    [
        v.cy,
        v.sy * v.sp,
        0.0,
        v.cp,
        cx - v.cy * cx + v.sy * z,
        cy - v.cp * cy - v.sy * v.sp * cx - v.cy * v.sp * z,
    ]
}

fn side_plane_matrix(v: &View, x0: f64, pivot: [f64; 2]) -> Matrix {
    let [cx, cy] = pivot;
    [
        -v.sy,
        v.cy * v.sp,
        0.0,
        v.cp,
        cx + v.cy * (x0 - cx),
        cy - v.cp * cy + v.sy * v.sp * (x0 - cx),
    ]
}

fn root_matrix(pose: &Pose, b: Bounds) -> Matrix {
    let bx = (b.min_x + b.max_x) / 2.0;
    let by = b.max_y;
    let r = pose.roll.to_radians();
    let rot = [r.cos(), r.sin(), -r.sin(), r.cos(), 0.0, 0.0];
    mul(
        translate(0.0, pose.lift),
        about(bx, by, mul(rot, [pose.sx, 0.0, 0.0, pose.sy, 0.0, 0.0])),
    )
}

fn facing_of(v: &View, x: f64, y: f64, z: f64) -> f64 {
    v.sp * y + v.cp * (-v.sy * x + v.cy * z)
}

fn eye_visible(v: &View, plane: &EyePlane) -> bool {
    facing_of(v, -plane.dzdx, -plane.dzdy, 1.0) > 1e-6
}

fn eye_matrix(v: &View, plane: &EyePlane, pivot: [f64; 2]) -> Matrix {
    let mut m = plane_matrix(v, plane.z - plane.x * plane.dzdx - plane.y * plane.dzdy, pivot);
    m[0] += v.sy * plane.dzdx;
    m[1] -= v.cy * v.sp * plane.dzdx;
    m[2] += v.sy * plane.dzdy;
    m[3] -= v.cy * v.sp * plane.dzdy;
    m
}

fn cache() -> &'static Mutex<HashMap<String, Arc<Volume>>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Arc<Volume>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn volume_for(props: &AvatarProps) -> Result<Arc<Volume>, String> {
    let key = format!(
        "{}|{:.3}|{:.3}|{:.3}|{:.3}|{:.2}",
        props.body_path, props.eyes.x, props.eyes.y, props.eyes.spacing, props.eyes.scale, props.depth
    );
    if let Ok(guard) = cache().lock() {
        if let Some(hit) = guard.get(&key) {
            return Ok(Arc::clone(hit));
        }
    }
    let vol = Arc::new(build_volume(&props.body_path, &props.eyes, props.depth)?);
    if let Ok(mut guard) = cache().lock() {
        if guard.len() > 48 {
            guard.clear();
        }
        guard.insert(key, Arc::clone(&vol));
    }
    Ok(vol)
}

fn fmt(n: f64) -> String {
    let r = (n * 100.0).round() / 100.0;
    if r == 0.0 {
        "0".into()
    } else {
        format!("{r}")
    }
}

fn happy_arc(x: f64, y: f64, w: f64, h: f64) -> String {
    let hw = w * HAPPY_HALF;
    let base = y + h * HAPPY_BASE;
    format!(
        "M{} {}Q{} {} {} {}",
        fmt(x - hw),
        fmt(base),
        fmt(x),
        fmt(y - h * HAPPY_PEAK),
        fmt(x + hw),
        fmt(base)
    )
}

fn slit_path(x: f64, y: f64, w: f64) -> String {
    let length = w * 1.9;
    let thick = w * 0.5;
    let tip = 0.2_f64;
    let (c, s) = (tip.cos(), tip.sin());
    let hw = length / 2.0;
    let hh = thick / 2.0;
    let corners = [
        [-hw, -hh],
        [hw, -hh],
        [hw, hh],
        [-hw, hh],
    ];
    let mut d = String::new();
    for (i, [px, py]) in corners.iter().enumerate() {
        let rx = x + px * c - py * s;
        let ry = y + px * s + py * c;
        if i == 0 {
            d.push_str(&format!("M{} {}", fmt(rx), fmt(ry)));
        } else {
            d.push_str(&format!("L{} {}", fmt(rx), fmt(ry)));
        }
    }
    d.push('Z');
    d
}

fn circle_path(r: f64) -> String {
    format!(
        "M{} 0A{} {} 0 1 1 {} 0A{} {} 0 1 1 {} 0Z",
        fmt(r),
        fmt(r),
        fmt(r),
        fmt(-r),
        fmt(r),
        fmt(r),
        fmt(r)
    )
}

fn capsule_path(w: f64, h: f64) -> String {
    let r = w / 2.0;
    let y = h / 2.0 - r;
    format!(
        "M{} {}A{} {} 0 0 1 {} {}L{} {}A{} {} 0 0 1 {} {}Z",
        fmt(-r),
        fmt(-y),
        fmt(r),
        fmt(r),
        fmt(r),
        fmt(-y),
        fmt(r),
        fmt(y),
        fmt(r),
        fmt(r),
        fmt(-r),
        fmt(y)
    )
}

pub fn avatar_frame(name: &str, props: &AvatarProps) -> Result<AvatarFrame, String> {
    let vol = volume_for(props)?;
    let pose = still_pose(props);
    let view = view_basis(pose.yaw, pose.pitch);
    let root = root_matrix(&pose, vol.bounds);
    let pivot = [
        (vol.bounds.min_x + vol.bounds.max_x) / 2.0,
        (vol.bounds.min_y + vol.bounds.max_y) / 2.0,
    ];
    let color = if props.color.is_empty() {
        DEFAULT_COLOR.to_string()
    } else {
        props.color.clone()
    };
    let ink = if props.eye_color.is_empty() {
        DEFAULT_EYE_COLOR.to_string()
    } else {
        props.eye_color.clone()
    };

    let mut paths = Vec::new();
    let mut shapes = Vec::new();

    if let Some(mark) = pose.mark {
        let unit = vol.bounds.width().min(vol.bounds.height()) * 0.42;
        let cx = pivot[0];
        let cy = pivot[1];
        if mark == "dots" {
            let r = 0.1 * unit;
            let step = 0.31 * unit;
            for i in 0..3 {
                let id = format!("dot-{i}");
                paths.push(FramePath {
                    id: id.clone(),
                    d: circle_path(r),
                    even_odd: false,
                });
                let x = cx + (i as f64 - 1.0) * step;
                shapes.push(FrameShape::Slice {
                    path: id,
                    matrix: [1.0, 0.0, 0.0, 1.0, x, cy],
                });
            }
        } else {
            let bar_w = 0.21 * unit;
            let bar_h = 0.5 * unit;
            let dot = 0.115 * unit;
            let gap = 0.1 * unit;
            let total = bar_h + gap + 2.0 * dot;
            paths.push(FramePath {
                id: "bang-bar".into(),
                d: capsule_path(bar_w, bar_h),
                even_odd: false,
            });
            paths.push(FramePath {
                id: "bang-dot".into(),
                d: circle_path(dot),
                even_odd: false,
            });
            shapes.push(FrameShape::Slice {
                path: "bang-bar".into(),
                matrix: [1.0, 0.0, 0.0, 1.0, cx, cy - total / 2.0 + bar_h / 2.0],
            });
            shapes.push(FrameShape::Slice {
                path: "bang-dot".into(),
                matrix: [1.0, 0.0, 0.0, 1.0, cx, cy + total / 2.0 - dot],
            });
        }
        return Ok(AvatarFrame {
            name: name.to_string(),
            color,
            ink,
            paths,
            root: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            shapes,
        });
    }

    let stack_z = view.cy.abs() >= view.sy.abs();
    let slices = if stack_z {
        &vol.z_slices
    } else {
        &vol.x_slices
    };
    let sweep = (view.sy.hypot(view.cy * view.sp)).max(0.0);
    let inset_scale = view.cy.abs().min(view.cp.abs());
    let mut items: Vec<(f64, FrameShape)> = Vec::new();
    let mut path_ids: HashMap<String, String> = HashMap::new();
    for (j, slice) in slices.iter().enumerate() {
        if slice.axis == SliceAxis::Z
            && slice.inset > 0.0
            && slice.at.abs() * sweep <= slice.inset * inset_scale
        {
            continue;
        }
        let id = if let Some(id) = path_ids.get(&slice.d) {
            id.clone()
        } else {
            let id = format!("s{}", path_ids.len());
            path_ids.insert(slice.d.clone(), id.clone());
            paths.push(FramePath {
                id: id.clone(),
                d: slice.d.clone(),
                even_odd: slice.even_odd,
            });
            id
        };
        let matrix = if slice.axis == SliceAxis::Z {
            plane_matrix(&view, slice.at, pivot)
        } else {
            side_plane_matrix(&view, slice.at, pivot)
        };
        let depth = if stack_z {
            view.facing * slice.at
        } else {
            -view.sy * view.cp * slice.at
        };
        let _ = j;
        items.push((
            depth,
            FrameShape::Slice {
                path: id,
                matrix,
            },
        ));
    }

    let scale = vol.eye_scale;
    let w = EYE_W * scale;
    let h = EYE_H * scale;
    let centers = super::contract::eye_centers(&props.eyes);
    for (idx, [ex, ey]) in centers.iter().enumerate() {
        let plane = &vol.eye_planes[idx];
        if !eye_visible(&view, plane) {
            continue;
        }
        let squint = if idx == 0 { pose.squint_l } else { pose.squint_r };
        let open = (h * (1.0 - squint * 0.4).max(0.09)).max(w * 0.55);
        let dx = pose.gaze_x * GAZE_X * scale;
        let dy = pose.gaze_y * GAZE_Y * scale;
        let mark = if pose.arc >= 1.0 {
            EyeMark::Arc {
                d: happy_arc(ex + dx, ey + dy, w, h),
                stroke_width: w * HAPPY_STROKE,
            }
        } else if pose.slit > 0.5 {
            EyeMark::Path {
                d: slit_path(ex + dx, ey + dy, w),
            }
        } else {
            let shift = (h - open) * 0.18;
            EyeMark::Pill {
                x: ex + dx - w / 2.0,
                y: ey + dy + shift - open / 2.0,
                width: w,
                height: open,
                radius: w.min(open) / 2.0,
            }
        };
        let z = plane.z + dx * plane.dzdx + dy * plane.dzdy;
        let depth = if stack_z {
            view.facing * z + 1e-3
        } else {
            -view.sy * view.cp * (ex + dx) + 1e-3
        };
        items.push((
            depth,
            FrameShape::Eye {
                matrix: eye_matrix(&view, plane, pivot),
                mark,
            },
        ));
    }
    items.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    shapes.extend(items.into_iter().map(|(_, s)| s));

    Ok(AvatarFrame {
        name: name.to_string(),
        color,
        ink,
        paths,
        root,
        shapes,
    })
}

fn mat(m: Matrix) -> String {
    format!(
        "matrix({} {} {} {} {} {})",
        fmt4(m[0]),
        fmt4(m[1]),
        fmt4(m[2]),
        fmt4(m[3]),
        fmt(m[4]),
        fmt(m[5])
    )
}

fn fmt4(n: f64) -> String {
    let r = (n * 10000.0).round() / 10000.0;
    if r == 0.0 {
        "0".into()
    } else {
        format!("{r}")
    }
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn eye_svg(mark: &EyeMark, ink: &str) -> String {
    match mark {
        EyeMark::Path { d } => format!(r#"<path d="{}" fill="{}"/>"#, escape(d), escape(ink)),
        EyeMark::Arc { d, stroke_width } => format!(
            r#"<path d="{}" fill="none" stroke="{}" stroke-width="{}" stroke-linecap="round"/>"#,
            escape(d),
            escape(ink),
            fmt(*stroke_width)
        ),
        EyeMark::Pill {
            x,
            y,
            width,
            height,
            radius,
        } => format!(
            r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="{}"/>"#,
            fmt(*x),
            fmt(*y),
            fmt(*width),
            fmt(*height),
            fmt(*radius),
            escape(ink)
        ),
    }
}

/// Standalone SVG in the 0 0 100 100 viewBox.
pub fn render_avatar_svg(name: &str, props: &AvatarProps, size: Option<f64>) -> Result<String, String> {
    let frame = avatar_frame(name, props)?;
    Ok(frame_to_svg(&frame, size))
}

pub fn frame_to_svg(frame: &AvatarFrame, size: Option<f64>) -> String {
    let mut defs = String::new();
    for p in &frame.paths {
        let rule = if p.even_odd { r#" fill-rule="evenodd""# } else { "" };
        defs.push_str(&format!(
            r#"<path id="{}" d="{}"{}/>"#,
            escape(&p.id),
            escape(&p.d),
            rule
        ));
    }
    let mut body = String::new();
    for shape in &frame.shapes {
        match shape {
            FrameShape::Slice { path, matrix } => {
                body.push_str(&format!(
                    r##"<use href="#{}" transform="{}"/>"##,
                    escape(path),
                    mat(*matrix)
                ));
            }
            FrameShape::Eye { matrix, mark } => {
                body.push_str(&format!(
                    r#"<g transform="{}">{}</g>"#,
                    mat(*matrix),
                    eye_svg(mark, &frame.ink)
                ));
            }
        }
    }
    let dims = size
        .filter(|s| s.is_finite() && *s > 0.0)
        .map(|s| format!(r#" width="{}" height="{}""#, fmt(s), fmt(s)))
        .unwrap_or_default();
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"{dims} overflow="visible"><defs>{defs}</defs><g transform="{}" fill="{}">{body}</g></svg>"#,
        mat(frame.root),
        escape(&frame.color)
    )
}

/// SVG fragment placed in a node box. The 100×100 avatar is scaled into the box.
pub fn avatar_svg_fragment(
    node_id: &str,
    name: &str,
    props: &AvatarProps,
    width: f64,
    height: f64,
) -> String {
    match avatar_frame(name, props) {
        Ok(mut frame) => {
            let prefix = format!("av-{}-", sanitize_id(node_id));
            for path in &mut frame.paths {
                path.id = format!("{prefix}{}", path.id);
            }
            for shape in &mut frame.shapes {
                if let FrameShape::Slice { path, .. } = shape {
                    *path = format!("{prefix}{path}");
                }
            }
            let inner = frame_to_svg(&frame, None);
            let start = inner.find("<defs>").unwrap_or(0);
            let end = inner.rfind("</svg>").unwrap_or(inner.len());
            let body = &inner[start..end];
            format!(
                r#"<g transform="scale({} {})">{body}</g>"#,
                fmt(width / 100.0),
                fmt(height / 100.0)
            )
        }
        Err(_) => format!(
            r##"<rect width="{}" height="{}" fill="#ff6a1a"/>"##,
            fmt(width),
            fmt(height)
        ),
    }
}

fn sanitize_id(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect()
}
