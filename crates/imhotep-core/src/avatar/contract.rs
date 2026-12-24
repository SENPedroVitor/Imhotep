//! open-bot-avatar JSON v1 contract: types, validation, presets, import/export.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::geom::{bounds_of, filled_area, flatten_svg_path, is_inside, Bounds, Pt};

pub const EYE_W: f64 = 4.0;
pub const EYE_H: f64 = 11.0;
pub const BODY_MIN: f64 = 6.0;
pub const BODY_MAX: f64 = 94.0;
const EYE_MARGIN: f64 = 1.2;
pub const DEFAULT_COLOR: &str = "#ff6a1a";
pub const DEFAULT_EYE_COLOR: &str = "#151515";
pub const DEFAULT_DEPTH: f64 = 6.0;
pub const MAX_DEPTH: f64 = 14.0;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AvatarEyes {
    pub x: f64,
    pub y: f64,
    pub spacing: f64,
    pub scale: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AvatarBody {
    pub path: String,
}

/// Geometry-only definition, identical to the open-bot-avatar v1 JSON.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AvatarDefinition {
    pub version: u32,
    pub id: String,
    pub name: String,
    pub body: AvatarBody,
    pub eyes: AvatarEyes,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum AvatarState {
    #[default]
    Idle,
    Thinking,
    Working,
    Waiting,
    Blocked,
    Done,
}

impl AvatarState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Thinking => "thinking",
            Self::Working => "working",
            Self::Waiting => "waiting",
            Self::Blocked => "blocked",
            Self::Done => "done",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "idle" => Some(Self::Idle),
            "thinking" => Some(Self::Thinking),
            "working" => Some(Self::Working),
            "waiting" => Some(Self::Waiting),
            "blocked" => Some(Self::Blocked),
            "done" => Some(Self::Done),
            _ => None,
        }
    }

    pub fn cycle(self) -> Self {
        match self {
            Self::Idle => Self::Thinking,
            Self::Thinking => Self::Working,
            Self::Working => Self::Waiting,
            Self::Waiting => Self::Blocked,
            Self::Blocked => Self::Done,
            Self::Done => Self::Idle,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum AvatarMood {
    #[default]
    Neutral,
    Happy,
}

impl AvatarMood {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Neutral => "neutral",
            Self::Happy => "happy",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "neutral" => Some(Self::Neutral),
            "happy" => Some(Self::Happy),
            _ => None,
        }
    }

    pub fn cycle(self) -> Self {
        match self {
            Self::Neutral => Self::Happy,
            Self::Happy => Self::Neutral,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct LookAt {
    pub x: f64,
    pub y: f64,
}

/// Runtime pose stored on an Imhotep avatar node. The definition fields stay
/// compatible with open-bot-avatar v1; color, depth, state and mood are runtime.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AvatarProps {
    pub definition_id: String,
    pub body_path: String,
    pub eyes: AvatarEyes,
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default = "default_eye_color")]
    pub eye_color: String,
    #[serde(default = "default_depth")]
    pub depth: f64,
    #[serde(default)]
    pub state: AvatarState,
    #[serde(default)]
    pub mood: AvatarMood,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look_at: Option<LookAt>,
}

fn default_color() -> String {
    DEFAULT_COLOR.into()
}
fn default_eye_color() -> String {
    DEFAULT_EYE_COLOR.into()
}
fn default_depth() -> f64 {
    DEFAULT_DEPTH
}

impl AvatarProps {
    pub fn from_definition(def: &AvatarDefinition) -> Self {
        Self {
            definition_id: def.id.clone(),
            body_path: def.body.path.clone(),
            eyes: def.eyes,
            color: DEFAULT_COLOR.into(),
            eye_color: DEFAULT_EYE_COLOR.into(),
            depth: DEFAULT_DEPTH,
            state: AvatarState::Idle,
            mood: AvatarMood::Neutral,
            look_at: None,
        }
    }

    pub fn definition(&self, name: &str) -> AvatarDefinition {
        AvatarDefinition {
            version: 1,
            id: self.definition_id.clone(),
            name: name.to_string(),
            body: AvatarBody {
                path: self.body_path.clone(),
            },
            eyes: self.eyes,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BodyAnalysis {
    pub polys: Vec<Vec<Pt>>,
    pub bounds: Bounds,
    pub area: f64,
}

pub fn analyze_body(path: &str) -> Result<BodyAnalysis, String> {
    let polys = flatten_svg_path(path)?;
    if polys.is_empty() {
        return Err("body.path has no closed outline".into());
    }
    let bounds = bounds_of(&polys);
    let area = filled_area(&polys, bounds);
    Ok(BodyAnalysis {
        polys,
        bounds,
        area,
    })
}

fn is_slug(id: &str) -> bool {
    let b = id.as_bytes();
    if b.is_empty() || b.len() > 40 {
        return false;
    }
    let ok = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-';
    if !b.iter().copied().all(ok) {
        return false;
    }
    let first = b[0];
    let last = b[b.len() - 1];
    (first.is_ascii_lowercase() || first.is_ascii_digit())
        && (last.is_ascii_lowercase() || last.is_ascii_digit())
}

fn finite(v: &Value) -> Option<f64> {
    v.as_f64().filter(|n| n.is_finite())
}

fn eye_outline(cx: f64, cy: f64, scale: f64, margin: f64) -> Vec<Pt> {
    let hw = (EYE_W * scale) / 2.0 + margin;
    let hh = (EYE_H * scale) / 2.0 + margin;
    let straight = hh - hw;
    let mut pts = Vec::new();
    for k in 0..16 {
        let a = (k as f64 / 16.0) * std::f64::consts::TAU;
        let x = a.cos() * hw;
        let y = a.sin() * hw + a.sin().signum() * straight.max(0.0);
        pts.push([cx + x, cy + y]);
    }
    for f in [-0.5, 0.0, 0.5] {
        pts.push([cx - hw, cy + f * straight]);
        pts.push([cx + hw, cy + f * straight]);
    }
    pts.push([cx, cy]);
    pts
}

pub fn eye_centers(eyes: &AvatarEyes) -> [[f64; 2]; 2] {
    [
        [eyes.x - eyes.spacing / 2.0, eyes.y],
        [eyes.x + eyes.spacing / 2.0, eyes.y],
    ]
}

pub fn eyes_fit(polys: &[Vec<Pt>], eyes: &AvatarEyes, dx: f64, dy: f64, margin: f64) -> Option<Pt> {
    for [cx, cy] in eye_centers(eyes) {
        for [x, y] in eye_outline(cx + dx, cy + dy, eyes.scale, margin) {
            if !is_inside(polys, x, y) {
                return Some([x, y]);
            }
        }
    }
    None
}

/// Validate an open-bot-avatar v1 JSON value. Unknown fields are rejected.
pub fn validate_avatar(input: &Value) -> Result<AvatarDefinition, Vec<String>> {
    let mut errors = Vec::new();
    let Some(obj) = input.as_object() else {
        return Err(vec!["definition must be a JSON object".into()]);
    };
    const TOP: &[&str] = &["version", "id", "name", "body", "eyes"];
    for k in obj.keys() {
        if !TOP.contains(&k.as_str()) {
            errors.push(format!(
                "unknown field \"{k}\" (allowed: version, id, name, body, eyes)"
            ));
        }
    }
    if obj.get("version").and_then(Value::as_u64) != Some(1)
        && obj.get("version").and_then(Value::as_i64) != Some(1)
    {
        errors.push("version must be 1".into());
    }
    let id = obj.get("id").and_then(Value::as_str).unwrap_or("");
    if !is_slug(id) {
        errors.push("id must be a lowercase slug of 1-40 chars [a-z0-9-]".into());
    }
    let name = obj
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if name.is_empty()
        || name.len() > 40
        || name.chars().any(|c| c.is_control() || c == '<' || c == '>')
    {
        errors.push("name must be 1-40 printable characters without < or >".into());
    }

    let mut path = None;
    match obj.get("body") {
        Some(Value::Object(body)) => {
            for k in body.keys() {
                if k != "path" {
                    errors.push(format!("unknown field \"body.{k}\" (only \"path\" is allowed)"));
                }
            }
            match body.get("path").and_then(Value::as_str) {
                Some(p) => path = Some(p.to_string()),
                None => errors.push("body.path must be a string".into()),
            }
        }
        _ => errors.push("body must be an object { \"path\": \"...\" }".into()),
    }

    let mut eyes = None;
    match obj.get("eyes") {
        Some(Value::Object(e)) => {
            const KEYS: &[&str] = &["x", "y", "spacing", "scale"];
            for k in e.keys() {
                if !KEYS.contains(&k.as_str()) {
                    errors.push(format!(
                        "unknown field \"eyes.{k}\" (allowed: x, y, spacing, scale)"
                    ));
                }
            }
            let nums: Vec<Option<f64>> = KEYS.iter().map(|k| e.get(*k).and_then(finite)).collect();
            if nums.iter().any(|n| n.is_none()) {
                errors.push("eyes.x, eyes.y, eyes.spacing, eyes.scale must be finite numbers".into());
            } else {
                let parsed = AvatarEyes {
                    x: nums[0].unwrap(),
                    y: nums[1].unwrap(),
                    spacing: nums[2].unwrap(),
                    scale: nums[3].unwrap(),
                };
                if !(0.6..=1.8).contains(&parsed.scale) {
                    errors.push(format!(
                        "eyes.scale {} out of range 0.6..1.8",
                        parsed.scale
                    ));
                }
                let min_spacing = EYE_W * parsed.scale * 1.75;
                if parsed.spacing < min_spacing || parsed.spacing > 40.0 {
                    errors.push(format!(
                        "eyes.spacing {} out of range {:.1}..40 for scale {}",
                        parsed.spacing, min_spacing, parsed.scale
                    ));
                }
                eyes = Some(parsed);
            }
        }
        _ => errors.push("eyes must be an object { x, y, spacing, scale }".into()),
    }

    let mut body = None;
    if let Some(p) = path.as_deref() {
        if p.len() > 6000 {
            errors.push("body.path: path longer than 6000 characters".into());
        } else if p.chars().any(|c| {
            !(c.is_ascii_alphanumeric()
                || matches!(c, '.' | ',' | '+' | '-' | ' ' | '\t' | '\n' | '\r'))
                && !matches!(
                    c,
                    'M' | 'm'
                        | 'L'
                        | 'l'
                        | 'H'
                        | 'h'
                        | 'V'
                        | 'v'
                        | 'C'
                        | 'c'
                        | 'S'
                        | 's'
                        | 'Q'
                        | 'q'
                        | 'T'
                        | 't'
                        | 'A'
                        | 'a'
                        | 'Z'
                        | 'z'
                )
        }) {
            errors.push("body.path: unsupported character".into());
        } else {
            match analyze_body(p) {
                Ok(b) => body = Some(b),
                Err(e) => errors.push(format!("body.path: {e}")),
            }
        }
    }

    if let Some(body) = &body {
        let b = body.bounds;
        let mut out = Vec::new();
        if b.min_x < BODY_MIN {
            out.push(format!("left edge x={:.1}", b.min_x));
        }
        if b.min_y < BODY_MIN {
            out.push(format!("top edge y={:.1}", b.min_y));
        }
        if b.max_x > BODY_MAX {
            out.push(format!("right edge x={:.1}", b.max_x));
        }
        if b.max_y > BODY_MAX {
            out.push(format!("bottom edge y={:.1}", b.max_y));
        }
        if !out.is_empty() {
            errors.push(format!(
                "body.path leaves the safe area ({}); keep geometry within 8..92",
                out.join(", ")
            ));
        }
        let w = b.width();
        let h = b.height();
        if w.max(h) < 40.0 || w.min(h) < 14.0 {
            errors.push(format!(
                "body is too small ({w:.1}x{h:.1}); use at least 40 units on the long side and 14 on the short side"
            ));
        }
        if body.area < 600.0 {
            errors.push(format!(
                "body fill area {:.0} is too thin to carry eyes; must be at least 600 units²",
                body.area
            ));
        }
        if let Some(eyes) = eyes {
            if let Some(miss) = eyes_fit(&body.polys, &eyes, 0.0, 0.0, EYE_MARGIN) {
                errors.push(format!(
                    "eyes must sit inside the body with {EYE_MARGIN} units margin; point ({:.1}, {:.1}) is outside or in a hole",
                    miss[0], miss[1]
                ));
            }
        }
    }

    if !errors.is_empty() {
        return Err(errors);
    }
    Ok(AvatarDefinition {
        version: 1,
        id: id.to_string(),
        name,
        body: AvatarBody {
            path: path.unwrap_or_default(),
        },
        eyes: eyes.unwrap(),
    })
}

pub fn validate_avatar_json(text: &str) -> Result<AvatarDefinition, Vec<String>> {
    match serde_json::from_str::<Value>(text) {
        Ok(v) => validate_avatar(&v),
        Err(e) => Err(vec![format!("invalid JSON: {e}")]),
    }
}

pub fn export_avatar_json(def: &AvatarDefinition) -> String {
    serde_json::to_string_pretty(def).unwrap_or_else(|_| "{}".into())
}

pub fn is_avatar_color(color: &str) -> bool {
    let h = color.strip_prefix('#').unwrap_or("");
    (h.len() == 3 || h.len() == 6) && h.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn validate_avatar_props(props: &AvatarProps, name: &str) -> Result<(), String> {
    let def = props.definition(name);
    let value = serde_json::to_value(&def).map_err(|e| e.to_string())?;
    validate_avatar(&value).map_err(|e| e.join("; "))?;
    if !is_avatar_color(&props.color) {
        return Err("avatar color must be #rgb or #rrggbb".into());
    }
    if !is_avatar_color(&props.eye_color) {
        return Err("avatar eyeColor must be #rgb or #rrggbb".into());
    }
    if !props.depth.is_finite() || !(0.0..=MAX_DEPTH).contains(&props.depth) {
        return Err("avatar depth must be between 0 and 14".into());
    }
    if let Some(look) = props.look_at {
        if !look.x.is_finite()
            || !look.y.is_finite()
            || !(-1.0..=1.0).contains(&look.x)
            || !(-1.0..=1.0).contains(&look.y)
        {
            return Err("avatar lookAt must be within -1..1".into());
        }
    }
    Ok(())
}

/// Lightweight starter presets, including the contract's box example.
pub fn avatar_presets() -> Vec<AvatarDefinition> {
    vec![
        AvatarDefinition {
            version: 1,
            id: "box".into(),
            name: "Box".into(),
            body: AvatarBody {
                path: "M20 20 H80 V80 H20 Z".into(),
            },
            eyes: AvatarEyes {
                x: 50.0,
                y: 46.0,
                spacing: 15.0,
                scale: 1.0,
            },
        },
        AvatarDefinition {
            version: 1,
            id: "egg".into(),
            name: "Egg".into(),
            body: AvatarBody {
                path: "M50 10C66 10 82 34 82 58C82 76 68 88 50 88C32 88 18 76 18 58C18 34 34 10 50 10Z"
                    .into(),
            },
            eyes: AvatarEyes {
                x: 50.0,
                y: 54.0,
                spacing: 17.0,
                scale: 1.2,
            },
        },
        AvatarDefinition {
            version: 1,
            id: "cloud".into(),
            name: "Cloud".into(),
            body: AvatarBody {
                path: "M24 76C14 76 9 69 9 61C9 52 15 46 23 45.5C25 33 36 24 49 24C61 24 70 31 73 41C83 41 91 49 91 59C91 69 83 76 74 76Z".into(),
            },
            eyes: AvatarEyes {
                x: 50.0,
                y: 54.0,
                spacing: 17.0,
                scale: 1.15,
            },
        },
        AvatarDefinition {
            version: 1,
            id: "chat".into(),
            name: "Chat".into(),
            body: AvatarBody {
                path: "M28 14H72C82 14 90 22 90 32V54C90 64 82 72 72 72H42L25 86C23.5 87.3 21.5 86 22.3 84L27 71.5C17 70 10 63 10 54V32C10 22 18 14 28 14Z".into(),
            },
            eyes: AvatarEyes {
                x: 50.0,
                y: 42.0,
                spacing: 18.0,
                scale: 1.25,
            },
        },
    ]
}

pub fn preset_by_id(id: &str) -> Option<AvatarDefinition> {
    avatar_presets().into_iter().find(|p| p.id == id)
}

pub fn slug_from_name(name: &str) -> String {
    let mut s: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    while s.contains("--") {
        s = s.replace("--", "-");
    }
    s = s.trim_matches('-').chars().take(40).collect();
    if s.is_empty() || !is_slug(&s) {
        "mascot".into()
    } else {
        s
    }
}
