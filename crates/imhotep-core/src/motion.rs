use crate::model::{format_hex_color, parse_hex_color, Animation, Easing, Keyframe};

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct AnimatedValues {
    pub scale: Option<f64>,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub opacity: Option<f64>,
    pub rotation: Option<f64>,
    pub fill: Option<String>,
    pub stroke: Option<String>,
}

pub fn evaluate_easing(easing: Easing, t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    match easing {
        Easing::Linear => t,
        Easing::EaseIn => t * t * t,
        Easing::EaseOut => 1.0 - (1.0 - t).powi(3),
        Easing::EaseInOut => {
            if t < 0.5 {
                4.0 * t * t * t
            } else {
                1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
            }
        }
        Easing::Spring { stiffness, damping } => {
            let omega = stiffness.max(1.0).sqrt();
            let zeta = (damping.max(0.1)) / (2.0 * omega);
            let time = t * 1.2;
            if zeta < 1.0 {
                let omega_d = omega * (1.0 - zeta * zeta).sqrt();
                1.0 - (-zeta * omega * time).exp()
                    * ((omega_d * time).cos() + (zeta * omega / omega_d) * (omega_d * time).sin())
            } else {
                1.0 - (-omega * time).exp() * (1.0 + omega * time)
            }
        }
        Easing::CubicBezier(x1, y1, x2, y2) => cubic_bezier_y(x1, y1, x2, y2, t),
    }
}

fn cubic_bezier_y(x1: f64, y1: f64, x2: f64, y2: f64, x: f64) -> f64 {
    let mut u = x;
    for _ in 0..8 {
        let bx = sample_bezier(x1, x2, u) - x;
        let dbx = sample_bezier_deriv(x1, x2, u);
        if dbx.abs() < 1e-6 {
            break;
        }
        u = (u - bx / dbx).clamp(0.0, 1.0);
    }
    sample_bezier(y1, y2, u)
}

fn sample_bezier(p1: f64, p2: f64, t: f64) -> f64 {
    let u = 1.0 - t;
    3.0 * u * u * t * p1 + 3.0 * u * t * t * p2 + t * t * t
}

fn sample_bezier_deriv(p1: f64, p2: f64, t: f64) -> f64 {
    let u = 1.0 - t;
    3.0 * u * u * p1 + 6.0 * u * t * (p2 - p1) + 3.0 * t * t * (1.0 - p2)
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn lerp_color(a: &str, b: &str, t: f64) -> Option<String> {
    let (r1, g1, b1, a1) = parse_hex_color(a)?;
    let (r2, g2, b2, a2) = parse_hex_color(b)?;
    let mix = |u: u8, v: u8| lerp(u as f64, v as f64, t).round().clamp(0.0, 255.0) as u8;
    Some(format_hex_color(
        mix(r1, r2),
        mix(g1, g2),
        mix(b1, b2),
        mix(a1, a2),
    ))
}

/// Evaluates an `Animation` at elapsed milliseconds `time_ms`.
pub fn evaluate_animation(anim: &Animation, time_ms: f64) -> AnimatedValues {
    if anim.keyframes.is_empty() || anim.duration <= 0.0 {
        return AnimatedValues::default();
    }
    let raw_t = if anim.loop_anim {
        (time_ms % anim.duration) / anim.duration
    } else {
        (time_ms / anim.duration).clamp(0.0, 1.0)
    };
    let progress = evaluate_easing(anim.easing, raw_t);

    let mut kfs: Vec<&Keyframe> = anim.keyframes.iter().collect();
    kfs.sort_by(|a, b| a.at.total_cmp(&b.at));

    let interp_f64 = |get: fn(&Keyframe) -> Option<f64>| -> Option<f64> {
        let pts: Vec<(f64, f64)> = kfs.iter().filter_map(|k| get(k).map(|v| (k.at, v))).collect();
        if pts.is_empty() {
            return None;
        }
        if progress <= pts[0].0 {
            return Some(pts[0].1);
        }
        for w in pts.windows(2) {
            if progress >= w[0].0 && progress <= w[1].0 {
                let span = (w[1].0 - w[0].0).max(1e-6);
                return Some(lerp(w[0].1, w[1].1, (progress - w[0].0) / span));
            }
        }
        Some(pts.last().unwrap().1)
    };

    let interp_color = |get: fn(&Keyframe) -> Option<&str>| -> Option<String> {
        let pts: Vec<(f64, &str)> = kfs.iter().filter_map(|k| get(k).map(|v| (k.at, v))).collect();
        if pts.is_empty() {
            return None;
        }
        if progress <= pts[0].0 {
            return Some(pts[0].1.to_string());
        }
        for w in pts.windows(2) {
            if progress >= w[0].0 && progress <= w[1].0 {
                let span = (w[1].0 - w[0].0).max(1e-6);
                let local_t = (progress - w[0].0) / span;
                return lerp_color(w[0].1, w[1].1, local_t).or_else(|| Some(w[1].1.to_string()));
            }
        }
        Some(pts.last().unwrap().1.to_string())
    };

    AnimatedValues {
        scale: interp_f64(|k| k.scale),
        x: interp_f64(|k| k.x),
        y: interp_f64(|k| k.y),
        width: interp_f64(|k| k.width),
        height: interp_f64(|k| k.height),
        opacity: interp_f64(|k| k.opacity),
        rotation: interp_f64(|k| k.rotation),
        fill: interp_color(|k| k.fill.as_deref()),
        stroke: interp_color(|k| k.stroke.as_deref()),
    }
}
