use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::new_id;

/// Document schema v1 compatible with existing Imhotep SQLite/JSON documents,
/// extended with Figma-grade styling, variable modes, prototypes, motion and studio metadata.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub schema_version: u32,
    pub name: String,
    #[serde(default)]
    pub pages: Vec<Page>,
    #[serde(default)]
    pub nodes: Vec<Node>,
    #[serde(default)]
    pub tokens: Vec<Token>,
    #[serde(default)]
    pub interactions: Vec<Interaction>,
    #[serde(default)]
    pub animations: Vec<Animation>,
    #[serde(default)]
    pub flows: Vec<Flow>,
    #[serde(default)]
    pub fonts: Vec<FontAsset>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub studio: Option<StudioMeta>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variable_modes: Vec<VariableMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_mode: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub prototype_variables: BTreeMap<String, Value>,
}

impl Document {
    pub fn blank(name: impl Into<String>) -> Self {
        let page_id = "page-1".to_string();
        let mut frame = Node::new_frame("Desktop", 0.0, 0.0, 960.0, 640.0);
        frame.page_id = Some(page_id.clone());
        frame.fill = Some("#FAFAFC".to_string());
        frame.radius = Some(8.0);
        Self {
            schema_version: 1,
            name: name.into(),
            pages: vec![Page {
                id: page_id,
                name: "Página 1".to_string(),
            }],
            nodes: vec![frame],
            tokens: Vec::new(),
            interactions: Vec::new(),
            animations: Vec::new(),
            flows: Vec::new(),
            fonts: Vec::new(),
            studio: None,
            variable_modes: Vec::new(),
            active_mode: None,
            prototype_variables: BTreeMap::new(),
        }
    }

    pub fn sample_studio() -> Self {
        let mut doc = Self::blank("Estúdio Imhotep");
        doc.nodes.clear();
        let page_id = "page-1".to_string();
        doc.tokens = vec![
            Token {
                id: "brand".into(),
                name: "Marca".into(),
                token_type: TokenType::Color,
                value: Value::String("#565BFF".into()),
                modes: BTreeMap::from([
                    ("light".into(), Value::String("#565BFF".into())),
                    ("dark".into(), Value::String("#7C82FF".into())),
                ]),
            },
            Token {
                id: "surface".into(),
                name: "Superfície".into(),
                token_type: TokenType::Color,
                value: Value::String("#FFFFFF".into()),
                modes: BTreeMap::from([
                    ("light".into(), Value::String("#FFFFFF".into())),
                    ("dark".into(), Value::String("#1E1F26".into())),
                ]),
            },
            Token {
                id: "ink".into(),
                name: "Texto".into(),
                token_type: TokenType::Color,
                value: Value::String("#181920".into()),
                modes: BTreeMap::from([
                    ("light".into(), Value::String("#181920".into())),
                    ("dark".into(), Value::String("#F3F4F8".into())),
                ]),
            },
            Token {
                id: "space".into(),
                name: "Espaçamento".into(),
                token_type: TokenType::Number,
                value: Value::from(16),
                modes: BTreeMap::new(),
            },
            Token {
                id: "title".into(),
                name: "Título".into(),
                token_type: TokenType::Number,
                value: Value::from(28),
                modes: BTreeMap::new(),
            },
        ];

        // Screen 1: Welcome / Login
        let mut login = Node::new_frame("Login", 60.0, 60.0, 390.0, 680.0);
        login.id = "frame-login".into();
        login.page_id = Some(page_id.clone());
        login.fill = Some("#FFFFFF".into());
        login.radius = Some(20.0);
        login.stroke = Some("#E4E6F0".into());
        login.stroke_width = Some(1.0);
        login.layout = Some(LayoutMode::Vertical);
        login.padding = Some(28.0);
        login.gap = Some(18.0);
        login.clip = Some(true);
        login.effects = vec![Effect::DropShadow {
            x: 0.0,
            y: 16.0,
            blur: 36.0,
            spread: 0.0,
            color: "#0F172A1F".into(),
            visible: true,
        }];
        login.token_bindings.insert("fill".into(), "surface".into());

        let mut badge = Node::new_rect("Logo Badge", 0.0, 0.0, 52.0, 52.0);
        badge.id = "node-badge".into();
        badge.parent_id = Some(login.id.clone());
        badge.page_id = Some(page_id.clone());
        badge.radius = Some(14.0);
        badge.fill = Some("#565BFF".into());
        badge.fills = vec![Paint::LinearGradient {
            angle: 135.0,
            stops: vec![
                GradientStop {
                    offset: 0.0,
                    color: "#565BFF".into(),
                },
                GradientStop {
                    offset: 1.0,
                    color: "#8B5CF6".into(),
                },
            ],
            opacity: 1.0,
            visible: true,
        }];

        let mut heading = Node::new_text("Título", 0.0, 0.0, 334.0, 40.0, "Bem-vindo ao Imhotep");
        heading.id = "node-heading".into();
        heading.parent_id = Some(login.id.clone());
        heading.page_id = Some(page_id.clone());
        heading.font_size = Some(26.0);
        heading.font_weight = Some(700);
        heading.fill = Some("#181920".into());
        heading.token_bindings.insert("fill".into(), "ink".into());

        let mut subtitle = Node::new_text(
            "Subtítulo",
            0.0,
            0.0,
            334.0,
            44.0,
            "Design vetorial nativo em Rust com GPU Vello, Auto Layout e agentes MCP.",
        );
        subtitle.id = "node-subtitle".into();
        subtitle.parent_id = Some(login.id.clone());
        subtitle.page_id = Some(page_id.clone());
        subtitle.font_size = Some(14.0);
        subtitle.fill = Some("#64748B".into());

        let mut input = Node::new_frame("Campo E-mail", 0.0, 0.0, 334.0, 48.0);
        input.id = "node-input".into();
        input.parent_id = Some(login.id.clone());
        input.page_id = Some(page_id.clone());
        input.fill = Some("#F8FAFC".into());
        input.stroke = Some("#CBD5E1".into());
        input.stroke_width = Some(1.0);
        input.radius = Some(10.0);
        input.layout = Some(LayoutMode::Horizontal);
        input.padding = Some(14.0);

        let mut input_text =
            Node::new_text("Placeholder", 0.0, 0.0, 260.0, 20.0, "pedro@imhotep.dev");
        input_text.id = "node-input-text".into();
        input_text.parent_id = Some(input.id.clone());
        input_text.page_id = Some(page_id.clone());
        input_text.font_size = Some(14.0);
        input_text.fill = Some("#64748B".into());

        let mut btn = Node::new_frame("Botão Entrar", 0.0, 0.0, 334.0, 50.0);
        btn.id = "node-btn".into();
        btn.parent_id = Some(login.id.clone());
        btn.page_id = Some(page_id.clone());
        btn.fill = Some("#565BFF".into());
        btn.radius = Some(12.0);
        btn.component_main = Some(true);
        btn.semantic_tag = Some("button".into());
        btn.layout = Some(LayoutMode::Horizontal);
        btn.padding = Some(14.0);
        btn.token_bindings.insert("fill".into(), "brand".into());

        let mut btn_label =
            Node::new_text("Label Entrar", 0.0, 0.0, 306.0, 22.0, "Entrar no Estúdio");
        btn_label.id = "node-btn-label".into();
        btn_label.parent_id = Some(btn.id.clone());
        btn_label.page_id = Some(page_id.clone());
        btn_label.font_size = Some(15.0);
        btn_label.font_weight = Some(600);
        btn_label.fill = Some("#FFFFFF".into());

        // Screen 2: Dashboard
        let mut dash = Node::new_frame("Dashboard", 540.0, 60.0, 520.0, 680.0);
        dash.id = "frame-dashboard".into();
        dash.page_id = Some(page_id.clone());
        dash.fill = Some("#FFFFFF".into());
        dash.radius = Some(20.0);
        dash.stroke = Some("#E4E6F0".into());
        dash.stroke_width = Some(1.0);
        dash.layout = Some(LayoutMode::Vertical);
        dash.padding = Some(28.0);
        dash.gap = Some(16.0);
        dash.clip = Some(true);
        dash.effects = vec![Effect::DropShadow {
            x: 0.0,
            y: 16.0,
            blur: 36.0,
            spread: 0.0,
            color: "#0F172A1F".into(),
            visible: true,
        }];
        dash.token_bindings.insert("fill".into(), "surface".into());

        let mut dash_title = Node::new_text(
            "Título Dashboard",
            0.0,
            0.0,
            464.0,
            36.0,
            "Workspace Nativo",
        );
        dash_title.id = "node-dash-title".into();
        dash_title.parent_id = Some(dash.id.clone());
        dash_title.page_id = Some(page_id.clone());
        dash_title.font_size = Some(24.0);
        dash_title.font_weight = Some(700);
        dash_title.fill = Some("#181920".into());
        dash_title
            .token_bindings
            .insert("fill".into(), "ink".into());

        let mut grid = Node::new_frame("Cards Grid", 0.0, 0.0, 464.0, 220.0);
        grid.id = "node-grid".into();
        grid.parent_id = Some(dash.id.clone());
        grid.page_id = Some(page_id.clone());
        grid.fill = Some("none".into());
        grid.layout = Some(LayoutMode::Grid);
        grid.columns = Some(2);
        grid.gap = Some(14.0);

        let mut card1 = Node::new_rect("Card GPU", 0.0, 0.0, 225.0, 140.0);
        card1.id = "node-card-1".into();
        card1.parent_id = Some(grid.id.clone());
        card1.page_id = Some(page_id.clone());
        card1.fill = Some("#EEF2FF".into());
        card1.radius = Some(14.0);
        card1.stroke = Some("#C7D2FE".into());
        card1.stroke_width = Some(1.0);

        let mut card2 = Node::new_rect("Card MCP", 0.0, 0.0, 225.0, 140.0);
        card2.id = "node-card-2".into();
        card2.parent_id = Some(grid.id.clone());
        card2.page_id = Some(page_id.clone());
        card2.fill = Some("#F0FDF4".into());
        card2.radius = Some(14.0);
        card2.stroke = Some("#BBF7D0".into());
        card2.stroke_width = Some(1.0);

        let mut star = Node::new_star("Estrela Vetorial", 0.0, 0.0, 96.0, 96.0, 5, 0.45);
        star.id = "node-star".into();
        star.parent_id = Some(dash.id.clone());
        star.page_id = Some(page_id.clone());
        star.fill = Some("#F59E0B".into());

        doc.nodes = vec![
            login, badge, heading, subtitle, input, input_text, btn, btn_label, dash, dash_title,
            grid, card1, card2, star,
        ];
        doc.flows = vec![Flow {
            id: "flow-main".into(),
            name: "Onboarding".into(),
            start_frame_id: "frame-login".into(),
        }];
        doc.interactions = vec![Interaction {
            id: "int-login".into(),
            source_id: "node-btn".into(),
            trigger: TriggerType::Click,
            action: ActionType::Navigate,
            target_id: Some("frame-dashboard".into()),
            animation_id: None,
            transition: Some(TransitionType::SlideLeft),
            key: None,
            delay: None,
            condition: None,
            set_variable: None,
            target_variant: None,
        }];
        doc.animations = vec![Animation {
            id: "anim-badge".into(),
            name: "Entrada Logo".into(),
            node_id: "node-badge".into(),
            duration: 600.0,
            easing: Easing::EaseOut,
            loop_anim: false,
            keyframes: vec![
                Keyframe {
                    scale: None,
                    at: 0.0,
                    x: None,
                    y: Some(-12.0),
                    width: None,
                    height: None,
                    opacity: Some(0.0),
                    rotation: Some(-12.0),
                    fill: None,
                    stroke: None,
                },
                Keyframe {
                    scale: None,
                    at: 1.0,
                    x: None,
                    y: Some(0.0),
                    width: None,
                    height: None,
                    opacity: Some(1.0),
                    rotation: Some(0.0),
                    fill: None,
                    stroke: None,
                },
            ],
        }];
        doc.studio = Some(StudioMeta {
            themes: vec![
                ThemeDef {
                    id: "light".into(),
                    values: BTreeMap::from([
                        ("brand".into(), Value::String("#565BFF".into())),
                        ("surface".into(), Value::String("#FFFFFF".into())),
                        ("ink".into(), Value::String("#181920".into())),
                    ]),
                },
                ThemeDef {
                    id: "dark".into(),
                    values: BTreeMap::from([
                        ("brand".into(), Value::String("#7C82FF".into())),
                        ("surface".into(), Value::String("#161822".into())),
                        ("ink".into(), Value::String("#F3F4F8".into())),
                    ]),
                },
            ],
            ..Default::default()
        });
        doc
    }

    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn node_mut(&mut self, id: &str) -> Option<&mut Node> {
        self.nodes.iter_mut().find(|n| n.id == id)
    }

    pub fn children_of(&self, parent_id: &str) -> Vec<&Node> {
        self.nodes
            .iter()
            .filter(|n| n.parent_id.as_deref() == Some(parent_id))
            .collect()
    }

    pub fn resolve_color(&self, node: &Node, prop: &str) -> Option<String> {
        if let Some(token_id) = node.token_bindings.get(prop) {
            if let Some(val) = self.resolve_token_value(token_id) {
                if let Some(s) = val.as_str() {
                    return Some(s.to_string());
                }
            }
        }
        match prop {
            "fill" => node.fill.clone(),
            "stroke" => node.stroke.clone(),
            _ => None,
        }
    }

    pub fn resolve_number(&self, node: &Node, prop: &str) -> Option<f64> {
        if let Some(token_id) = node.token_bindings.get(prop) {
            if let Some(val) = self.resolve_token_value(token_id) {
                if let Some(n) = val.as_f64() {
                    return Some(n);
                }
            }
        }
        match prop {
            "fontSize" => node.font_size,
            "gap" => node.gap,
            "padding" => node.padding,
            "radius" => node.radius,
            "strokeWidth" => node.stroke_width,
            _ => None,
        }
    }

    pub fn resolve_token_value(&self, token_id: &str) -> Option<&Value> {
        let token = self.tokens.iter().find(|t| t.id == token_id)?;
        if let Some(mode) = &self.active_mode {
            if let Some(v) = token.modes.get(mode) {
                return Some(v);
            }
        }
        Some(&token.value)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum NodeType {
    Frame,
    Rectangle,
    Ellipse,
    Text,
    Icon,
    Path,
    Image,
    Line,
    Polygon,
    Star,
    Arrow,
    Avatar,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LayoutMode {
    None,
    Horizontal,
    Vertical,
    Grid,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum HorizontalConstraint {
    Left,
    Right,
    Center,
    Stretch,
    Scale,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum VerticalConstraint {
    Top,
    Bottom,
    Center,
    Stretch,
    Scale,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Constraints {
    pub horizontal: HorizontalConstraint,
    pub vertical: VerticalConstraint,
}

impl Default for Constraints {
    fn default() -> Self {
        Self {
            horizontal: HorizontalConstraint::Left,
            vertical: VerticalConstraint::Top,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum BlendMode {
    #[default]
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GradientStop {
    pub offset: f64,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Paint {
    MeshGradient {
        columns: usize,
        colors: Vec<String>,
        #[serde(default = "default_one")]
        opacity: f64,
        #[serde(default = "default_true")]
        visible: bool,
    },
    Solid {
        color: String,
        #[serde(default = "default_one")]
        opacity: f64,
        #[serde(default = "default_true")]
        visible: bool,
    },
    LinearGradient {
        #[serde(default)]
        angle: f64,
        stops: Vec<GradientStop>,
        #[serde(default = "default_one")]
        opacity: f64,
        #[serde(default = "default_true")]
        visible: bool,
    },
    RadialGradient {
        #[serde(default = "default_half")]
        cx: f64,
        #[serde(default = "default_half")]
        cy: f64,
        #[serde(default = "default_half")]
        r: f64,
        stops: Vec<GradientStop>,
        #[serde(default = "default_one")]
        opacity: f64,
        #[serde(default = "default_true")]
        visible: bool,
    },
    AngularGradient {
        #[serde(default = "default_half")]
        cx: f64,
        #[serde(default = "default_half")]
        cy: f64,
        stops: Vec<GradientStop>,
        #[serde(default = "default_one")]
        opacity: f64,
        #[serde(default = "default_true")]
        visible: bool,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StrokeStyle {
    pub paint: Paint,
    pub width: f64,
    #[serde(default)]
    pub align: StrokeAlign,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dash: Vec<f64>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum StrokeAlign {
    #[default]
    Center,
    Inside,
    Outside,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Effect {
    DropShadow {
        x: f64,
        y: f64,
        blur: f64,
        #[serde(default)]
        spread: f64,
        color: String,
        #[serde(default = "default_true")]
        visible: bool,
    },
    InnerShadow {
        x: f64,
        y: f64,
        blur: f64,
        #[serde(default)]
        spread: f64,
        color: String,
        #[serde(default = "default_true")]
        visible: bool,
    },
    LayerBlur {
        radius: f64,
        #[serde(default = "default_true")]
        visible: bool,
    },
    BackgroundBlur {
        radius: f64,
        #[serde(default = "default_true")]
        visible: bool,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BooleanSource {
    pub operation: crate::geometry::BooleanKind,
    pub operands: Vec<(usize, Node)>,
    pub bounds: [f64; 4],
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boolean_source: Option<Box<BooleanSource>>,
    pub id: String,
    #[serde(rename = "type")]
    pub node_type: NodeType,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke_width: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_size: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_weight: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path_data: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path_width: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path_height: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub src: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<LayoutMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub columns: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gap: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub padding: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub component_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub component_main: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub component_set_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub token_bindings: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub instance_overrides: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub constraints: Option<Constraints>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrap: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub semantic_tag: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub semantic: Option<crate::semantic::Semantic>,

    // Figma-grade extensions (skipped when default/empty for backwards compatibility)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fills: Vec<Paint>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub strokes: Vec<StrokeStyle>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<Effect>,
    #[serde(default, skip_serializing_if = "is_default_blend")]
    pub blend_mode: BlendMode,
    #[serde(default, skip_serializing_if = "is_false")]
    pub is_mask: bool,
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub visible: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub locked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub polygon_sides: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub star_inner_ratio: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot_name: Option<String>,
    /// open-bot-avatar runtime props. Absent on every older document.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar: Option<crate::avatar::AvatarProps>,
}

impl Node {
    pub fn emphasis(&self) -> Option<&str> {
        self.semantic
            .as_ref()?
            .props
            .get("boldPhrase")?
            .as_str()
            .filter(|s| !s.is_empty() && s.len() <= 10000)
    }

    pub fn base(
        node_type: NodeType,
        name: impl Into<String>,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) -> Self {
        Self {
            id: new_id(),
            node_type,
            name: name.into(),
            parent_id: None,
            x,
            y,
            width: width.max(1.0),
            height: height.max(1.0),
            fill: None,
            stroke: None,
            stroke_width: None,
            radius: None,
            opacity: None,
            text: None,
            font_size: None,
            font_family: None,
            font_weight: None,
            icon: None,
            page_id: None,
            rotation: None,
            path_data: None,
            boolean_source: None,
            path_width: None,
            path_height: None,
            src: None,
            layout: None,
            columns: None,
            gap: None,
            padding: None,
            component_id: None,
            component_main: None,
            component_set_id: None,
            source_id: None,
            variant: None,
            token_bindings: BTreeMap::new(),
            instance_overrides: Vec::new(),
            constraints: None,
            wrap: None,
            clip: None,
            semantic_tag: None,
            semantic: None,
            fills: Vec::new(),
            strokes: Vec::new(),
            effects: Vec::new(),
            blend_mode: BlendMode::Normal,
            is_mask: false,
            visible: true,
            locked: false,
            polygon_sides: None,
            star_inner_ratio: None,
            slot_name: None,
            avatar: None,
        }
    }

    pub fn new_frame(name: impl Into<String>, x: f64, y: f64, w: f64, h: f64) -> Self {
        let mut n = Self::base(NodeType::Frame, name, x, y, w, h);
        n.fill = Some("#FFFFFF".into());
        n
    }

    pub fn new_rect(name: impl Into<String>, x: f64, y: f64, w: f64, h: f64) -> Self {
        let mut n = Self::base(NodeType::Rectangle, name, x, y, w, h);
        n.fill = Some("#565BFF".into());
        n.radius = Some(6.0);
        n
    }

    pub fn new_ellipse(name: impl Into<String>, x: f64, y: f64, w: f64, h: f64) -> Self {
        let mut n = Self::base(NodeType::Ellipse, name, x, y, w, h);
        n.fill = Some("#EC4899".into());
        n
    }

    pub fn new_text(
        name: impl Into<String>,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        text: impl Into<String>,
    ) -> Self {
        let mut n = Self::base(NodeType::Text, name, x, y, w, h);
        n.text = Some(text.into());
        n.font_size = Some(16.0);
        n.font_family = Some("Inter".into());
        n.font_weight = Some(400);
        n.fill = Some("#181920".into());
        n
    }

    pub fn new_line(name: impl Into<String>, x: f64, y: f64, w: f64, h: f64) -> Self {
        let mut n = Self::base(NodeType::Line, name, x, y, w.max(2.0), h.max(2.0));
        n.stroke = Some("#334155".into());
        n.stroke_width = Some(2.0);
        n
    }

    pub fn new_arrow(name: impl Into<String>, x: f64, y: f64, w: f64, h: f64) -> Self {
        let mut n = Self::base(NodeType::Arrow, name, x, y, w.max(12.0), h.max(12.0));
        n.stroke = Some("#565BFF".into());
        n.stroke_width = Some(2.5);
        n
    }

    pub fn new_polygon(
        name: impl Into<String>,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        sides: u32,
    ) -> Self {
        let mut n = Self::base(NodeType::Polygon, name, x, y, w, h);
        n.fill = Some("#10B981".into());
        n.polygon_sides = Some(sides.clamp(3, 32));
        n
    }

    pub fn new_star(
        name: impl Into<String>,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        points: u32,
        inner_ratio: f64,
    ) -> Self {
        let mut n = Self::base(NodeType::Star, name, x, y, w, h);
        n.fill = Some("#F59E0B".into());
        n.polygon_sides = Some(points.clamp(3, 32));
        n.star_inner_ratio = Some(inner_ratio.clamp(0.1, 0.95));
        n
    }

    pub fn new_path(
        name: impl Into<String>,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        path_data: impl Into<String>,
    ) -> Self {
        let mut n = Self::base(NodeType::Path, name, x, y, w, h);
        n.path_data = Some(path_data.into());
        n.path_width = Some(w.max(1.0));
        n.path_height = Some(h.max(1.0));
        n.fill = Some("none".into());
        n.stroke = Some("#565BFF".into());
        n.stroke_width = Some(2.0);
        n
    }

    pub fn new_avatar(
        name: impl Into<String>,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        props: crate::avatar::AvatarProps,
    ) -> Self {
        let mut n = Self::base(NodeType::Avatar, name, x, y, w, h);
        n.fill = Some(props.color.clone());
        n.path_data = Some(props.body_path.clone());
        n.path_width = Some(100.0);
        n.path_height = Some(100.0);
        n.avatar = Some(props);
        n
    }

    pub fn effective_fills(&self, doc: &Document) -> Vec<Paint> {
        if !self.fills.is_empty() {
            return self.fills.clone();
        }
        if let Some(fill) = doc.resolve_color(self, "fill") {
            if fill != "none" {
                return vec![Paint::Solid {
                    color: fill,
                    opacity: 1.0,
                    visible: true,
                }];
            }
        }
        Vec::new()
    }

    pub fn effective_strokes(&self, doc: &Document) -> Vec<StrokeStyle> {
        if !self.strokes.is_empty() {
            return self.strokes.clone();
        }
        if let Some(stroke) = doc.resolve_color(self, "stroke") {
            if stroke != "none" {
                return vec![StrokeStyle {
                    paint: Paint::Solid {
                        color: stroke,
                        opacity: 1.0,
                        visible: true,
                    },
                    width: doc.resolve_number(self, "strokeWidth").unwrap_or(1.0),
                    align: StrokeAlign::Center,
                    dash: Vec::new(),
                }];
            }
        }
        Vec::new()
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum TokenType {
    Color,
    Number,
    String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Token {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub token_type: TokenType,
    pub value: Value,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub modes: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VariableMode {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum TriggerType {
    Click,
    Hover,
    Key,
    Delay,
    Drag,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ActionType {
    Navigate,
    Overlay,
    Back,
    CloseOverlay,
    Animate,
    SetVariable,
    ChangeVariant,
    ScrollTo,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum TransitionType {
    Instant,
    Dissolve,
    SlideLeft,
    SlideRight,
    SlideUp,
    SlideDown,
    SmartAnimate,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VariableAssignment {
    pub variable: String,
    pub value: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct InteractionCondition {
    pub variable: String,
    pub equals: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Interaction {
    pub id: String,
    pub source_id: String,
    pub trigger: TriggerType,
    pub action: ActionType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition: Option<TransitionType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delay: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<InteractionCondition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_variable: Option<VariableAssignment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_variant: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Flow {
    pub id: String,
    pub name: String,
    pub start_frame_id: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum Easing {
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
    Spring { stiffness: f64, damping: f64 },
    CubicBezier(f64, f64, f64, f64),
}

impl Default for Easing {
    fn default() -> Self {
        Self::EaseInOut
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Keyframe {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<f64>,
    pub at: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Animation {
    pub id: String,
    pub name: String,
    pub node_id: String,
    pub duration: f64,
    #[serde(default)]
    pub easing: Easing,
    #[serde(default, rename = "loop")]
    pub loop_anim: bool,
    #[serde(default)]
    pub keyframes: Vec<Keyframe>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FontAsset {
    pub id: String,
    pub name: String,
    pub data: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct StudioMeta {
    #[serde(default)]
    pub comments: Vec<Comment>,
    #[serde(default)]
    pub tasks: Vec<StudioTask>,
    #[serde(default)]
    pub themes: Vec<ThemeDef>,
    #[serde(default)]
    pub links: Vec<CodeLink>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Comment {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node_id: Option<String>,
    pub text: String,
    pub author: String,
    #[serde(default)]
    pub resolved: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StudioTask {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node_id: Option<String>,
    pub text: String,
    pub author: String,
    pub role: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depends_on: Option<String>,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assignee: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ThemeDef {
    pub id: String,
    pub values: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CodeLink {
    pub id: String,
    pub name: String,
    pub from: String,
    #[serde(default)]
    pub default: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub props: Option<Value>,
}

fn default_one() -> f64 {
    1.0
}
fn default_half() -> f64 {
    0.5
}
fn default_true() -> bool {
    true
}
fn is_true(v: &bool) -> bool {
    *v
}
fn is_false(v: &bool) -> bool {
    !*v
}
fn is_default_blend(b: &BlendMode) -> bool {
    *b == BlendMode::Normal
}

/// Parses `#RGB`, `#RGBA`, `#RRGGBB`, `#RRGGBBAA` into `(r, g, b, a)` in `0..=255`.
pub fn parse_hex_color(hex: &str) -> Option<(u8, u8, u8, u8)> {
    let h = hex.strip_prefix('#')?;
    if !h.is_ascii() {
        return None;
    }
    match h.len() {
        3 => {
            let r = u8::from_str_radix(&h[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&h[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&h[2..3], 16).ok()? * 17;
            Some((r, g, b, 255))
        }
        4 => {
            let r = u8::from_str_radix(&h[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&h[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&h[2..3], 16).ok()? * 17;
            let a = u8::from_str_radix(&h[3..4], 16).ok()? * 17;
            Some((r, g, b, a))
        }
        6 => {
            let r = u8::from_str_radix(&h[0..2], 16).ok()?;
            let g = u8::from_str_radix(&h[2..4], 16).ok()?;
            let b = u8::from_str_radix(&h[4..6], 16).ok()?;
            Some((r, g, b, 255))
        }
        8 => {
            let r = u8::from_str_radix(&h[0..2], 16).ok()?;
            let g = u8::from_str_radix(&h[2..4], 16).ok()?;
            let b = u8::from_str_radix(&h[4..6], 16).ok()?;
            let a = u8::from_str_radix(&h[6..8], 16).ok()?;
            Some((r, g, b, a))
        }
        _ => None,
    }
}

pub fn format_hex_color(r: u8, g: u8, b: u8, a: u8) -> String {
    if a == 255 {
        format!("#{r:02X}{g:02X}{b:02X}")
    } else {
        format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
    }
}

impl Paint {
    pub fn texture_size(w: f64, h: f64) -> (u32, u32) {
        let size = |v: f64| v.round().clamp(2., 1024.) as u32;
        (size(w), size(h))
    }
    pub fn texture_pixels(&self, w: f64, h: f64) -> Option<Vec<u8>> {
        let (width, height) = Self::texture_size(w, h);
        let Self::AngularGradient {
            cx,
            cy,
            stops,
            opacity,
            visible: true,
        } = self
        else {
            return self.mesh_pixels(width, height);
        };
        let mut stops: Vec<_> = stops
            .iter()
            .filter_map(|stop| {
                let (r, g, b, a) = parse_hex_color(&stop.color)?;
                let alpha = a as f64 * opacity.clamp(0., 1.) / 255.;
                Some((
                    stop.offset.clamp(0., 1.),
                    [r, g, b, 255].map(|v| v as f64 * alpha),
                ))
            })
            .collect();
        if stops.is_empty() {
            return None;
        }
        stops.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut out = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            let dy = ((y as f64 + 0.5) / height as f64 - cy) * h;
            for x in 0..width {
                let dx = ((x as f64 + 0.5) / width as f64 - cx) * w;
                // CSS conic-gradient starts at twelve o'clock and advances clockwise.
                let t = (dx.atan2(-dy) / std::f64::consts::TAU).rem_euclid(1.);
                let i = stops.partition_point(|s| s.0 <= t);
                let (a, left) = stops[i.saturating_sub(1)];
                let (b, right) = stops[i.min(stops.len() - 1)];
                let u = if b > a { (t - a) / (b - a) } else { 0. };
                for k in 0..4 {
                    out.push(((1. - u) * left[k] + u * right[k]).round() as u8);
                }
            }
        }
        Some(out)
    }
    pub fn valid_mesh(&self) -> bool {
        match self {
            Self::MeshGradient {
                columns,
                colors,
                opacity,
                ..
            } => {
                (2..=16).contains(columns)
                    && colors.len() % columns == 0
                    && (2..=16).contains(&(colors.len() / columns))
                    && colors
                        .iter()
                        .all(|c| c.is_ascii() && parse_hex_color(c).is_some())
                    && (0.0..=1.0).contains(opacity)
            }
            _ => true,
        }
    }
    /// Premultiplied RGBA shared by Vello and the SVG/React texture.
    fn mesh_pixels(&self, width: u32, height: u32) -> Option<Vec<u8>> {
        let Self::MeshGradient {
            columns,
            colors,
            opacity,
            visible: true,
        } = self
        else {
            return None;
        };
        if !self.valid_mesh() {
            return None;
        }
        let cells: Vec<_> = colors
            .iter()
            .map(|s| {
                let (r, g, b, a) = parse_hex_color(s).unwrap();
                let alpha = a as f64 * opacity / 255.;
                [r, g, b, 255].map(|v| v as f64 * alpha)
            })
            .collect();
        let cols = *columns;
        let axis = |i: u32, n: usize, size: u32| {
            let v = i as f64 * (n - 1) as f64 / (size - 1) as f64;
            let start = (v as usize).min(n - 2);
            (start, v - start as f64)
        };
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            let (row, v) = axis(y, cells.len() / cols, height);
            for x in 0..width {
                let (col, u) = axis(x, cols, width);
                let i = row * cols + col;
                for k in 0..4 {
                    let mix = |j: usize| cells[j][k] * (1. - u) + cells[j + 1][k] * u;
                    pixels.push((mix(i) * (1. - v) + mix(i + cols) * v).round() as u8);
                }
            }
        }
        Some(pixels)
    }
}
