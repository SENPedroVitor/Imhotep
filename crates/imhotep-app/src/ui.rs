use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use iced::keyboard::{self, key::Named, Key, Modifiers};
use iced::widget::{
    button, checkbox, column, container, row, rule, scrollable, slider, space, text,
    text_input, Column, Row,
};
use iced::{Alignment, Element, Length, Subscription, Task, Theme};
use imhotep_canvas::{
    design_canvas, Camera, CanvasEvent, CanvasProps, CanvasTool, StudioMode,
};
use imhotep_core::geometry::BooleanKind;
use imhotep_core::prototype::PrototypeSession;
use imhotep_core::{
    apply_operations, lint_design, new_id, ActionType, BlendMode, Document, Effect,
    GradientStop, HistoryStack, HorizontalConstraint, Interaction, LayoutMode, Node, NodeType,
    Operation, Paint, TriggerType, VerticalConstraint,
};
use imhotep_export::{
    export_code, node_css, node_react_snippet, node_tailwind_classes, render_png_scaled,
    render_svg, CodeFormat,
};
use imhotep_layout::{compute_layout, ComputedRect};
use imhotep_storage::{save_imhotep, ProjectMeta, SqliteStore};
use serde_json::{json, Map};

use crate::theme::{floating_bar_style, panel_style, tool_button_style};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SidebarTab {
    Layers,
    Assets,
    Tokens,
}

#[derive(Debug, Clone)]
enum Message {
    Canvas(CanvasEvent),
    SelectTool(CanvasTool),
    SelectMode(StudioMode),
    SelectSidebarTab(SidebarTab),
    SelectPage(String),
    AddPage,
    SelectLayer(String),
    ToggleVisible(String),
    ToggleLock(String),
    ToggleDarkTheme,
    ToggleGrid,
    ToggleRulers,
    ToggleSnap,
    ZoomIn,
    ZoomOut,
    ZoomFit,
    Undo,
    Redo,
    DeleteSelected,
    BooleanOp(BooleanKind),
    AlignSelected(AlignAxis),
    CreateComponent,
    InstantiateComponent(String),
    ApplyThemeMode(String),
    // Inspector field updates
    EditName(String),
    EditFill(String),
    EditStroke(String),
    EditStrokeWidth(String),
    EditRadius(String),
    EditOpacity(f32),
    EditText(String),
    EditFontSize(String),
    EditX(String),
    EditY(String),
    EditW(String),
    EditH(String),
    EditRotation(String),
    SetLayout(LayoutMode),
    EditGap(String),
    EditPadding(String),
    ToggleClip(bool),
    ToggleWrap(bool),
    ToggleMask(bool),
    AddGradientFill,
    AddDropShadow,
    CycleBlendMode,
    SetConstraintH(HorizontalConstraint),
    SetConstraintV(VerticalConstraint),
    // Comments
    CommentDraftChanged(String),
    SubmitComment,
    // Prototype preview
    OpenProtoPreview,
    CloseProtoPreview,
    ProtoTriggerClick(String),
    ProtoBack,
    // Motion
    ToggleMotionPlay,
    ScrubMotion(f32),
    Tick,
    // File / Export / Sync
    SaveImhotepFile,
    ExportAsset(&'static str),
    SwitchProject(String),
    NewProject,
    KeyboardEvent(Key, Modifiers),
}

#[derive(Debug, Clone, Copy)]
enum AlignAxis {
    Left,
    CenterX,
    Right,
    Top,
    CenterY,
    Bottom,
}

struct StudioApp {
    data_dir: PathBuf,
    projects: Vec<ProjectMeta>,
    project_id: String,
    revision: i64,
    document: Arc<Document>,
    layout: Arc<HashMap<String, ComputedRect>>,
    history: HistoryStack,
    active_page: String,
    selected: HashSet<String>,
    hovered: Option<String>,
    tool: CanvasTool,
    mode: StudioMode,
    sidebar_tab: SidebarTab,
    camera: Camera,
    dark_mode: bool,
    show_grid: bool,
    show_rulers: bool,
    snap_to_grid: bool,
    inline_editing: Option<String>,
    vector_editing: Option<String>,
    alt_pressed: bool,
    // Inspector string buffers
    insp_id: Option<String>,
    insp_name: String,
    insp_fill: String,
    insp_stroke: String,
    insp_stroke_w: String,
    insp_radius: String,
    insp_text: String,
    insp_font_size: String,
    insp_x: String,
    insp_y: String,
    insp_w: String,
    insp_h: String,
    insp_rot: String,
    insp_gap: String,
    insp_padding: String,
    comment_draft: String,
    // Motion & Prototype
    motion_playing: bool,
    motion_time_ms: f64,
    proto_preview: Option<PrototypeSession>,
    status: String,
}

pub fn run_studio(data_dir: PathBuf) -> iced::Result {
    iced::application(
        move || StudioApp::new(data_dir.clone()),
        StudioApp::update,
        StudioApp::view,
    )
    .title(|app: &StudioApp| format!("Imhotep Studio — {} (rev {})", app.document.name, app.revision))
    .theme(|app: &StudioApp| {
        if app.dark_mode {
            Theme::Dark
        } else {
            Theme::Light
        }
    })
    .subscription(StudioApp::subscription)
    .window_size((1440.0, 900.0))
    .run()
}

impl StudioApp {
    fn new(data_dir: PathBuf) -> (Self, Task<Message>) {
        let store = SqliteStore::open(&data_dir).expect("Falha ao abrir SQLite do Imhotep");
        let rec = store
            .ensure_default_project()
            .expect("Falha ao inicializar projeto padrão");
        let projects = store.list().unwrap_or_default();
        let active_page = rec
            .document
            .pages
            .first()
            .map(|p| p.id.clone())
            .unwrap_or_else(|| "page-1".into());
        let layout = Arc::new(compute_layout(&rec.document));
        let mut app = Self {
            data_dir,
            projects,
            project_id: rec.id,
            revision: rec.revision,
            document: Arc::new(rec.document),
            layout,
            history: HistoryStack::default(),
            active_page,
            selected: HashSet::new(),
            hovered: None,
            tool: CanvasTool::Select,
            mode: StudioMode::Design,
            sidebar_tab: SidebarTab::Layers,
            camera: Camera::default(),
            dark_mode: true,
            show_grid: true,
            show_rulers: true,
            snap_to_grid: true,
            inline_editing: None,
            vector_editing: None,
            alt_pressed: false,
            insp_id: None,
            insp_name: String::new(),
            insp_fill: String::new(),
            insp_stroke: String::new(),
            insp_stroke_w: String::new(),
            insp_radius: String::new(),
            insp_text: String::new(),
            insp_font_size: String::new(),
            insp_x: String::new(),
            insp_y: String::new(),
            insp_w: String::new(),
            insp_h: String::new(),
            insp_rot: String::new(),
            insp_gap: String::new(),
            insp_padding: String::new(),
            comment_draft: String::new(),
            motion_playing: false,
            motion_time_ms: 0.0,
            proto_preview: None,
            status: "Pronto — GPU Vello + Motor Rust + MCP SQLite".into(),
        };
        app.sync_inspector();
        (app, Task::none())
    }

    fn subscription(&self) -> Subscription<Message> {
        let keys = keyboard::listen().filter_map(|ev| match ev {
            keyboard::Event::KeyPressed { key, modifiers, .. } => {
                Some(Message::KeyboardEvent(key, modifiers))
            }
            _ => None,
        });
        let tick_ms = if self.motion_playing { 16 } else { 1500 };
        let timer = iced::time::every(Duration::from_millis(tick_ms)).map(|_| Message::Tick);
        Subscription::batch([keys, timer])
    }

    fn commit_document(&mut self, next: Document, summary: &str) {
        self.history.push_snapshot((*self.document).clone());
        self.layout = Arc::new(compute_layout(&next));
        self.document = Arc::new(next);
        if let Ok(store) = SqliteStore::open(&self.data_dir) {
            if let Ok(saved) = store.save_direct(&self.project_id, &self.document, "studio", summary)
            {
                self.revision = saved.revision;
                self.projects = store.list().unwrap_or_default();
                self.status = format!("{summary} (rev {})", self.revision);
            }
        }
        self.sync_inspector();
    }

    fn preview_document(&mut self, next: Document) {
        self.layout = Arc::new(compute_layout(&next));
        self.document = Arc::new(next);
        self.sync_inspector();
    }

    fn apply_ops(&mut self, ops: &[Operation], summary: &str) {
        match apply_operations(&self.document, ops) {
            Ok(next) => self.commit_document(next, summary),
            Err(e) => self.status = format!("Erro: {e}"),
        }
    }

    fn primary_selected(&self) -> Option<&Node> {
        let id = self.selected.iter().next()?;
        self.document.node(id)
    }

    fn sync_inspector(&mut self) {
        let Some(n) = self.primary_selected().cloned() else {
            self.insp_id = None;
            return;
        };
        self.insp_id = Some(n.id.clone());
        self.insp_name = n.name;
        self.insp_fill = n.fill.unwrap_or_else(|| "none".into());
        self.insp_stroke = n.stroke.unwrap_or_else(|| "none".into());
        self.insp_stroke_w = format!("{:.1}", n.stroke_width.unwrap_or(1.0));
        self.insp_radius = format!("{:.0}", n.radius.unwrap_or(0.0));
        self.insp_text = n.text.unwrap_or_default();
        self.insp_font_size = format!("{:.0}", n.font_size.unwrap_or(16.0));
        self.insp_x = format!("{:.0}", n.x);
        self.insp_y = format!("{:.0}", n.y);
        self.insp_w = format!("{:.0}", n.width);
        self.insp_h = format!("{:.0}", n.height);
        self.insp_rot = format!("{:.0}", n.rotation.unwrap_or(0.0));
        self.insp_gap = format!("{:.0}", n.gap.unwrap_or(0.0));
        self.insp_padding = format!("{:.0}", n.padding.unwrap_or(0.0));
    }

    fn update_selected_field(&mut self, key: &str, value: serde_json::Value) {
        let Some(id) = self.selected.iter().next().cloned() else {
            return;
        };
        let mut changes = Map::new();
        changes.insert(key.into(), value);
        self.apply_ops(&[Operation::UpdateNode { id, changes }], &format!("Editar {key}"));
    }

    fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::Canvas(ev) => self.handle_canvas_event(ev),
            Message::SelectTool(t) => {
                self.tool = t;
                self.vector_editing = None;
            }
            Message::SelectMode(m) => {
                self.mode = m;
                if m != StudioMode::Motion {
                    self.motion_playing = false;
                    self.motion_time_ms = 0.0;
                }
            }
            Message::SelectSidebarTab(t) => self.sidebar_tab = t,
            Message::SelectPage(pid) => {
                self.active_page = pid;
                self.selected.clear();
                self.sync_inspector();
            }
            Message::AddPage => {
                let idx = self.document.pages.len() + 1;
                let pid = format!("page-{idx}");
                self.apply_ops(
                    &[Operation::AddPage {
                        id: pid.clone(),
                        name: format!("Página {idx}"),
                    }],
                    "Nova página",
                );
                self.active_page = pid;
            }
            Message::SelectLayer(id) => {
                self.selected.clear();
                self.selected.insert(id);
                self.inline_editing = None;
                self.sync_inspector();
            }
            Message::ToggleVisible(id) => {
                if let Some(n) = self.document.node(&id) {
                    let mut c = Map::new();
                    c.insert("visible".into(), json!(!n.visible));
                    self.apply_ops(&[Operation::UpdateNode { id, changes: c }], "Visibilidade");
                }
            }
            Message::ToggleLock(id) => {
                if let Some(n) = self.document.node(&id) {
                    let mut c = Map::new();
                    c.insert("locked".into(), json!(!n.locked));
                    self.apply_ops(&[Operation::UpdateNode { id, changes: c }], "Bloqueio");
                }
            }
            Message::ToggleDarkTheme => self.dark_mode = !self.dark_mode,
            Message::ToggleGrid => self.show_grid = !self.show_grid,
            Message::ToggleRulers => self.show_rulers = !self.show_rulers,
            Message::ToggleSnap => self.snap_to_grid = !self.snap_to_grid,
            Message::ZoomIn => self.camera.zoom = (self.camera.zoom * 1.2).min(16.0),
            Message::ZoomOut => self.camera.zoom = (self.camera.zoom / 1.2).max(0.08),
            Message::ZoomFit => {
                let mut min_x = f64::INFINITY;
                let mut min_y = f64::INFINITY;
                let mut max_x = f64::NEG_INFINITY;
                let mut max_y = f64::NEG_INFINITY;
                for n in &self.document.nodes {
                    if n.parent_id.is_none()
                        && n.page_id.as_deref().unwrap_or("page-1") == self.active_page
                    {
                        if let Some(r) = self.layout.get(&n.id) {
                            min_x = min_x.min(r.x);
                            min_y = min_y.min(r.y);
                            max_x = max_x.max(r.right());
                            max_y = max_y.max(r.bottom());
                        }
                    }
                }
                if min_x.is_finite() {
                    self.camera.fit_bounds(min_x, min_y, max_x, max_y, 920.0, 740.0);
                }
            }
            Message::Undo => {
                if let Some(prev) = self.history.undo((*self.document).clone()) {
                    self.layout = Arc::new(compute_layout(&prev));
                    self.document = Arc::new(prev);
                    self.sync_inspector();
                    self.status = "Desfeito (Undo)".into();
                }
            }
            Message::Redo => {
                if let Some(next) = self.history.redo((*self.document).clone()) {
                    self.layout = Arc::new(compute_layout(&next));
                    self.document = Arc::new(next);
                    self.sync_inspector();
                    self.status = "Refeito (Redo)".into();
                }
            }
            Message::DeleteSelected => {
                if !self.selected.is_empty() {
                    let ops: Vec<Operation> = self
                        .selected
                        .iter()
                        .map(|id| Operation::DeleteNode { id: id.clone() })
                        .collect();
                    self.selected.clear();
                    self.apply_ops(&ops, "Remover seleção");
                }
            }
            Message::BooleanOp(kind) => {
                if self.selected.len() >= 2 {
                    let ids: Vec<String> = self.selected.iter().cloned().collect();
                    let new_nid = new_id();
                    self.apply_ops(
                        &[Operation::Boolean {
                            ids,
                            operation: kind,
                            id: Some(new_nid.clone()),
                            keep_originals: false,
                        }],
                        &format!("Booleana {kind:?}"),
                    );
                    self.selected.clear();
                    self.selected.insert(new_nid);
                    self.sync_inspector();
                }
            }
            Message::AlignSelected(axis) => {
                if self.selected.len() >= 2 {
                    let ids: Vec<String> = self.selected.iter().cloned().collect();
                    let rects: Vec<(String, ComputedRect)> = ids
                        .iter()
                        .filter_map(|id| self.layout.get(id).map(|r| (id.clone(), *r)))
                        .collect();
                    if rects.len() >= 2 {
                        let min_x = rects.iter().map(|(_, r)| r.x).fold(f64::INFINITY, f64::min);
                        let max_r = rects
                            .iter()
                            .map(|(_, r)| r.right())
                            .fold(f64::NEG_INFINITY, f64::max);
                        let min_y = rects.iter().map(|(_, r)| r.y).fold(f64::INFINITY, f64::min);
                        let max_b = rects
                            .iter()
                            .map(|(_, r)| r.bottom())
                            .fold(f64::NEG_INFINITY, f64::max);
                        let mut ops = Vec::new();
                        for (id, r) in rects {
                            let parent_off = self
                                .document
                                .node(&id)
                                .and_then(|n| n.parent_id.as_deref())
                                .and_then(|pid| self.layout.get(pid))
                                .map(|pr| (pr.x, pr.y))
                                .unwrap_or((0.0, 0.0));
                            let mut c = Map::new();
                            match axis {
                                AlignAxis::Left => {
                                    c.insert("x".into(), json!(min_x - parent_off.0));
                                }
                                AlignAxis::CenterX => {
                                    c.insert(
                                        "x".into(),
                                        json!((min_x + max_r - r.width) / 2.0 - parent_off.0),
                                    );
                                }
                                AlignAxis::Right => {
                                    c.insert("x".into(), json!(max_r - r.width - parent_off.0));
                                }
                                AlignAxis::Top => {
                                    c.insert("y".into(), json!(min_y - parent_off.1));
                                }
                                AlignAxis::CenterY => {
                                    c.insert(
                                        "y".into(),
                                        json!((min_y + max_b - r.height) / 2.0 - parent_off.1),
                                    );
                                }
                                AlignAxis::Bottom => {
                                    c.insert("y".into(), json!(max_b - r.height - parent_off.1));
                                }
                            }
                            ops.push(Operation::UpdateNode { id, changes: c });
                        }
                        self.apply_ops(&ops, "Alinhar camadas");
                    }
                }
            }
            Message::CreateComponent => {
                if let Some(id) = self.selected.iter().next().cloned() {
                    self.apply_ops(&[Operation::CreateComponent { id }], "Criar componente");
                }
            }
            Message::InstantiateComponent(cid) => {
                let id = new_id();
                self.apply_ops(
                    &[Operation::InstantiateComponent {
                        component_id: cid,
                        id: id.clone(),
                        x: 120.0,
                        y: 120.0,
                        parent_id: None,
                        page_id: Some(self.active_page.clone()),
                    }],
                    "Instanciar componente",
                );
                self.selected.clear();
                self.selected.insert(id);
                self.sync_inspector();
            }
            Message::ApplyThemeMode(mode_id) => {
                self.apply_ops(&[Operation::UseTheme { id: mode_id }], "Trocar tema");
            }
            Message::EditName(v) => {
                self.insp_name = v.clone();
                self.update_selected_field("name", json!(v));
            }
            Message::EditFill(v) => {
                self.insp_fill = v.clone();
                if imhotep_core::validate::is_valid_color(&v) {
                    self.update_selected_field("fill", json!(v));
                }
            }
            Message::EditStroke(v) => {
                self.insp_stroke = v.clone();
                if imhotep_core::validate::is_valid_color(&v) {
                    self.update_selected_field("stroke", json!(v));
                }
            }
            Message::EditStrokeWidth(v) => {
                self.insp_stroke_w = v.clone();
                if let Ok(n) = v.parse::<f64>() {
                    self.update_selected_field("strokeWidth", json!(n.clamp(0.0, 200.0)));
                }
            }
            Message::EditRadius(v) => {
                self.insp_radius = v.clone();
                if let Ok(n) = v.parse::<f64>() {
                    self.update_selected_field("radius", json!(n.clamp(0.0, 500.0)));
                }
            }
            Message::EditOpacity(v) => {
                self.update_selected_field("opacity", json!(v as f64));
            }
            Message::EditText(v) => {
                self.insp_text = v.clone();
                self.update_selected_field("text", json!(v));
            }
            Message::EditFontSize(v) => {
                self.insp_font_size = v.clone();
                if let Ok(n) = v.parse::<f64>() {
                    if n >= 4.0 {
                        self.update_selected_field("fontSize", json!(n.clamp(4.0, 400.0)));
                    }
                }
            }
            Message::EditX(v) => {
                self.insp_x = v.clone();
                if let Ok(n) = v.parse::<f64>() {
                    self.update_selected_field("x", json!(n));
                }
            }
            Message::EditY(v) => {
                self.insp_y = v.clone();
                if let Ok(n) = v.parse::<f64>() {
                    self.update_selected_field("y", json!(n));
                }
            }
            Message::EditW(v) => {
                self.insp_w = v.clone();
                if let Ok(n) = v.parse::<f64>() {
                    if n >= 1.0 {
                        self.update_selected_field("width", json!(n));
                    }
                }
            }
            Message::EditH(v) => {
                self.insp_h = v.clone();
                if let Ok(n) = v.parse::<f64>() {
                    if n >= 1.0 {
                        self.update_selected_field("height", json!(n));
                    }
                }
            }
            Message::EditRotation(v) => {
                self.insp_rot = v.clone();
                if let Ok(n) = v.parse::<f64>() {
                    self.update_selected_field("rotation", json!(n));
                }
            }
            Message::SetLayout(mode) => {
                self.update_selected_field("layout", serde_json::to_value(mode).unwrap());
            }
            Message::EditGap(v) => {
                self.insp_gap = v.clone();
                if let Ok(n) = v.parse::<f64>() {
                    self.update_selected_field("gap", json!(n.max(0.0)));
                }
            }
            Message::EditPadding(v) => {
                self.insp_padding = v.clone();
                if let Ok(n) = v.parse::<f64>() {
                    self.update_selected_field("padding", json!(n.max(0.0)));
                }
            }
            Message::ToggleClip(b) => self.update_selected_field("clip", json!(b)),
            Message::ToggleWrap(b) => self.update_selected_field("wrap", json!(b)),
            Message::ToggleMask(b) => self.update_selected_field("isMask", json!(b)),
            Message::AddGradientFill => {
                let grad = vec![Paint::LinearGradient {
                    angle: 135.0,
                    stops: vec![
                        GradientStop {
                            offset: 0.0,
                            color: "#565BFF".into(),
                        },
                        GradientStop {
                            offset: 1.0,
                            color: "#EC4899".into(),
                        },
                    ],
                    opacity: 1.0,
                    visible: true,
                }];
                self.update_selected_field("fills", serde_json::to_value(grad).unwrap());
            }
            Message::AddDropShadow => {
                let eff = vec![Effect::DropShadow {
                    x: 0.0,
                    y: 12.0,
                    blur: 28.0,
                    spread: 0.0,
                    color: "#0F172A33".into(),
                    visible: true,
                }];
                self.update_selected_field("effects", serde_json::to_value(eff).unwrap());
            }
            Message::CycleBlendMode => {
                if let Some(n) = self.primary_selected() {
                    let next = match n.blend_mode {
                        BlendMode::Normal => BlendMode::Multiply,
                        BlendMode::Multiply => BlendMode::Screen,
                        BlendMode::Screen => BlendMode::Overlay,
                        _ => BlendMode::Normal,
                    };
                    self.update_selected_field("blendMode", serde_json::to_value(next).unwrap());
                }
            }
            Message::SetConstraintH(h) => {
                let mut c = self
                    .primary_selected()
                    .and_then(|n| n.constraints)
                    .unwrap_or_default();
                c.horizontal = h;
                self.update_selected_field("constraints", serde_json::to_value(c).unwrap());
            }
            Message::SetConstraintV(v) => {
                let mut c = self
                    .primary_selected()
                    .and_then(|n| n.constraints)
                    .unwrap_or_default();
                c.vertical = v;
                self.update_selected_field("constraints", serde_json::to_value(c).unwrap());
            }
            Message::CommentDraftChanged(s) => self.comment_draft = s,
            Message::SubmitComment => {
                if !self.comment_draft.trim().is_empty() {
                    let text_val = std::mem::take(&mut self.comment_draft);
                    let nid = self.selected.iter().next().cloned();
                    self.apply_ops(
                        &[Operation::Comment {
                            id: new_id(),
                            node_id: nid,
                            text: text_val,
                            author: Some("pedro".into()),
                        }],
                        "Novo comentário",
                    );
                }
            }
            Message::OpenProtoPreview => {
                let start = self.primary_selected().map(|n| n.id.as_str());
                self.proto_preview = Some(PrototypeSession::start(&self.document, start));
            }
            Message::CloseProtoPreview => self.proto_preview = None,
            Message::ProtoTriggerClick(nid) => {
                if let Some(sess) = &mut self.proto_preview {
                    sess.dispatch(&self.document, &nid, TriggerType::Click);
                }
            }
            Message::ProtoBack => {
                if let Some(sess) = &mut self.proto_preview {
                    if let Some(prev) = sess.history.pop() {
                        sess.active_frame_id = Some(prev);
                    }
                }
            }
            Message::ToggleMotionPlay => self.motion_playing = !self.motion_playing,
            Message::ScrubMotion(ms) => {
                self.motion_time_ms = ms as f64;
                self.motion_playing = false;
            }
            Message::Tick => {
                if self.motion_playing {
                    self.motion_time_ms = (self.motion_time_ms + 16.0) % 2000.0;
                } else if let Ok(store) = SqliteStore::open(&self.data_dir) {
                    // Live sync with external MCP/CLI agents!
                    if let Ok(rec) = store.get(&self.project_id) {
                        if rec.revision > self.revision {
                            self.revision = rec.revision;
                            self.layout = Arc::new(compute_layout(&rec.document));
                            self.document = Arc::new(rec.document);
                            self.sync_inspector();
                            self.status = format!("Atualizado ao vivo (rev {})", self.revision);
                        }
                    }
                }
            }
            Message::SaveImhotepFile => {
                let out_dir = self.data_dir.join("exports");
                let path = out_dir.join(format!("{}.imhotep", self.document.name.replace(' ', "_")));
                match save_imhotep(&self.document, &path) {
                    Ok(()) => self.status = format!("Salvo em {}", path.display()),
                    Err(e) => self.status = format!("Erro ao salvar: {e}"),
                }
            }
            Message::ExportAsset(kind) => {
                let out_dir = self.data_dir.join("exports");
                let _ = fs::create_dir_all(&out_dir);
                let frame_id = self.selected.iter().next().map(String::as_str);
                let res: Result<PathBuf, String> = match kind {
                    "png1x" => render_png_scaled(&self.document, frame_id, 1.0)
                        .map_err(|e| e.to_string())
                        .and_then(|b| {
                            let p = out_dir.join("export@1x.png");
                            fs::write(&p, b).map(|_| p).map_err(|e| e.to_string())
                        }),
                    "png2x" => render_png_scaled(&self.document, frame_id, 2.0)
                        .map_err(|e| e.to_string())
                        .and_then(|b| {
                            let p = out_dir.join("export@2x.png");
                            fs::write(&p, b).map(|_| p).map_err(|e| e.to_string())
                        }),
                    "svg" => {
                        let p = out_dir.join("export.svg");
                        fs::write(&p, render_svg(&self.document, frame_id))
                            .map(|_| p)
                            .map_err(|e| e.to_string())
                    }
                    "html" => export_code(&self.document, CodeFormat::Html, frame_id)
                        .map_err(|e| e.to_string())
                        .and_then(|s| {
                            let p = out_dir.join("prototype.html");
                            fs::write(&p, s).map(|_| p).map_err(|e| e.to_string())
                        }),
                    "react" => export_code(&self.document, CodeFormat::React, frame_id)
                        .map_err(|e| e.to_string())
                        .and_then(|s| {
                            let p = out_dir.join("Design.tsx");
                            fs::write(&p, s).map(|_| p).map_err(|e| e.to_string())
                        }),
                    "tailwind" => export_code(&self.document, CodeFormat::Tailwind, frame_id)
                        .map_err(|e| e.to_string())
                        .and_then(|s| {
                            let p = out_dir.join("DesignTailwind.tsx");
                            fs::write(&p, s).map(|_| p).map_err(|e| e.to_string())
                        }),
                    _ => Err("Formato desconhecido".into()),
                };
                match res {
                    Ok(p) => self.status = format!("Exportado: {}", p.display()),
                    Err(e) => self.status = format!("Erro ao exportar: {e}"),
                }
            }
            Message::SwitchProject(pid) => {
                if let Ok(store) = SqliteStore::open(&self.data_dir) {
                    if let Ok(rec) = store.get(&pid) {
                        self.project_id = rec.id;
                        self.revision = rec.revision;
                        self.active_page = rec
                            .document
                            .pages
                            .first()
                            .map(|p| p.id.clone())
                            .unwrap_or_else(|| "page-1".into());
                        self.layout = Arc::new(compute_layout(&rec.document));
                        self.document = Arc::new(rec.document);
                        self.selected.clear();
                        self.history.clear();
                        self.sync_inspector();
                    }
                }
            }
            Message::NewProject => {
                if let Ok(store) = SqliteStore::open(&self.data_dir) {
                    let name = format!("Projeto {}", self.projects.len() + 1);
                    if let Ok(rec) = store.create(&name, None) {
                        self.projects = store.list().unwrap_or_default();
                        self.project_id = rec.id;
                        self.revision = rec.revision;
                        self.layout = Arc::new(compute_layout(&rec.document));
                        self.document = Arc::new(rec.document);
                        self.selected.clear();
                        self.sync_inspector();
                    }
                }
            }
            Message::KeyboardEvent(key, mods) => {
                if self.inline_editing.is_some() {
                    if key == Key::Named(Named::Escape) {
                        self.inline_editing = None;
                    }
                    return Task::none();
                }
                if mods.control() || mods.command() {
                    match key.as_ref() {
                        Key::Character("z") if mods.shift() => {
                            let _ = self.update(Message::Redo);
                        }
                        Key::Character("z") => {
                            let _ = self.update(Message::Undo);
                        }
                        Key::Character("s") => {
                            let _ = self.update(Message::SaveImhotepFile);
                        }
                        _ => {}
                    }
                    return Task::none();
                }
                match key.as_ref() {
                    Key::Character("v") => self.tool = CanvasTool::Select,
                    Key::Character("h") => self.tool = CanvasTool::Hand,
                    Key::Character("f") => self.tool = CanvasTool::Frame,
                    Key::Character("r") => self.tool = CanvasTool::Rectangle,
                    Key::Character("o") => self.tool = CanvasTool::Ellipse,
                    Key::Character("l") => self.tool = CanvasTool::Line,
                    Key::Character("p") => self.tool = CanvasTool::Pen,
                    Key::Character("t") => self.tool = CanvasTool::Text,
                    Key::Character("c") => self.tool = CanvasTool::Comment,
                    Key::Named(Named::Delete) | Key::Named(Named::Backspace) => {
                        let _ = self.update(Message::DeleteSelected);
                    }
                    Key::Named(Named::ArrowLeft) => self.nudge(-1.0, 0.0, mods.shift()),
                    Key::Named(Named::ArrowRight) => self.nudge(1.0, 0.0, mods.shift()),
                    Key::Named(Named::ArrowUp) => self.nudge(0.0, -1.0, mods.shift()),
                    Key::Named(Named::ArrowDown) => self.nudge(0.0, 1.0, mods.shift()),
                    _ => {}
                }
            }
        }
        Task::none()
    }

    fn nudge(&mut self, dx: f64, dy: f64, big: bool) {
        if self.selected.is_empty() {
            return;
        }
        let step = if big { 10.0 } else { 1.0 };
        let mut ops = Vec::new();
        for id in &self.selected {
            if let Some(n) = self.document.node(id) {
                let mut c = Map::new();
                c.insert("x".into(), json!(n.x + dx * step));
                c.insert("y".into(), json!(n.y + dy * step));
                ops.push(Operation::UpdateNode {
                    id: id.clone(),
                    changes: c,
                });
            }
        }
        if !ops.is_empty() {
            self.apply_ops(&ops, "Mover com setas");
        }
    }

    fn handle_canvas_event(&mut self, ev: CanvasEvent) {
        match ev {
            CanvasEvent::CameraChanged(cam) => self.camera = cam,
            CanvasEvent::SelectNodes(ids) => {
                self.selected = ids.into_iter().collect();
                self.inline_editing = None;
                self.sync_inspector();
            }
            CanvasEvent::HoverNode(h) => self.hovered = h,
            CanvasEvent::ModifiersChanged(alt) => self.alt_pressed = alt,
            CanvasEvent::MoveNodes { deltas, commit } => {
                let mut ops = Vec::new();
                for (id, wx, wy) in deltas {
                    let parent_origin = self
                        .document
                        .node(&id)
                        .and_then(|n| n.parent_id.as_deref())
                        .and_then(|pid| self.layout.get(pid))
                        .map(|pr| (pr.x, pr.y))
                        .unwrap_or((0.0, 0.0));
                    let mut c = Map::new();
                    c.insert("x".into(), json!((wx - parent_origin.0).round()));
                    c.insert("y".into(), json!((wy - parent_origin.1).round()));
                    ops.push(Operation::UpdateNode { id, changes: c });
                }
                if commit {
                    self.apply_ops(&ops, "Mover camadas");
                } else if let Ok(next) = apply_operations(&self.document, &ops) {
                    self.preview_document(next);
                }
            }
            CanvasEvent::ResizeNode {
                id,
                x,
                y,
                width,
                height,
                commit,
            } => {
                let parent_origin = self
                    .document
                    .node(&id)
                    .and_then(|n| n.parent_id.as_deref())
                    .and_then(|pid| self.layout.get(pid))
                    .map(|pr| (pr.x, pr.y))
                    .unwrap_or((0.0, 0.0));
                let mut c = Map::new();
                c.insert("x".into(), json!((x - parent_origin.0).round()));
                c.insert("y".into(), json!((y - parent_origin.1).round()));
                c.insert("width".into(), json!(width.max(4.0).round()));
                c.insert("height".into(), json!(height.max(4.0).round()));
                let ops = [Operation::UpdateNode { id, changes: c }];
                if commit {
                    self.apply_ops(&ops, "Redimensionar camada");
                } else if let Ok(next) = apply_operations(&self.document, &ops) {
                    self.preview_document(next);
                }
            }
            CanvasEvent::RotateNode {
                id,
                rotation,
                commit,
            } => {
                let mut c = Map::new();
                c.insert("rotation".into(), json!(rotation.round()));
                let ops = [Operation::UpdateNode { id, changes: c }];
                if commit {
                    self.apply_ops(&ops, "Rotacionar camada");
                } else if let Ok(next) = apply_operations(&self.document, &ops) {
                    self.preview_document(next);
                }
            }
            CanvasEvent::CreateShape {
                tool,
                x,
                y,
                width,
                height,
            } => {
                let mut node = match tool {
                    CanvasTool::Frame => Node::new_frame("Frame", x, y, width, height),
                    CanvasTool::Rectangle => Node::new_rect("Retângulo", x, y, width, height),
                    CanvasTool::Ellipse => Node::new_ellipse("Elipse", x, y, width, height),
                    CanvasTool::Line => Node::new_line("Linha", x, y, width, height),
                    CanvasTool::Arrow => Node::new_arrow("Seta", x, y, width, height),
                    CanvasTool::Polygon => Node::new_polygon("Polígono", x, y, width, height, 6),
                    CanvasTool::Star => Node::new_star("Estrela", x, y, width, height, 5, 0.45),
                    CanvasTool::Text => Node::new_text("Texto", x, y, width, height, "Novo texto"),
                    _ => return,
                };
                node.page_id = Some(self.active_page.clone());
                let nid = node.id.clone();
                self.apply_ops(&[Operation::CreateNode { node }], "Criar forma");
                self.selected.clear();
                self.selected.insert(nid);
                self.tool = CanvasTool::Select;
                self.sync_inspector();
            }
            CanvasEvent::CreatePath {
                x,
                y,
                width,
                height,
                path_data,
            } => {
                let mut node = Node::new_path("Vetor", x, y, width, height, path_data);
                node.page_id = Some(self.active_page.clone());
                let nid = node.id.clone();
                self.apply_ops(&[Operation::CreateNode { node }], "Criar caminho vetorial");
                self.selected.clear();
                self.selected.insert(nid);
                self.tool = CanvasTool::Select;
                self.sync_inspector();
            }
            CanvasEvent::StartInlineEdit(id) => {
                self.inline_editing = Some(id);
                self.sync_inspector();
            }
            CanvasEvent::StartVectorEdit(id) => {
                self.vector_editing = Some(id);
            }
            CanvasEvent::ConnectPrototype {
                source_id,
                target_frame_id,
            } => {
                let mut list = self.document.interactions.clone();
                list.push(Interaction {
                    id: new_id(),
                    source_id,
                    trigger: TriggerType::Click,
                    action: ActionType::Navigate,
                    target_id: Some(target_frame_id),
                    animation_id: None,
                    transition: None,
                    key: None,
                    delay: None,
                    condition: None,
                    set_variable: None,
                    target_variant: None,
                });
                self.apply_ops(
                    &[Operation::SetProjectData {
                        field: "interactions".into(),
                        value: serde_json::to_value(list).unwrap(),
                    }],
                    "Conectar protótipo",
                );
            }
            CanvasEvent::AddCommentAt { node_id } => {
                if let Some(nid) = node_id {
                    self.selected.clear();
                    self.selected.insert(nid);
                    self.sync_inspector();
                }
                self.status = "Digite seu comentário no inspetor à direita".into();
            }
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let top_bar = self.view_top_bar();
        let left_panel = self.view_left_sidebar();
        let center = self.view_center_canvas();
        let right_panel = self.view_right_inspector();

        let main_row = row![left_panel, center, right_panel]
            .width(Length::Fill)
            .height(Length::Fill);

        let status_bar = container(
            row![
                text(&self.status).size(11),
                space::horizontal(),
                text(format!(
                    "Zoom {:.0}%  |  {} nós  |  Rev {}",
                    self.camera.zoom * 100.0,
                    self.document.nodes.len(),
                    self.revision
                ))
                .size(11)
            ]
            .align_y(Alignment::Center)
            .padding([4, 12]),
        )
        .width(Length::Fill)
        .style(panel_style(self.dark_mode));

        column![top_bar, main_row, status_bar]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_top_bar(&self) -> Element<'_, Message> {
        let tools = [
            ("V", CanvasTool::Select),
            ("H", CanvasTool::Hand),
            ("F Frame", CanvasTool::Frame),
            ("R Rect", CanvasTool::Rectangle),
            ("O Elipse", CanvasTool::Ellipse),
            ("L Linha", CanvasTool::Line),
            ("→ Seta", CanvasTool::Arrow),
            ("⬡ Poly", CanvasTool::Polygon),
            ("★ Star", CanvasTool::Star),
            ("P Pen", CanvasTool::Pen),
            ("T Texto", CanvasTool::Text),
            ("💬", CanvasTool::Comment),
        ];
        let mut tool_row = Row::new().spacing(4).align_y(Alignment::Center);
        for (label, t) in tools {
            tool_row = tool_row.push(
                button(text(label).size(12))
                    .padding([5, 8])
                    .style(tool_button_style(self.tool == t))
                    .on_press(Message::SelectTool(t)),
            );
        }

        let modes = [
            ("Design", StudioMode::Design),
            ("Prototype", StudioMode::Prototype),
            ("Dev", StudioMode::Dev),
            ("Motion", StudioMode::Motion),
        ];
        let mut mode_row = Row::new().spacing(4).align_y(Alignment::Center);
        for (label, m) in modes {
            mode_row = mode_row.push(
                button(text(label).size(12))
                    .padding([5, 10])
                    .style(tool_button_style(self.mode == m))
                    .on_press(Message::SelectMode(m)),
            );
        }

        let actions = row![
            button(text("↶").size(13))
                .padding([5, 8])
                .on_press_maybe(self.history.can_undo().then_some(Message::Undo)),
            button(text("↷").size(13))
                .padding([5, 8])
                .on_press_maybe(self.history.can_redo().then_some(Message::Redo)),
            button(text("▶ Preview").size(12))
                .padding([5, 10])
                .style(tool_button_style(self.proto_preview.is_some()))
                .on_press(Message::OpenProtoPreview),
            button(text("Salvar .imhotep").size(12))
                .padding([5, 9])
                .on_press(Message::SaveImhotepFile),
            button(text(if self.dark_mode { "☀" } else { "🌙" }).size(12))
                .padding([5, 8])
                .on_press(Message::ToggleDarkTheme),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        container(
            row![tool_row, space::horizontal(), mode_row, space::horizontal(), actions]
                .padding([6, 10])
                .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .style(panel_style(self.dark_mode))
        .into()
    }

    fn view_left_sidebar(&self) -> Element<'_, Message> {
        let tabs = row![
            button(text("Camadas").size(12))
                .padding([5, 8])
                .style(tool_button_style(self.sidebar_tab == SidebarTab::Layers))
                .on_press(Message::SelectSidebarTab(SidebarTab::Layers)),
            button(text("Assets").size(12))
                .padding([5, 8])
                .style(tool_button_style(self.sidebar_tab == SidebarTab::Assets))
                .on_press(Message::SelectSidebarTab(SidebarTab::Assets)),
            button(text("Tokens").size(12))
                .padding([5, 8])
                .style(tool_button_style(self.sidebar_tab == SidebarTab::Tokens))
                .on_press(Message::SelectSidebarTab(SidebarTab::Tokens)),
        ]
        .spacing(4);

        let mut content = Column::new().spacing(6);

        // Projects quick switcher
        content = content.push(
            row![
                text("Projetos").size(11),
                space::horizontal(),
                button(text("+").size(11))
                    .padding([2, 6])
                    .on_press(Message::NewProject)
            ]
            .align_y(Alignment::Center),
        );
        for p in self.projects.iter().take(4) {
            let active = p.id == self.project_id;
            content = content.push(
                button(text(&p.name).size(12))
                    .width(Length::Fill)
                    .padding([4, 8])
                    .style(tool_button_style(active))
                    .on_press(Message::SwitchProject(p.id.clone())),
            );
        }
        content = content.push(rule::horizontal(1));

        match self.sidebar_tab {
            SidebarTab::Layers => {
                // Pages
                content = content.push(
                    row![
                        text("Páginas").size(11),
                        space::horizontal(),
                        button(text("+").size(11))
                            .padding([2, 6])
                            .on_press(Message::AddPage)
                    ]
                    .align_y(Alignment::Center),
                );
                for pg in &self.document.pages {
                    let active = pg.id == self.active_page;
                    content = content.push(
                        button(text(&pg.name).size(12))
                            .width(Length::Fill)
                            .padding([4, 8])
                            .style(tool_button_style(active))
                            .on_press(Message::SelectPage(pg.id.clone())),
                    );
                }
                content = content.push(rule::horizontal(1));
                content = content.push(text("Árvore de Camadas").size(11));

                let roots: Vec<&Node> = self
                    .document
                    .nodes
                    .iter()
                    .filter(|n| {
                        n.parent_id.is_none()
                            && n.page_id.as_deref().unwrap_or("page-1") == self.active_page
                    })
                    .collect();
                for root in roots {
                    content = self.push_layer_tree(content, root, 0);
                }
            }
            SidebarTab::Assets => {
                content = content.push(text("Componentes do Projeto").size(11));
                let comps: Vec<&Node> = self
                    .document
                    .nodes
                    .iter()
                    .filter(|n| n.component_main == Some(true))
                    .collect();
                if comps.is_empty() {
                    content = content.push(
                        text("Selecione um Frame e clique em 'Criar Componente'.").size(11),
                    );
                }
                for c in comps {
                    content = content.push(
                        row![
                            text(format!("❖ {}", c.name)).size(12),
                            space::horizontal(),
                            button(text("+ Usar").size(11))
                                .padding([3, 7])
                                .on_press(Message::InstantiateComponent(c.id.clone()))
                        ]
                        .align_y(Alignment::Center),
                    );
                }
            }
            SidebarTab::Tokens => {
                content = content.push(text("Temas / Modos").size(11));
                if let Some(studio) = &self.document.studio {
                    let mut trow = Row::new().spacing(4);
                    for th in &studio.themes {
                        let active = self.document.active_mode.as_deref() == Some(th.id.as_str());
                        trow = trow.push(
                            button(text(&th.id).size(11))
                                .padding([4, 8])
                                .style(tool_button_style(active))
                                .on_press(Message::ApplyThemeMode(th.id.clone())),
                        );
                    }
                    content = content.push(trow);
                }
                content = content.push(rule::horizontal(1));
                content = content.push(text("Variáveis & Tokens").size(11));
                for tok in &self.document.tokens {
                    content = content.push(
                        row![
                            text(format!("${}", tok.id)).size(12),
                            space::horizontal(),
                            text(tok.value.to_string().trim_matches('"').to_string()).size(11),
                        ]
                        .align_y(Alignment::Center),
                    );
                }
            }
        }

        container(
            column![tabs, rule::horizontal(1), scrollable(content).height(Length::Fill)]
                .spacing(8)
                .padding(8),
        )
        .width(Length::Fixed(245.0))
        .height(Length::Fill)
        .style(panel_style(self.dark_mode))
        .into()
    }

    fn push_layer_tree<'a>(
        &'a self,
        mut col: Column<'a, Message>,
        node: &'a Node,
        depth: usize,
    ) -> Column<'a, Message> {
        let icon = match node.node_type {
            NodeType::Frame => {
                if node.component_main == Some(true) {
                    "❖"
                } else {
                    "#"
                }
            }
            NodeType::Rectangle => "▭",
            NodeType::Ellipse => "○",
            NodeType::Text => "T",
            NodeType::Path => "✎",
            NodeType::Star => "★",
            NodeType::Polygon => "⬡",
            NodeType::Line => "╱",
            NodeType::Arrow => "→",
            NodeType::Icon => "◎",
            NodeType::Image => "▣",
        };
        let selected = self.selected.contains(&node.id);
        let indent = "  ".repeat(depth);
        let label = format!("{indent}{icon} {}", node.name);

        let r = row![
            button(text(label).size(12))
                .width(Length::Fill)
                .padding([3, 6])
                .style(tool_button_style(selected))
                .on_press(Message::SelectLayer(node.id.clone())),
            button(text(if node.visible { "👁" } else { "·" }).size(11))
                .padding([2, 4])
                .on_press(Message::ToggleVisible(node.id.clone())),
            button(text(if node.locked { "🔒" } else { "·" }).size(11))
                .padding([2, 4])
                .on_press(Message::ToggleLock(node.id.clone())),
        ]
        .spacing(2)
        .align_y(Alignment::Center);

        col = col.push(r);

        for child in self.document.children_of(&node.id) {
            col = self.push_layer_tree(col, child, depth + 1);
        }
        col
    }

    fn view_center_canvas(&self) -> Element<'_, Message> {
        // Prototype Interactive Preview overlay
        if let Some(proto) = &self.proto_preview {
            let active_id = proto.active_frame_id.as_deref().unwrap_or("");
            let active_name = self
                .document
                .node(active_id)
                .map(|n| n.name.as_str())
                .unwrap_or("Sem frame");
            let mut interactables = Column::new().spacing(8);
            for inter in &self.document.interactions {
                if let Some(src) = self.document.node(&inter.source_id) {
                    interactables = interactables.push(
                        button(text(format!(
                            "Clique em '{}' → {:?}",
                            src.name, inter.action
                        )))
                        .padding([8, 14])
                        .on_press(Message::ProtoTriggerClick(src.id.clone())),
                    );
                }
            }
            return container(
                column![
                    row![
                        text(format!("Protótipo Nativo — Tela ativa: {active_name}")).size(15),
                        space::horizontal(),
                        button(text("← Voltar")).on_press(Message::ProtoBack),
                        button(text("✕ Fechar")).on_press(Message::CloseProtoPreview),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    rule::horizontal(1),
                    text("Interações disponíveis nesta tela:").size(12),
                    interactables,
                ]
                .spacing(12)
                .padding(20),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .style(panel_style(self.dark_mode))
            .into();
        }

        let props = CanvasProps {
            document: Arc::clone(&self.document),
            layout: Arc::clone(&self.layout),
            active_page: self.active_page.clone(),
            selected: self.selected.clone(),
            hovered: self.hovered.clone(),
            tool: self.tool,
            mode: self.mode,
            camera: self.camera,
            show_grid: self.show_grid,
            show_rulers: self.show_rulers,
            snap_to_grid: self.snap_to_grid,
            dark_canvas: self.dark_mode,
            inline_editing: self.inline_editing.clone(),
            vector_editing: self.vector_editing.clone(),
            animation_time_ms: self.motion_time_ms,
            alt_pressed: self.alt_pressed,
        };

        let mut bottom_bar = Row::new().spacing(6).align_y(Alignment::Center);
        if self.selected.len() >= 2 {
            bottom_bar = bottom_bar
                .push(button(text("União").size(11)).padding([4, 8]).on_press(Message::BooleanOp(BooleanKind::Union)))
                .push(button(text("Subtrair").size(11)).padding([4, 8]).on_press(Message::BooleanOp(BooleanKind::Subtract)))
                .push(button(text("Interseção").size(11)).padding([4, 8]).on_press(Message::BooleanOp(BooleanKind::Intersect)))
                .push(button(text("Excluir").size(11)).padding([4, 8]).on_press(Message::BooleanOp(BooleanKind::Exclude)))
                .push(button(text("⫷").size(11)).padding([4, 6]).on_press(Message::AlignSelected(AlignAxis::Left)))
                .push(button(text("⫶").size(11)).padding([4, 6]).on_press(Message::AlignSelected(AlignAxis::CenterX)))
                .push(button(text("⫸").size(11)).padding([4, 6]).on_press(Message::AlignSelected(AlignAxis::Right)))
                .push(button(text("⊤").size(11)).padding([4, 6]).on_press(Message::AlignSelected(AlignAxis::Top)))
                .push(button(text("⊟").size(11)).padding([4, 6]).on_press(Message::AlignSelected(AlignAxis::CenterY)))
                .push(button(text("⊥").size(11)).padding([4, 6]).on_press(Message::AlignSelected(AlignAxis::Bottom)));
        }
        bottom_bar = bottom_bar
            .push(
                button(text("Grade").size(11))
                    .padding([4, 8])
                    .style(tool_button_style(self.show_grid))
                    .on_press(Message::ToggleGrid),
            )
            .push(
                button(text("Réguas").size(11))
                    .padding([4, 8])
                    .style(tool_button_style(self.show_rulers))
                    .on_press(Message::ToggleRulers),
            )
            .push(
                button(text("Snap").size(11))
                    .padding([4, 8])
                    .style(tool_button_style(self.snap_to_grid))
                    .on_press(Message::ToggleSnap),
            )
            .push(button(text("−").size(12)).padding([4, 8]).on_press(Message::ZoomOut))
            .push(
                button(text(format!("{:.0}%", self.camera.zoom * 100.0)).size(11))
                    .padding([4, 8])
                    .on_press(Message::ZoomFit),
            )
            .push(button(text("+").size(12)).padding([4, 8]).on_press(Message::ZoomIn));

        let mut stack_col = Column::new().width(Length::Fill).height(Length::Fill);

        if let Some(edit_id) = &self.inline_editing {
            if self.document.node(edit_id).is_some() {
                stack_col = stack_col.push(
                    container(
                        row![
                            text("Editar texto inline:").size(12),
                            text_input("Conteúdo do texto", &self.insp_text)
                                .on_input(Message::EditText)
                                .width(Length::Fill),
                        ]
                        .spacing(8)
                        .padding([6, 12])
                        .align_y(Alignment::Center),
                    )
                    .style(panel_style(self.dark_mode)),
                );
            }
        }

        stack_col = stack_col.push(design_canvas(props, Message::Canvas));

        if self.mode == StudioMode::Motion {
            stack_col = stack_col.push(
                container(
                    row![
                        button(text(if self.motion_playing { "⏸ Pausar" } else { "▶ Tocar" }).size(12))
                            .padding([4, 10])
                            .on_press(Message::ToggleMotionPlay),
                        slider(0.0..=2000.0, self.motion_time_ms as f32, Message::ScrubMotion)
                            .width(Length::Fill),
                        text(format!("{:.0} ms", self.motion_time_ms)).size(11),
                    ]
                    .spacing(10)
                    .padding([8, 12])
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .style(panel_style(self.dark_mode)),
            );
        }

        stack_col = stack_col.push(
            container(bottom_bar)
                .padding([6, 12])
                .center_x(Length::Fill)
                .style(floating_bar_style(self.dark_mode)),
        );

        stack_col.into()
    }

    fn view_right_inspector(&self) -> Element<'_, Message> {
        let mut col = Column::new().spacing(8).padding(10);

        match self.mode {
            StudioMode::Design => {
                if let Some(n) = self.primary_selected() {
                    col = col
                        .push(text(format!("Camada ({:?})", n.node_type)).size(12))
                        .push(text_input("Nome", &self.insp_name).on_input(Message::EditName))
                        .push(
                            row![
                                text("X").size(11),
                                text_input("X", &self.insp_x).on_input(Message::EditX),
                                text("Y").size(11),
                                text_input("Y", &self.insp_y).on_input(Message::EditY),
                            ]
                            .spacing(4)
                            .align_y(Alignment::Center),
                        )
                        .push(
                            row![
                                text("W").size(11),
                                text_input("W", &self.insp_w).on_input(Message::EditW),
                                text("H").size(11),
                                text_input("H", &self.insp_h).on_input(Message::EditH),
                            ]
                            .spacing(4)
                            .align_y(Alignment::Center),
                        )
                        .push(
                            row![
                                text("Rot°").size(11),
                                text_input("0", &self.insp_rot).on_input(Message::EditRotation),
                                text("Raio").size(11),
                                text_input("0", &self.insp_radius).on_input(Message::EditRadius),
                            ]
                            .spacing(4)
                            .align_y(Alignment::Center),
                        )
                        .push(rule::horizontal(1))
                        .push(text("Aparência & Estilo").size(12))
                        .push(
                            row![
                                text("Fill").size(11),
                                text_input("#565BFF", &self.insp_fill).on_input(Message::EditFill),
                                button(text("Grad").size(10))
                                    .padding([3, 6])
                                    .on_press(Message::AddGradientFill),
                            ]
                            .spacing(4)
                            .align_y(Alignment::Center),
                        )
                        .push(
                            row![
                                text("Stroke").size(11),
                                text_input("none", &self.insp_stroke).on_input(Message::EditStroke),
                                text_input("1", &self.insp_stroke_w)
                                    .on_input(Message::EditStrokeWidth)
                                    .width(Length::Fixed(42.0)),
                            ]
                            .spacing(4)
                            .align_y(Alignment::Center),
                        )
                        .push(
                            row![
                                text(format!("Opacidade {:.0}%", n.opacity.unwrap_or(1.0) * 100.0))
                                    .size(11),
                                slider(
                                    0.0..=1.0,
                                    n.opacity.unwrap_or(1.0) as f32,
                                    Message::EditOpacity
                                )
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center),
                        )
                        .push(
                            row![
                                button(text("Sombra").size(11))
                                    .padding([4, 8])
                                    .on_press(Message::AddDropShadow),
                                button(text(format!("Blend: {:?}", n.blend_mode)).size(11))
                                    .padding([4, 8])
                                    .on_press(Message::CycleBlendMode),
                            ]
                            .spacing(6),
                        )
                        .push(checkbox(n.is_mask).label("Usar como Máscara").on_toggle(Message::ToggleMask));

                    if n.node_type == NodeType::Text {
                        col = col
                            .push(rule::horizontal(1))
                            .push(text("Tipografia").size(12))
                            .push(text_input("Texto", &self.insp_text).on_input(Message::EditText))
                            .push(
                                row![
                                    text("Tamanho").size(11),
                                    text_input("16", &self.insp_font_size)
                                        .on_input(Message::EditFontSize),
                                ]
                                .spacing(6)
                                .align_y(Alignment::Center),
                            );
                    }

                    if n.node_type == NodeType::Frame {
                        let cur_layout = n.layout.unwrap_or(LayoutMode::None);
                        col = col
                            .push(rule::horizontal(1))
                            .push(text("Auto Layout (Taffy)").size(12))
                            .push(
                                row![
                                    button(text("Livre").size(11))
                                        .style(tool_button_style(cur_layout == LayoutMode::None))
                                        .on_press(Message::SetLayout(LayoutMode::None)),
                                    button(text("Linha").size(11))
                                        .style(tool_button_style(cur_layout == LayoutMode::Horizontal))
                                        .on_press(Message::SetLayout(LayoutMode::Horizontal)),
                                    button(text("Coluna").size(11))
                                        .style(tool_button_style(cur_layout == LayoutMode::Vertical))
                                        .on_press(Message::SetLayout(LayoutMode::Vertical)),
                                    button(text("Grid").size(11))
                                        .style(tool_button_style(cur_layout == LayoutMode::Grid))
                                        .on_press(Message::SetLayout(LayoutMode::Grid)),
                                ]
                                .spacing(4),
                            )
                            .push(
                                row![
                                    text("Gap").size(11),
                                    text_input("0", &self.insp_gap).on_input(Message::EditGap),
                                    text("Pad").size(11),
                                    text_input("0", &self.insp_padding)
                                        .on_input(Message::EditPadding),
                                ]
                                .spacing(4)
                                .align_y(Alignment::Center),
                            )
                            .push(
                                row![
                                    checkbox(n.clip == Some(true))
                                        .label("Clip")
                                        .on_toggle(Message::ToggleClip),
                                    checkbox(n.wrap == Some(true))
                                        .label("Wrap")
                                        .on_toggle(Message::ToggleWrap),
                                ]
                                .spacing(10),
                            )
                            .push(
                                button(text("❖ Criar Componente").size(11))
                                    .padding([5, 10])
                                    .on_press(Message::CreateComponent),
                            );
                    }

                    // Constraints
                    let c = n.constraints.unwrap_or_default();
                    col = col
                        .push(rule::horizontal(1))
                        .push(text("Constraints").size(12))
                        .push(
                            row![
                                button(text("L").size(10))
                                    .style(tool_button_style(c.horizontal == HorizontalConstraint::Left))
                                    .on_press(Message::SetConstraintH(HorizontalConstraint::Left)),
                                button(text("C").size(10))
                                    .style(tool_button_style(c.horizontal == HorizontalConstraint::Center))
                                    .on_press(Message::SetConstraintH(HorizontalConstraint::Center)),
                                button(text("R").size(10))
                                    .style(tool_button_style(c.horizontal == HorizontalConstraint::Right))
                                    .on_press(Message::SetConstraintH(HorizontalConstraint::Right)),
                                button(text("↔").size(10))
                                    .style(tool_button_style(c.horizontal == HorizontalConstraint::Stretch))
                                    .on_press(Message::SetConstraintH(HorizontalConstraint::Stretch)),
                            ]
                            .spacing(4),
                        )
                        .push(
                            row![
                                button(text("T").size(10))
                                    .style(tool_button_style(c.vertical == VerticalConstraint::Top))
                                    .on_press(Message::SetConstraintV(VerticalConstraint::Top)),
                                button(text("M").size(10))
                                    .style(tool_button_style(c.vertical == VerticalConstraint::Center))
                                    .on_press(Message::SetConstraintV(VerticalConstraint::Center)),
                                button(text("B").size(10))
                                    .style(tool_button_style(c.vertical == VerticalConstraint::Bottom))
                                    .on_press(Message::SetConstraintV(VerticalConstraint::Bottom)),
                                button(text("↕").size(10))
                                    .style(tool_button_style(c.vertical == VerticalConstraint::Stretch))
                                    .on_press(Message::SetConstraintV(VerticalConstraint::Stretch)),
                            ]
                            .spacing(4),
                        );

                    // Comments section
                    col = col
                        .push(rule::horizontal(1))
                        .push(text("Comentários").size(12))
                        .push(
                            row![
                                text_input("Adicionar comentário...", &self.comment_draft)
                                    .on_input(Message::CommentDraftChanged),
                                button(text("+").size(11))
                                    .padding([4, 8])
                                    .on_press(Message::SubmitComment),
                            ]
                            .spacing(4),
                        );
                    if let Some(studio) = &self.document.studio {
                        for cm in studio
                            .comments
                            .iter()
                            .filter(|c| c.node_id.as_deref() == Some(n.id.as_str()))
                        {
                            col = col.push(text(format!("{}: {}", cm.author, cm.text)).size(11));
                        }
                    }

                    col = col
                        .push(rule::horizontal(1))
                        .push(
                            button(text("Excluir camada (Del)").size(11))
                                .padding([5, 10])
                                .on_press(Message::DeleteSelected),
                        );
                } else {
                    col = col
                        .push(text("Nenhuma camada selecionada").size(12))
                        .push(text("Clique em um elemento no canvas ou use F/R/O/P/T para criar.").size(11));
                }
            }
            StudioMode::Prototype => {
                col = col
                    .push(text("Modo Protótipo").size(13))
                    .push(text("Arraste de qualquer camada até outro Frame no canvas para conectar.").size(11))
                    .push(
                        button(text("▶ Abrir Preview Nativo").size(12))
                            .padding([6, 12])
                            .on_press(Message::OpenProtoPreview),
                    )
                    .push(rule::horizontal(1))
                    .push(text(format!("Interações ({})", self.document.interactions.len())).size(12));
                for inter in &self.document.interactions {
                    let src = self
                        .document
                        .node(&inter.source_id)
                        .map(|n| n.name.as_str())
                        .unwrap_or(&inter.source_id);
                    let dst = inter
                        .target_id
                        .as_deref()
                        .and_then(|t| self.document.node(t))
                        .map(|n| n.name.as_str())
                        .unwrap_or("-");
                    col = col.push(
                        text(format!("• {src} ({:?}) → {dst}", inter.trigger)).size(11),
                    );
                }
            }
            StudioMode::Dev => {
                col = col
                    .push(text("Dev Mode (Alt + hover p/ medidas)").size(13))
                    .push(
                        row![
                            button(text("PNG @1x").size(10)).on_press(Message::ExportAsset("png1x")),
                            button(text("PNG @2x").size(10)).on_press(Message::ExportAsset("png2x")),
                            button(text("SVG").size(10)).on_press(Message::ExportAsset("svg")),
                        ]
                        .spacing(4),
                    )
                    .push(
                        row![
                            button(text("HTML").size(10)).on_press(Message::ExportAsset("html")),
                            button(text("React").size(10)).on_press(Message::ExportAsset("react")),
                            button(text("Tailwind").size(10)).on_press(Message::ExportAsset("tailwind")),
                        ]
                        .spacing(4),
                    )
                    .push(rule::horizontal(1));

                if let Some(n) = self.primary_selected() {
                    col = col
                        .push(text("CSS").size(12))
                        .push(text(node_css(&self.document, n)).size(11))
                        .push(rule::horizontal(1))
                        .push(text("Tailwind").size(12))
                        .push(text(node_tailwind_classes(&self.document, n)).size(11))
                        .push(rule::horizontal(1))
                        .push(text("React TSX").size(12))
                        .push(text(node_react_snippet(&self.document, n, true)).size(10));
                }

                let lint = lint_design(&self.document);
                col = col.push(rule::horizontal(1)).push(
                    text(format!(
                        "Lint WCAG: {} erros, {} avisos",
                        lint.counts.error, lint.counts.warn
                    ))
                    .size(12),
                );
                for issue in lint.issues.iter().take(6) {
                    col = col.push(
                        text(format!("[{}] {}: {}", issue.severity, issue.name, issue.message))
                            .size(10),
                    );
                }
            }
            StudioMode::Motion => {
                col = col
                    .push(text("Modo Motion").size(13))
                    .push(
                        text(format!(
                            "Animações ativas: {}",
                            self.document.animations.len()
                        ))
                        .size(11),
                    );
                for a in &self.document.animations {
                    col = col.push(
                        text(format!(
                            "• {} ({:.0}ms, {:?}, {} kfs)",
                            a.name,
                            a.duration,
                            a.easing,
                            a.keyframes.len()
                        ))
                        .size(11),
                    );
                }
            }
        }

        container(scrollable(col).height(Length::Fill))
            .width(Length::Fixed(290.0))
            .height(Length::Fill)
            .style(panel_style(self.dark_mode))
            .into()
    }
}
