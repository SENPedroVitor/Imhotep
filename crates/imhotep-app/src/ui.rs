use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use iced::keyboard::{self, key::Named, Key, Modifiers};
use iced::widget::{
    button, checkbox, column, container, row, rule, scrollable, slider, space, stack, text,
    text_input, Column, Row,
};
use iced::{Alignment, Element, Length, Padding, Subscription, Task, Theme};
use imhotep_canvas::{design_canvas, Camera, CanvasEvent, CanvasProps, CanvasTool, StudioMode};
use imhotep_core::geometry::BooleanKind;
use imhotep_core::prototype::PrototypeSession;
use imhotep_core::{
    apply_operations, avatar_presets, export_avatar_json, lint_design, mascot_node, new_id,
    validate_avatar_json, ActionType, AvatarProps, BlendMode, Document, Effect, GradientStop,
    HistoryStack, HorizontalConstraint, Interaction, LayoutMode, LookAt, Node, NodeType, Operation,
    Paint, TriggerType, VerticalConstraint,
};
use imhotep_export::{
    export_code, node_css, node_react_snippet, node_tailwind_classes, render_png_scaled,
    render_svg, CodeFormat,
};
use imhotep_layout::{compute_layout, ComputedRect};
use imhotep_storage::{save_imhotep, ProjectMeta, RevisionEntry, SqliteStore};
use serde_json::{json, Map};

use iced::widget::tooltip::Position;
fn hint<'a>(
    control: impl Into<Element<'a, Message>>,
    label: &'static str,
    at: Position,
) -> Element<'a, Message> {
    iced::widget::tooltip(control, text(label).size(12), at)
        .style(container::rounded_box)
        .padding(7)
        .gap(5)
        .delay(Duration::from_millis(300))
        .into()
}
use crate::icons;
use crate::theme::{
    agent_drawer_style, danger_ghost_style, field_box_style, flat_input_style, floating_rail_style,
    hairline_rule_style, header_style, icon_button_style, layer_row_style, pill_button_style,
    segmented_item_style, segmented_track_style, sidebar_style, subtle_rule_style, swatch_style,
    tab_style, Palette,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SidebarTab {
    Design,
    Components,
    Kendrick,
    Theme,
}

#[derive(Debug, Clone)]
enum Message {
    Hub(hub::HubMsg),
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
    GridCols(u32),
    ToggleAgentDrawer,
    JumpFrame(String),
    Viewport(iced::Size),
    ZoomIn,
    ZoomOut,
    ZoomFit,
    Undo,
    Redo,
    DeleteSelected,
    BooleanOp(BooleanKind),
    SeparateBoolean,
    AlignSelected(AlignAxis),
    Distribute(bool),
    RecoverLayer(i64, String),
    RepairText,
    BoldPhrase(String),
    Swap(String, String),
    CreateComponent,
    NewVariant(String),
    ResetProperties(String),
    InstantiateComponent(String),
    ApplyThemeMode(String),
    // Inspector field updates
    EditName(String),
    EditFill(String),
    EditStroke(String),
    EditStrokeWidth(String),
    EditRadius(String),
    EditRadiusSlider(f32),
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
    SetPaint(Option<Paint>),
    PaintColor(usize, String),
    AddDropShadow,
    CycleBlendMode,
    SetConstraintH(HorizontalConstraint),
    SetConstraintV(VerticalConstraint),
    // Comments
    CommentDraftChanged(String),
    SubmitComment,
    // Prototype preview
    OpenProtoPreview,
    SizePolicy(&'static str, &'static str),
    Device(u16),
    CloseProtoPreview,
    ProtoTriggerClick(String),
    ProtoBack,
    // Motion
    ToggleMotionPlay,
    ScrubMotion(f32),
    Tick,
    // File / Export / Sync
    SaveImhotepFile,
    CompareFrames,
    Compared(String, i64, (String, String), String),
    ExportAsset(&'static str),
    ReactChecked(String, i64, Result<serde_json::Value, String>),
    ImportFile(PathBuf),
    Imported(Result<String, String>),
    SwitchProject(String),
    NewProject,
    HoverLayer(Option<String>),
    RemoveEffect(String, usize),
    Shortcut(Key, Modifiers),
    KeyboardEvent(Key, Modifiers),
    CreateMascot,
    CycleMascotPreset,
    EditAvatarPath(String),
    EditEyeColor(String),
    EditEyeX(String),
    EditEyeY(String),
    EditEyeSpacing(String),
    EditEyeScale(String),
    EditAvatarDepth(String),
    EditLookX(String),
    EditLookY(String),
    CycleAvatarState,
    CycleAvatarMood,
    AvatarJsonChanged(String),
    ImportAvatarJson,
    ExportAvatarJson,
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

#[path = "hub.rs"]
mod hub;
#[path = "presence.rs"]
mod presence;
#[path = "webview.rs"]
mod webview;
struct StudioApp {
    hub: hub::Hub,
    presence: presence::Presence,
    data_dir: PathBuf,
    projects: Vec<ProjectMeta>,
    revisions: Vec<RevisionEntry>,
    project_id: String,
    revision: i64,
    document: Arc<Document>,
    layout: Arc<HashMap<String, ComputedRect>>,
    history: HistoryStack,
    active_page: String,
    selected: HashSet<String>,
    layer_hover: Option<String>,
    hovered: Option<String>,
    tool: CanvasTool,
    mode: StudioMode,
    sidebar_tab: SidebarTab,
    camera: Camera,
    dark_mode: bool,
    show_grid: bool,
    show_rulers: bool,
    snap_to_grid: bool,
    agent_drawer_open: bool,
    inline_editing: Option<String>,
    vector_editing: Option<String>,
    alt_pressed: bool,
    // Inspector string buffers
    insp_id: Option<String>,
    insp_name: String,
    insp_fill: String,
    paint_colors: Vec<String>,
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
    insp_avatar_path: String,
    insp_eye_color: String,
    insp_eye_x: String,
    insp_eye_y: String,
    insp_eye_spacing: String,
    insp_eye_scale: String,
    insp_depth: String,
    insp_look_x: String,
    insp_look_y: String,
    avatar_json_draft: String,
    mascot_preset: usize,
    comment_draft: String,
    // Motion & Prototype
    motion_playing: bool,
    motion_time_ms: f64,
    proto_preview: Option<PrototypeSession>,
    device_width: u16,
    react_report: Option<String>,
    comparison: Option<(String, i64, (String, String), String)>,
    status: String,
}

pub fn run_studio(data_dir: PathBuf, open: Option<PathBuf>, web: Option<String>) -> iced::Result {
    iced::application(
        move || {
            let (mut app, start) = StudioApp::new(data_dir.clone());
            if let Some(url) = web.clone() {
                app.hub.launch_web(url);
            }
            let task = if let Some(file) = open.clone() {
                Task::batch([start, Task::done(Message::ImportFile(file))])
            } else {
                start
            };
            (app, task)
        },
        StudioApp::update,
        StudioApp::view,
    )
    .font(imhotep_core::fonts::INTER)
    .font(imhotep_core::fonts::MONO)
    .font(imhotep_core::fonts::EDITORIAL)
    .default_font(iced::Font::with_name("Inter"))
    .title(|app: &StudioApp| format!("Imhotep — {}", app.document.name))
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
        let revisions = store.history(&rec.id).unwrap_or_default();
        let active_page = rec
            .document
            .pages
            .first()
            .map(|p| p.id.clone())
            .unwrap_or_else(|| "page-1".into());
        let layout = Arc::new(compute_layout(&rec.document));
        let mut selected = HashSet::new();
        if let Some(first_frame) = rec
            .document
            .nodes
            .iter()
            .find(|n| n.node_type == NodeType::Frame && n.parent_id.is_none())
        {
            selected.insert(first_frame.id.clone());
        }

        let mut app = Self {
            hub: hub::Hub::new(&data_dir),
            presence: presence::Presence::new(),
            data_dir,
            projects,
            revisions,
            project_id: rec.id,
            revision: rec.revision,
            document: Arc::new(rec.document),
            layout,
            history: HistoryStack::default(),
            active_page,
            selected,
            layer_hover: None,
            hovered: None,
            tool: CanvasTool::Select,
            mode: StudioMode::Design,
            sidebar_tab: SidebarTab::Design,
            camera: Camera {
                offset_x: 72.0,
                offset_y: 48.0,
                zoom: 0.72,
            },
            dark_mode: false, // Paper alabaster light-first editorial theme
            show_grid: false,
            show_rulers: false,
            snap_to_grid: true,
            agent_drawer_open: false,
            inline_editing: None,
            vector_editing: None,
            alt_pressed: false,
            insp_id: None,
            insp_name: String::new(),
            insp_fill: String::new(),
            paint_colors: vec![],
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
            insp_avatar_path: String::new(),
            insp_eye_color: String::new(),
            insp_eye_x: String::new(),
            insp_eye_y: String::new(),
            insp_eye_spacing: String::new(),
            insp_eye_scale: String::new(),
            insp_depth: String::new(),
            insp_look_x: String::new(),
            insp_look_y: String::new(),
            avatar_json_draft: String::new(),
            mascot_preset: 0,
            comment_draft: String::new(),
            motion_playing: false,
            motion_time_ms: 0.0,
            proto_preview: None,
            device_width: 0,
            comparison: None,
            react_report: None,
            status: "MCP pronto".into(),
        };
        app.sync_inspector();
        let startup = hub::check_update(app.data_dir.clone());
        (app, startup)
    }

    fn subscription(&self) -> Subscription<Message> {
        let keys = keyboard::listen().filter_map(|ev| match ev {
            keyboard::Event::KeyPressed { key, modifiers, .. } => {
                Some(Message::KeyboardEvent(key, modifiers))
            }
            _ => None,
        });
        let agent_motion = !self.document.animations.is_empty()
            && self.presence.changed.elapsed().as_secs_f64() * 1000.
                < imhotep_core::semantic::duration(&self.document);
        let tick_ms = if self.motion_playing || self.presence.animating() || agent_motion {
            16
        } else if self
            .hub
            .cursors
            .values()
            .any(|v| v.4.elapsed().as_millis() < 400)
        {
            25
        } else {
            200
        };
        let timer = iced::time::every(Duration::from_millis(tick_ms)).map(|_| Message::Tick);
        let drops = iced::event::listen_with(|event, _, _| match event {
            iced::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left)) => {
                Some(Message::Hub(hub::HubMsg::Release))
            }
            iced::Event::Window(iced::window::Event::FileDropped(file)) => {
                Some(Message::ImportFile(file))
            }
            _ => None,
        });
        let drag = if self.hub.pressed.is_some() {
            iced::event::listen_with(|event, _, _| match event {
                iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
                    Some(Message::Hub(hub::HubMsg::Drag(position)))
                }
                _ => None,
            })
        } else {
            Subscription::none()
        };
        Subscription::batch([keys, timer, drops, drag])
    }

    fn commit_document(&mut self, next: Document, summary: &str) {
        self.history.push_snapshot((*self.document).clone());
        self.layout = Arc::new(compute_layout(&next));
        self.document = Arc::new(next);
        if let Ok(store) = SqliteStore::open(&self.data_dir) {
            match store.save_checked(
                &self.project_id,
                &self.document,
                "studio",
                summary,
                self.revision,
            ) {
                Ok(saved) => {
                    self.revision = saved.revision;
                    self.projects = store.list().unwrap_or_default();
                    self.revisions = store.history(&self.project_id).unwrap_or_default();
                    self.refresh_links();
                    self.status = summary.to_string();
                }
                Err(err) => {
                    self.status = format!("Não salvo • {err}");
                }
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
        self.paint_colors = match n.fills.first() {
            Some(Paint::MeshGradient { colors, .. }) => colors.clone(),
            Some(
                Paint::AngularGradient { stops, .. }
                | Paint::LinearGradient { stops, .. }
                | Paint::RadialGradient { stops, .. },
            ) => stops.iter().map(|s| s.color.clone()).collect(),
            Some(Paint::Solid { color, .. }) => vec![color.clone()],
            None => vec![],
        };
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
        if let Some(avatar) = &n.avatar {
            self.insp_avatar_path = avatar.body_path.clone();
            self.insp_eye_color = avatar.eye_color.clone();
            self.insp_eye_x = format!("{:.1}", avatar.eyes.x);
            self.insp_eye_y = format!("{:.1}", avatar.eyes.y);
            self.insp_eye_spacing = format!("{:.1}", avatar.eyes.spacing);
            self.insp_eye_scale = format!("{:.2}", avatar.eyes.scale);
            self.insp_depth = format!("{:.1}", avatar.depth);
            self.insp_look_x = format!("{:.2}", avatar.look_at.map(|l| l.x).unwrap_or(0.0));
            self.insp_look_y = format!("{:.2}", avatar.look_at.map(|l| l.y).unwrap_or(0.0));
            if self.insp_fill == "none" {
                self.insp_fill = avatar.color.clone();
            }
        }
    }

    fn update_selected_field(&mut self, key: &str, value: serde_json::Value) {
        let Some(id) = self.selected.iter().next().cloned() else {
            return;
        };
        let mut changes = Map::new();
        changes.insert(key.into(), value);
        self.apply_ops(
            &[Operation::UpdateNode { id, changes }],
            match key {
                "effects" => "Alterar efeitos",
                "name" => "Renomear camada",
                "text" => "Editar texto",
                "fill" => "Alterar preenchimento",
                "stroke" | "strokeWidth" => "Alterar contorno",
                "radius" => "Alterar raio",
                _ => "Editar camada",
            },
        );
    }

    fn update(&mut self, msg: Message) -> Task<Message> {
        let main = self.update_message(msg);
        if self.hub.native {
            Task::batch([main, self.hub.ensure_native()])
        } else {
            main
        }
    }

    fn update_message(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::Hub(m) => return self.hub_event(m),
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
                    "Adicionar página",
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
                    self.apply_ops(
                        &[Operation::UpdateNode { id, changes: c }],
                        "Alterar visibilidade",
                    );
                }
            }
            Message::ToggleLock(id) => {
                if let Some(n) = self.document.node(&id) {
                    let mut c = Map::new();
                    c.insert("locked".into(), json!(!n.locked));
                    self.apply_ops(
                        &[Operation::UpdateNode { id, changes: c }],
                        "Alterar bloqueio",
                    );
                }
            }
            Message::ToggleDarkTheme => self.dark_mode = !self.dark_mode,
            Message::ToggleGrid => self.show_grid = !self.show_grid,
            Message::ToggleRulers => self.show_rulers = !self.show_rulers,
            Message::GridCols(n) => self.update_selected_field("columns", json!(n)),
            Message::ToggleSnap => self.snap_to_grid = !self.snap_to_grid,
            Message::ToggleAgentDrawer => {
                self.agent_drawer_open = !self.agent_drawer_open;
                self.refresh_links();
            }
            Message::JumpFrame(id) => self.jump_frame(id),
            Message::Viewport(size) => self.presence.viewport = size,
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
                    self.camera
                        .fit_bounds(min_x, min_y, max_x, max_y, 900.0, 740.0);
                }
            }
            Message::Undo => {
                if let Some(prev) = self.history.undo((*self.document).clone()) {
                    self.layout = Arc::new(compute_layout(&prev));
                    self.document = Arc::new(prev);
                    self.sync_inspector();
                    self.status = "Desfazer".into();
                }
            }
            Message::Redo => {
                if let Some(next) = self.history.redo((*self.document).clone()) {
                    self.layout = Arc::new(compute_layout(&next));
                    self.document = Arc::new(next);
                    self.sync_inspector();
                    self.status = "Refazer".into();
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
                    self.apply_ops(&ops, "Excluir seleção");
                }
            }
            Message::SeparateBoolean => {
                if let Some(n) = self.primary_selected() {
                    let id = n.id.clone();
                    self.apply_ops(
                        &[Operation::EditBoolean {
                            id: id.clone(),
                            operation: None,
                        }],
                        "Separar formas",
                    );
                    if self.document.node(&id).is_none() {
                        self.selected.clear();
                        self.sync_inspector();
                    }
                }
            }
            Message::BooleanOp(kind) => {
                if self.selected.len() >= 2 {
                    let ids = self
                        .document
                        .nodes
                        .iter()
                        .filter(|n| self.selected.contains(&n.id))
                        .map(|n| n.id.clone())
                        .collect();
                    let new_nid = new_id();
                    self.apply_ops(
                        &[Operation::Boolean {
                            ids,
                            operation: kind,
                            id: Some(new_nid.clone()),
                            keep_originals: false,
                        }],
                        "Operação booleana",
                    );
                    if self.document.node(&new_nid).is_some() {
                        self.selected.clear();
                        self.selected.insert(new_nid);
                        self.sync_inspector();
                    }
                } else if let Some(n) = self.primary_selected() {
                    self.apply_ops(
                        &[Operation::EditBoolean {
                            id: n.id.clone(),
                            operation: Some(kind),
                        }],
                        "Recombinar formas",
                    );
                }
            }
            Message::BoldPhrase(s) => {
                if let Some(n) = self.primary_selected() {
                    let mut sem = n.semantic.clone().unwrap_or_default();
                    if s.is_empty() {
                        sem.props.remove("boldPhrase");
                    } else {
                        sem.props.insert("boldPhrase".into(), json!(s));
                    }
                    self.update_selected_field("semantic", json!(sem));
                }
            }
            Message::Swap(id, component_id) => self.apply_ops(
                &[Operation::SwitchVariant { id, component_id }],
                "Trocar variante",
            ),
            Message::RepairText => {
                let ops = imhotep_export::review::text_fixes(&self.document);
                if ops.is_empty() {
                    self.status = "Nenhuma altura de texto para corrigir".into()
                } else {
                    self.apply_ops(&ops, "Ajustar alturas de texto")
                }
            }
            Message::RecoverLayer(rev, id) => {
                let restore = || -> Result<Operation, String> {
                    let store = SqliteStore::open(&self.data_dir).map_err(|e| e.to_string())?;
                    let old = store
                        .snapshot(&self.project_id, rev)
                        .map_err(|e| e.to_string())?;
                    let n = self
                        .document
                        .node(&id)
                        .filter(|n| !n.locked)
                        .ok_or("Selecione uma camada destravada")?;
                    let historic = old
                        .node(&id)
                        .filter(|prev| prev.node_type == n.node_type)
                        .ok_or("Camada ausente nessa revisão")?;
                    let a = json!(n);
                    let b = json!(historic);
                    let mut changes = Map::new();
                    for k in a
                        .as_object()
                        .unwrap()
                        .keys()
                        .chain(b.as_object().unwrap().keys())
                    {
                        if a[k] != b[k]
                            && !matches!(
                                k.as_str(),
                                "type"
                                    | "id"
                                    | "pageId"
                                    | "parentId"
                                    | "componentId"
                                    | "componentMain"
                                    | "sourceId"
                                    | "componentSetId"
                                    | "instanceOverrides"
                            )
                        {
                            changes.insert(k.clone(), b[k].clone());
                        }
                    }
                    if changes.is_empty() {
                        return Err("A camada já está nessa versão".into());
                    }
                    Ok(Operation::UpdateNode {
                        id: id.clone(),
                        changes,
                    })
                };
                match restore() {
                    Ok(op) => self.apply_ops(&[op], "Restaurar camada da revisão"),
                    Err(e) => self.status = e,
                }
            }
            Message::Distribute(horizontal) => {
                let mut items: Vec<_> = self
                    .document
                    .nodes
                    .iter()
                    .filter(|n| self.selected.contains(&n.id))
                    .collect();
                if items.len() < 3 {
                    return Task::none();
                }
                let first = items[0];
                if items.iter().any(|n| {
                    n.locked || n.parent_id != first.parent_id || n.page_id != first.page_id
                }) || first
                    .parent_id
                    .as_ref()
                    .and_then(|p| self.document.node(p))
                    .is_some_and(|p| !matches!(p.layout, None | Some(LayoutMode::None)))
                {
                    self.status = "Selecione itens destravados de um mesmo quadro livre".into();
                    return Task::none();
                }
                let pos = |n: &Node| if horizontal { n.x } else { n.y };
                let size = |n: &Node| if horizontal { n.width } else { n.height };
                items.sort_by(|a, b| pos(a).total_cmp(&pos(b)));
                let last = *items.last().unwrap();
                let gap = (pos(last) + size(last)
                    - pos(items[0])
                    - items.iter().map(|n| size(n)).sum::<f64>())
                    / (items.len() - 1) as f64;
                let mut x = pos(items[0]) + size(items[0]) + gap;
                let mut ops = vec![];
                for n in &items[1..items.len() - 1] {
                    let mut changes = Map::new();
                    changes.insert(if horizontal { "x" } else { "y" }.into(), json!(x));
                    ops.push(Operation::UpdateNode {
                        id: n.id.clone(),
                        changes,
                    });
                    x += size(n) + gap;
                }
                self.apply_ops(&ops, "Distribuir camadas");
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
            Message::NewVariant(id) => {
                if let Some(src) = self
                    .document
                    .node(&id)
                    .filter(|n| n.component_main == Some(true))
                {
                    let set = src.component_set_id.clone().unwrap_or_else(new_id);
                    let count = self
                        .document
                        .nodes
                        .iter()
                        .filter(|n| {
                            n.component_main == Some(true)
                                && n.component_set_id.as_ref() == Some(&set)
                        })
                        .count()
                        .max(1);
                    let mut ops = vec![];
                    if src.component_set_id.is_none() {
                        let mut changes = Map::new();
                        changes.insert("componentSetId".into(), json!(set));
                        changes.insert("variant".into(), json!("Base"));
                        ops.push(Operation::UpdateNode {
                            id: id.clone(),
                            changes,
                        });
                    }
                    let right = self
                        .document
                        .nodes
                        .iter()
                        .filter(|n| {
                            n.id == id
                                || (n.component_set_id.as_ref() == Some(&set)
                                    && n.component_main == Some(true)
                                    && n.parent_id == src.parent_id)
                        })
                        .map(|n| n.x + n.width)
                        .fold(src.x + src.width, f64::max);
                    let mut queue = vec![(src.clone(), src.parent_id.clone())];
                    while let Some((mut n, parent)) = queue.pop() {
                        let old = n.id.clone();
                        n.id = new_id();
                        n.parent_id = parent;
                        if old == id {
                            n.x = right + 32.;
                            n.variant = Some(format!("Variante {}", count + 1));
                            n.component_set_id = Some(set.clone());
                        }
                        for child in self
                            .document
                            .nodes
                            .iter()
                            .rev()
                            .filter(|v| v.parent_id.as_ref() == Some(&old))
                        {
                            queue.push((child.clone(), Some(n.id.clone())))
                        }
                        ops.push(Operation::CreateNode { node: n });
                    }
                    self.apply_ops(&ops, "Criar variante");
                }
            }
            Message::ResetProperties(id) => {
                if let Some(n) = self.document.node(&id) {
                    if let Some(src) = n.source_id.as_deref().and_then(|s| self.document.node(s)) {
                        let source = json!(src);
                        let mut changes = Map::new();
                        for k in &n.instance_overrides {
                            if !matches!(
                                k.as_str(),
                                "id" | "sourceId"
                                    | "componentId"
                                    | "pageId"
                                    | "parentId"
                                    | "componentMain"
                                    | "instanceOverrides"
                            ) && !(n.component_id.is_some() && matches!(k.as_str(), "x" | "y"))
                            {
                                changes.insert(k.clone(), source[k].clone());
                            }
                        }
                        changes.insert("instanceOverrides".into(), json!([]));
                        self.apply_ops(
                            &[Operation::UpdateNode { id, changes }],
                            "Restaurar propriedades",
                        );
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
                    "Inserir componente",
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
                    if self
                        .primary_selected()
                        .is_some_and(|n| n.node_type == NodeType::Avatar)
                    {
                        self.update_avatar(|props| props.color = v.clone());
                        self.update_selected_field("fill", json!(v));
                    } else {
                        self.update_selected_field("fill", json!(v));
                    }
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
            Message::EditRadiusSlider(v) => {
                let r = v.round();
                self.insp_radius = format!("{r:.0}");
                self.update_selected_field("radius", json!(r as f64));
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
            Message::PaintColor(i, value) => {
                if let Some(input) = self.paint_colors.get_mut(i) {
                    *input = value.clone();
                    if imhotep_core::parse_hex_color(&value).is_some() {
                        let mut paints = self
                            .primary_selected()
                            .map(|n| n.fills.clone())
                            .unwrap_or_default();
                        let slot = match paints.first_mut() {
                            Some(Paint::MeshGradient { colors, .. }) => colors.get_mut(i),
                            Some(
                                Paint::AngularGradient { stops, .. }
                                | Paint::LinearGradient { stops, .. }
                                | Paint::RadialGradient { stops, .. },
                            ) => stops.get_mut(i).map(|s| &mut s.color),
                            Some(Paint::Solid { color, .. }) if i == 0 => Some(color),
                            _ => None,
                        };
                        if let Some(color) = slot {
                            *color = value;
                            self.update_selected_field("fills", json!(paints));
                        }
                    }
                }
            }
            Message::SetPaint(fill) => {
                self.update_selected_field("fills", json!(fill.into_iter().collect::<Vec<_>>()))
            }
            Message::AddGradientFill => {
                let grad = vec![Paint::LinearGradient {
                    angle: 135.0,
                    stops: vec![
                        GradientStop {
                            offset: 0.0,
                            color: "#1D6CF2".into(),
                        },
                        GradientStop {
                            offset: 1.0,
                            color: "#7C3AED".into(),
                        },
                    ],
                    opacity: 1.0,
                    visible: true,
                }];
                self.update_selected_field("fills", serde_json::to_value(grad).unwrap());
            }
            Message::RemoveEffect(id, index) => {
                if let Some(n) = self
                    .primary_selected()
                    .filter(|n| n.id == id && index < n.effects.len())
                {
                    let mut effects = n.effects.clone();
                    effects.remove(index);
                    self.update_selected_field("effects", json!(effects));
                }
            }
            Message::AddDropShadow => {
                let Some(n) = self.primary_selected() else {
                    return Task::none();
                };
                let mut eff = n.effects.clone();
                eff.push(Effect::DropShadow {
                    x: 0.0,
                    y: 12.0,
                    blur: 28.0,
                    spread: 0.0,
                    color: "#0F172A24".into(),
                    visible: true,
                });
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
                        "Adicionar comentário",
                    );
                }
            }
            Message::SizePolicy(axis, mode) => {
                if let Some(n) = self.primary_selected() {
                    let mut sem = n.semantic.clone().unwrap_or_default();
                    sem.layout.insert(axis.into(), json!(mode));
                    self.update_selected_field("semantic", json!(sem));
                }
            }
            Message::Device(w) => self.device_width = w,
            Message::OpenProtoPreview => {
                let start = self
                    .primary_selected()
                    .filter(|n| n.node_type == NodeType::Frame)
                    .map(|n| n.id.as_str());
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
                self.hub_tick();
                if let Some(id) = self.hub.imported.take() {
                    return self.update(Message::SwitchProject(id));
                }
                self.presence.tick();
                if self.motion_playing {
                    self.motion_time_ms = (self.motion_time_ms + 16.)
                        % imhotep_core::semantic::duration(&self.document);
                }
                if self.hub.poll.elapsed().as_millis() < 350 {
                    return Task::none();
                }

                if let Ok(store) = SqliteStore::open(&self.data_dir) {
                    self.hub.poll = std::time::Instant::now();
                    if let Ok(list) = store.list() {
                        self.projects = list;
                    }
                    self.hub.previews(&store, &self.projects);
                    if !self
                        .projects
                        .iter()
                        .any(|p| p.id == self.project_id && p.revision > self.revision)
                    {
                        return Task::none();
                    }
                    if let Ok(rec) = store.get(&self.project_id) {
                        if rec.revision > self.revision {
                            let edited = rec
                                .document
                                .nodes
                                .iter()
                                .rev()
                                .find(|n| self.document.node(&n.id) != Some(*n))
                                .map(|n| n.id.clone());
                            self.history.clear();
                            self.revision = rec.revision;
                            self.layout = Arc::new(compute_layout(&rec.document));
                            self.document = Arc::new(rec.document);
                            self.revisions = store.history(&self.project_id).unwrap_or_default();
                            self.refresh_links();
                            self.sync_inspector();
                            if let Some((r, entry)) = edited
                                .and_then(|id| self.layout.get(&id))
                                .zip(self.revisions.first())
                            {
                                self.hub.cursor(entry.author.clone(), r);
                            }
                            self.status = format!("Sincronizado · rev. {}", self.revision);
                        }
                    }
                }
            }
            Message::SaveImhotepFile => {
                let out_dir = self.data_dir.join("exports");
                let path =
                    out_dir.join(format!("{}.imhotep", self.document.name.replace(' ', "_")));
                match save_imhotep(&self.document, &path) {
                    Ok(()) => self.status = format!("Salvo em {}", path.display()),
                    Err(e) => self.status = format!("Erro ao salvar • {e}"),
                }
            }
            Message::CompareFrames => {
                let Some(pair) = self.frame_pair() else {
                    return Task::none();
                };
                let doc = Arc::clone(&self.document);
                let project = self.project_id.clone();
                let rev = self.revision;
                self.comparison = None;
                self.status = "Comparando quadros…".into();
                return Task::perform(
                    async move {
                        let result = match imhotep_export::compare_frames(&doc, &pair.0, &pair.1) {
                            Ok(report) => format!(
                            "SSIM   {:.5}\nPixels diferentes   {}\nSuavização estimada   {} px{}",
                            report["strict"]["ssim"].as_f64().unwrap_or_default(),
                            report["strict"]["mismatched"],
                            report["antialias"]["aa_pixels"],
                            if report["strict"]["size_mismatch"] == true {
                                "\nOs quadros têm tamanhos diferentes."
                            } else { "" }
                        ),
                            Err(e) => e,
                        };
                        (project, rev, pair, result)
                    },
                    |(p, r, ids, result)| Message::Compared(p, r, ids, result),
                );
            }
            Message::Compared(project, rev, ids, result) => {
                if project == self.project_id && rev == self.revision {
                    self.status = "Desigma · resultado no inspetor".into();
                    self.comparison = Some((project, rev, ids, result));
                }
            }
            Message::ExportAsset("verified") => {
                let Some(frame) = self
                    .primary_selected()
                    .filter(|n| n.parent_id.is_none() && n.node_type == NodeType::Frame)
                else {
                    self.react_report = Some("Selecione um quadro raiz.".into());
                    return Task::none();
                };
                let id = frame.id.clone();
                let project = self.project_id.clone();
                let revision = self.revision;
                let widths: Vec<_> = [390, 768]
                    .into_iter()
                    .filter(|n| (*n as f64) < frame.width)
                    .collect();
                let doc = Arc::clone(&self.document);
                self.react_report = Some("Comparando React e PNG no Chromium…".into());
                return Task::perform(
                    async move {
                        imhotep_mcp::verify_react(&doc, &id, &serde_json::json!(widths), true, true)
                    },
                    move |r| Message::ReactChecked(project.clone(), revision, r),
                );
            }
            Message::ReactChecked(project, rev, result) => {
                if project != self.project_id || self.revision != rev {
                    self.react_report = Some("A revisão mudou. Repita a verificação.".into());
                    return Task::none();
                }
                self.react_report = Some(
                    result
                        .and_then(|mut report| {
                            let folder = self.data_dir.join("exports");
                            fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
                            let code = report["code"].take();
                            fs::write(
                                folder.join("Verified.tsx"),
                                code.as_str().ok_or("TSX ausente")?,
                            )
                            .map_err(|e| e.to_string())?;
                            fs::write(folder.join("Verified.json"), report.to_string())
                                .map_err(|e| e.to_string())?;
                            let mut summary = "exports/Verified.tsx".to_owned();
                            let mut html=String::from("<!doctype html><meta charset=utf-8><title>Imhotep · Comparação visual</title><style>body{background:#191919;color:white;font:16px system-ui;max-width:980px;margin:32px auto}img{display:block;width:100%;height:250px;background:#303030;image-rendering:pixelated}section{display:grid;gap:18px;grid-template-columns:1fr 1fr}figure{margin:0}figcaption{padding:10px}</style><h1>Diferenças no React</h1><p>Vermelho indica maior erro acumulado em cada região. A escala é relativa a cada imagem.</p>");
                            for (i,r) in report["after"].as_array().into_iter().flatten().enumerate(){
                                html.push_str(&format!("<h2>{} px</h2><section>",r["width"]));
                                for (k,label) in [("before","Antes"),("after","Depois")]{
                                    let v=&report[k][i];
                                    let src=v["heatmap"].as_str().unwrap_or("");
                                    if src.starts_with("data:image/png;base64,"){html.push_str(&format!("<figure><img src='{src}'><figcaption>{label} · {} pixels divergentes</figcaption></figure>",v["changed"]))}
                                }
                                html.push_str("</section>");
                            }
                            fs::write(folder.join("Heatmap.html"),html).map_err(|e|e.to_string())?;
                            summary.push_str(" + Heatmap.html");
                            for (i, r) in
                                report["after"].as_array().into_iter().flatten().enumerate()
                            {
                                if r["sizeMismatch"] == true {
                                    summary.push_str(&format!(
                                        "\n{} px · tamanho incompatível",
                                        r["width"]
                                    ));
                                    continue;
                                }
                                summary.push_str(&format!(
                                    "\n{} px · {} → {} divergentes",
                                    r["width"], report["before"][i]["changed"], r["changed"]
                                ));
                            }
                            Ok(summary)
                        })
                        .unwrap_or_else(|e| e),
                );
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
                    other => {
                        if let Some(fmt) = CodeFormat::parse(other) {
                            let name = match other {
                                "prototype" => "Preview.html",
                                "vue" => "Design.vue",
                                "svelte" => "Design.svelte",
                                "flutter" => "design.dart",
                                "react-native" => "DesignNative.tsx",
                                "swiftui" => "DesignReference.swift",
                                "swiftui-layers" => "Design.swift",
                                "vue-layers" => "Layers.vue",
                                "svelte-layers" => "Layers.svelte",
                                "flutter-layers" => "layers.dart",
                                "react-native-layers" => "Layers.tsx",
                                _ => "tokens.json",
                            };
                            let path = out_dir.join(name);
                            export_code(&self.document, fmt, frame_id)
                                .map_err(|e| e.to_string())
                                .and_then(|data| {
                                    fs::write(&path, data)
                                        .map(|_| path)
                                        .map_err(|e| e.to_string())
                                })
                        } else {
                            Err("Formato desconhecido".into())
                        }
                    }
                };
                match res {
                    Ok(p) => self.status = format!("Exportado para {}", p.display()),
                    Err(e) => self.status = format!("Erro ao exportar • {e}"),
                }
            }
            Message::ImportFile(file) => {
                let ext = file
                    .extension()
                    .and_then(|v| v.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if !matches!(
                    ext.as_str(),
                    "html" | "htm" | "fig" | "jam" | "imhotep" | "svg" | "pen" | "json"
                ) {
                    self.status = "Formato não reconhecido".into();
                    return Task::none();
                }
                let dir = self.data_dir.clone();
                self.status = "Importando arquivo…".into();
                return Task::perform(
                    async move {
                        crate::cli::import_file(&dir, file, None, 1280, 900)
                            .map(|r| r.id)
                            .map_err(|e| e.to_string())
                    },
                    Message::Imported,
                );
            }
            Message::Imported(result) => match result {
                Ok(id) => {
                    self.status = "Arquivo importado".into();
                    return self.update(Message::SwitchProject(id));
                }
                Err(e) => self.status = format!("Erro ao importar: {e}"),
            },
            Message::SwitchProject(pid) => {
                if let Ok(store) = SqliteStore::open(&self.data_dir) {
                    if let Ok(rec) = store.get(&pid) {
                        self.hub.screen = 0;
                        self.agent_drawer_open = false;
                        self.presence.clear();
                        self.hub.cursors.clear();
                        self.proto_preview = None;
                        self.inline_editing = None;
                        self.history.clear();
                        self.camera = Camera::default();
                        self.active_page = rec
                            .document
                            .pages
                            .first()
                            .map(|p| p.id.clone())
                            .unwrap_or_default();
                        self.project_id = rec.id;
                        self.revision = rec.revision;
                        self.revisions = store.history(&self.project_id).unwrap_or_default();
                        self.refresh_links();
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
                    let name = format!("Canvas {}", self.projects.len() + 1);
                    if let Ok(rec) = store.create(&name, None) {
                        self.projects = store.list().unwrap_or_default();
                        self.hub.screen = 0;
                        self.agent_drawer_open = false;
                        self.presence.clear();
                        self.hub.cursors.clear();
                        self.proto_preview = None;
                        self.inline_editing = None;
                        self.history.clear();
                        self.camera = Camera::default();
                        self.active_page = rec
                            .document
                            .pages
                            .first()
                            .map(|p| p.id.clone())
                            .unwrap_or_default();
                        self.project_id = rec.id;
                        self.revision = rec.revision;
                        self.revisions = store.history(&self.project_id).unwrap_or_default();
                        self.refresh_links();
                        self.layout = Arc::new(compute_layout(&rec.document));
                        self.document = Arc::new(rec.document);
                        self.selected.clear();
                        self.sync_inspector();
                    }
                }
            }
            Message::CreateMascot => self.create_mascot(None),
            Message::CycleMascotPreset => {
                let presets = avatar_presets();
                self.mascot_preset = (self.mascot_preset + 1) % presets.len();
                self.create_mascot(Some(presets[self.mascot_preset].id.clone()));
            }
            Message::EditAvatarPath(v) => {
                self.insp_avatar_path = v.clone();
                self.update_avatar(|props| props.body_path = v);
            }
            Message::EditEyeColor(v) => {
                self.insp_eye_color = v.clone();
                if imhotep_core::avatar::contract::is_avatar_color(&v) {
                    self.update_avatar(|props| props.eye_color = v);
                }
            }
            Message::EditEyeX(v) => {
                self.insp_eye_x = v.clone();
                if let Ok(n) = v.parse::<f64>() {
                    self.update_avatar(|props| props.eyes.x = n);
                }
            }
            Message::EditEyeY(v) => {
                self.insp_eye_y = v.clone();
                if let Ok(n) = v.parse::<f64>() {
                    self.update_avatar(|props| props.eyes.y = n);
                }
            }
            Message::EditEyeSpacing(v) => {
                self.insp_eye_spacing = v.clone();
                if let Ok(n) = v.parse::<f64>() {
                    self.update_avatar(|props| props.eyes.spacing = n);
                }
            }
            Message::EditEyeScale(v) => {
                self.insp_eye_scale = v.clone();
                if let Ok(n) = v.parse::<f64>() {
                    self.update_avatar(|props| props.eyes.scale = n);
                }
            }
            Message::EditAvatarDepth(v) => {
                self.insp_depth = v.clone();
                if let Ok(n) = v.parse::<f64>() {
                    self.update_avatar(|props| props.depth = n);
                }
            }
            Message::EditLookX(v) => {
                self.insp_look_x = v.clone();
                if let Ok(x) = v.parse::<f64>() {
                    let y = self.insp_look_y.parse::<f64>().unwrap_or(0.0);
                    self.update_avatar(|props| props.look_at = Some(LookAt { x, y }));
                }
            }
            Message::EditLookY(v) => {
                self.insp_look_y = v.clone();
                if let Ok(y) = v.parse::<f64>() {
                    let x = self.insp_look_x.parse::<f64>().unwrap_or(0.0);
                    self.update_avatar(|props| props.look_at = Some(LookAt { x, y }));
                }
            }
            Message::CycleAvatarState => {
                self.update_avatar(|props| props.state = props.state.cycle());
            }
            Message::CycleAvatarMood => {
                self.update_avatar(|props| props.mood = props.mood.cycle());
            }
            Message::AvatarJsonChanged(v) => self.avatar_json_draft = v,
            Message::ImportAvatarJson => self.import_avatar_json(),
            Message::ExportAvatarJson => self.export_avatar_json(),
            Message::HoverLayer(id) => self.layer_hover = id,
            Message::KeyboardEvent(key, mods) => {
                if !matches!(self.hub.screen, 0 | 2) {
                    return Task::none();
                }
                if self.inline_editing.is_some() {
                    if key == Key::Named(Named::Escape) {
                        self.inline_editing = None;
                    }
                    return Task::none();
                }
                // Even ignored shortcuts (e.g. Ctrl+Z) must not edit the canvas during text entry.
                return iced::advanced::widget::operate(
                    iced::advanced::widget::operation::focusable::count(),
                )
                .then(move |count| {
                    if count.focused.is_some() {
                        Task::none()
                    } else {
                        Task::done(Message::Shortcut(key.clone(), mods))
                    }
                });
            }
            Message::Shortcut(key, mods) => {
                if !matches!(self.hub.screen, 0 | 2) {
                    return Task::none();
                }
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
                    Key::Character("m") => {
                        let _ = self.update(Message::CreateMascot);
                    }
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

    fn update_avatar(&mut self, edit: impl FnOnce(&mut AvatarProps)) {
        let Some(node) = self.primary_selected().cloned() else {
            return;
        };
        let Some(mut props) = node.avatar.clone() else {
            return;
        };
        edit(&mut props);
        let name = node.name.clone();
        if let Err(err) = imhotep_core::avatar::validate_avatar_props(&props, &name) {
            self.status = err;
            return;
        }
        let mut changes = Map::new();
        changes.insert("avatar".into(), serde_json::to_value(&props).unwrap());
        changes.insert("pathData".into(), json!(props.body_path));
        changes.insert("fill".into(), json!(props.color));
        self.apply_ops(
            &[Operation::UpdateNode {
                id: node.id,
                changes,
            }],
            "Atualizar mascote",
        );
    }

    fn create_mascot(&mut self, preset_id: Option<String>) {
        let presets = avatar_presets();
        let def = preset_id
            .as_deref()
            .and_then(imhotep_core::preset_by_id)
            .unwrap_or_else(|| presets[self.mascot_preset % presets.len()].clone());
        let parent = self
            .primary_selected()
            .filter(|n| n.node_type == NodeType::Frame)
            .map(|n| n.id.clone());
        let mut node = mascot_node(
            &def,
            48.0,
            48.0,
            160.0,
            Some(self.active_page.clone()),
            parent,
        );
        let id = node.id.clone();
        node.name = def.name.clone();
        self.apply_ops(&[Operation::CreateNode { node }], "Criar mascote");
        self.selected.clear();
        self.selected.insert(id);
        self.sync_inspector();
        self.status = format!("Mascote {}", def.name);
    }

    fn import_avatar_json(&mut self) {
        match validate_avatar_json(&self.avatar_json_draft) {
            Ok(def) => {
                if self
                    .primary_selected()
                    .is_some_and(|n| n.node_type == NodeType::Avatar)
                {
                    let props = AvatarProps::from_definition(&def);
                    self.update_avatar(|current| {
                        let color = current.color.clone();
                        let eye = current.eye_color.clone();
                        let depth = current.depth;
                        let state = current.state;
                        let mood = current.mood;
                        let look = current.look_at;
                        *current = props;
                        current.color = color;
                        current.eye_color = eye;
                        current.depth = depth;
                        current.state = state;
                        current.mood = mood;
                        current.look_at = look;
                    });
                    if let Some(id) = self.selected.iter().next().cloned() {
                        let mut changes = Map::new();
                        changes.insert("name".into(), json!(def.name));
                        self.apply_ops(
                            &[Operation::UpdateNode { id, changes }],
                            "Renomear mascote",
                        );
                    }
                } else {
                    let parent = self
                        .primary_selected()
                        .filter(|n| n.node_type == NodeType::Frame)
                        .map(|n| n.id.clone());
                    let node = mascot_node(
                        &def,
                        48.0,
                        48.0,
                        160.0,
                        Some(self.active_page.clone()),
                        parent,
                    );
                    let id = node.id.clone();
                    self.apply_ops(&[Operation::CreateNode { node }], "Importar mascote");
                    self.selected.clear();
                    self.selected.insert(id);
                    self.sync_inspector();
                }
                self.status = format!("Importado • {}", def.name);
            }
            Err(errors) => self.status = errors.join("; "),
        }
    }

    fn export_avatar_json(&mut self) {
        let Some(node) = self.primary_selected() else {
            self.status = "Selecione um mascote para exportar".into();
            return;
        };
        let Some(props) = &node.avatar else {
            self.status = "Selecione um mascote para exportar".into();
            return;
        };
        let json = export_avatar_json(&props.definition(&node.name));
        let out_dir = self.data_dir.join("exports");
        let _ = fs::create_dir_all(&out_dir);
        let path = out_dir.join(format!("{}.avatar.json", props.definition_id));
        match fs::write(&path, json) {
            Ok(()) => self.status = format!("Exportado para {}", path.display()),
            Err(e) => self.status = format!("Erro ao exportar • {e}"),
        }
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
            self.apply_ops(&ops, "Deslocar camadas");
        }
    }

    fn handle_canvas_event(&mut self, ev: CanvasEvent) {
        match ev {
            CanvasEvent::CameraChanged(cam) => self.camera = cam,
            CanvasEvent::FinishVector(id, path) => {
                if self.document.node(&id).is_some_and(|n| !n.locked) {
                    self.apply_ops(
                        &[Operation::UpdateNode {
                            id,
                            changes: Map::from_iter([("pathData".into(), json!(path))]),
                        }],
                        "Editar curva Bézier",
                    );
                }
            }
            CanvasEvent::SelectNodes(ids) => {
                self.vector_editing = None;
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
                    self.apply_ops(&ops, "Girar camada");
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
                    CanvasTool::Frame => Node::new_frame("Quadro", x, y, width, height),
                    CanvasTool::Rectangle => Node::new_rect("Retângulo", x, y, width, height),
                    CanvasTool::Ellipse => Node::new_ellipse("Elipse", x, y, width, height),
                    CanvasTool::Line => Node::new_line("Linha", x, y, width, height),
                    CanvasTool::Arrow => Node::new_arrow("Seta", x, y, width, height),
                    CanvasTool::Polygon => Node::new_polygon("Polígono", x, y, width, height, 6),
                    CanvasTool::Star => Node::new_star("Estrela", x, y, width, height, 5, 0.45),
                    CanvasTool::Text => Node::new_text("Texto", x, y, width, height, "Digite aqui"),
                    _ => return,
                };
                node.page_id = Some(self.active_page.clone());
                let nid = node.id.clone();
                self.apply_ops(&[Operation::CreateNode { node }], "Criar camada");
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
                self.apply_ops(&[Operation::CreateNode { node }], "Criar traçado");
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
                self.status = "Comente pelo inspetor".into();
            }
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let p = Palette::for_mode(self.dark_mode);

        if !matches!(self.hub.screen, 0 | 2) {
            return self.hub_view(p);
        }
        let top_bar = self.view_header_bar(p);
        let left_panel = self.view_left_sidebar(p);
        let center = self.view_canvas_stage(p);
        let right_panel = if self.hub.screen == 2 {
            self.browser_panel(p)
        } else {
            self.view_right_inspector(p)
        };

        let workspace = row![
            left_panel,
            rule::vertical(1).style(hairline_rule_style(p)),
            center,
            rule::vertical(1).style(hairline_rule_style(p)),
            right_panel,
        ]
        .width(Length::Fill)
        .height(Length::Fill);

        column![
            top_bar,
            rule::horizontal(1).style(hairline_rule_style(p)),
            workspace,
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    /// Paper-style 40px top header bar with browser-like document tabs, sleek mode switcher,
    /// zoom pill, preview, export, and theme toggle.
    fn view_header_bar(&self, p: Palette) -> Element<'_, Message> {
        let mut tabs = Row::new().spacing(4).align_y(Alignment::Center);
        for (i, label) in [(1, "Início"), (3, "Agentes")] {
            tabs = tabs.push(
                button(text(label).size(12))
                    .padding([5, 7])
                    .style(tab_style(p, false))
                    .on_press(Message::Hub(hub::HubMsg::Go(i))),
            );
        }
        tabs = tabs.push(
            button(text("Kendrick").size(12))
                .padding([5, 7])
                .style(tab_style(p, self.sidebar_tab == SidebarTab::Kendrick))
                .on_press(Message::SelectSidebarTab(SidebarTab::Kendrick)),
        );
        for proj in self.projects.iter().filter(|p| p.id == self.project_id) {
            let active = proj.id == self.project_id;
            let tab_btn = button(
                row![
                    icons::page(12.0, if active { p.text_primary } else { p.text_muted }),
                    text(proj.name.chars().take(15).collect::<String>())
                        .font(crate::theme::EDITORIAL)
                        .size(16)
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([5, 10])
            .style(tab_style(p, active))
            .on_press(Message::SwitchProject(proj.id.clone()));
            tabs = tabs.push(tab_btn);
        }
        tabs = tabs.push(hint(
            button(icons::plus(13.0, p.text_secondary))
                .padding([5, 6])
                .style(icon_button_style(p, false))
                .on_press(Message::NewProject),
            "Novo canvas",
            Position::Bottom,
        ));

        // Mode segmented control
        let mode_items = [
            ("Design", StudioMode::Design),
            ("Protótipo", StudioMode::Prototype),
            ("Dev", StudioMode::Dev),
            ("Animação", StudioMode::Motion),
        ];
        let mut mode_row = Row::new().spacing(2).align_y(Alignment::Center);
        for (lbl, m) in mode_items {
            mode_row = mode_row.push(
                button(text(lbl).size(11.5))
                    .padding([4, 10])
                    .style(segmented_item_style(p, self.mode == m))
                    .on_press(Message::SelectMode(m)),
            );
        }
        let mode_pill = container(mode_row)
            .padding(2)
            .style(segmented_track_style(p));

        let right_actions = row![
            hint(
                button(icons::undo(
                    14.0,
                    if self.history.can_undo() {
                        p.text_secondary
                    } else {
                        p.text_muted
                    }
                ))
                .padding([5, 6])
                .style(icon_button_style(p, false))
                .on_press_maybe(self.history.can_undo().then_some(Message::Undo)),
                "Desfazer (Ctrl+Z)",
                Position::Bottom
            ),
            hint(
                button(icons::redo(
                    14.0,
                    if self.history.can_redo() {
                        p.text_secondary
                    } else {
                        p.text_muted
                    }
                ))
                .padding([5, 6])
                .style(icon_button_style(p, false))
                .on_press_maybe(self.history.can_redo().then_some(Message::Redo)),
                "Refazer (Ctrl+Shift+Z)",
                Position::Bottom
            ),
            button(
                row![icons::play(11.5, p.text_primary), text("Prévia").size(11.5)]
                    .spacing(5)
                    .align_y(Alignment::Center)
            )
            .padding([4, 10])
            .style(pill_button_style(p, false))
            .on_press(Message::OpenProtoPreview),
            button(
                row![
                    icons::save(12.0, iced::Color::WHITE),
                    text("Salvar").size(11.5)
                ]
                .spacing(5)
                .align_y(Alignment::Center)
            )
            .padding([4, 11])
            .style(pill_button_style(p, true))
            .on_press(Message::SaveImhotepFile),
            hint(
                button(if self.dark_mode {
                    icons::sun(14.0, p.text_secondary)
                } else {
                    icons::moon(14.0, p.text_secondary)
                })
                .padding([5, 6])
                .style(icon_button_style(p, false))
                .on_press(Message::ToggleDarkTheme),
                "Alternar tema",
                Position::Bottom
            ),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        container(
            row![
                tabs,
                space::horizontal(),
                mode_pill,
                space::horizontal(),
                right_actions
            ]
            .padding([6, 12])
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fixed(40.0))
        .style(header_style(p))
        .into()
    }

    /// Paper-style left sidebar (248px): document title, 3-way segmented pill (`Design | Components | Theme`),
    /// clean Pages list, crisp SVG-icon Layer Tree, and bottom MCP Agent drawer trigger.
    fn view_left_sidebar(&self, p: Palette) -> Element<'_, Message> {
        let header = row![
            text(&self.document.name).size(13.5),
            space::horizontal(),
            text(format!("v{}", self.revision))
                .size(11.5)
                .color(p.text_muted),
        ]
        .align_y(Alignment::Center)
        .padding([10, 12]);

        let seg_items = [
            ("Design", SidebarTab::Design),
            ("Componentes", SidebarTab::Components),
            ("Tema", SidebarTab::Theme),
        ];
        let mut seg_row = Row::new().spacing(2).width(Length::Fill);
        for (lbl, tab) in seg_items {
            seg_row = seg_row.push(
                button(text(lbl).size(11.5).center())
                    .width(Length::Fill)
                    .padding([4, 6])
                    .style(segmented_item_style(p, self.sidebar_tab == tab))
                    .on_press(Message::SelectSidebarTab(tab)),
            );
        }
        let segmented = container(
            container(seg_row)
                .padding(2)
                .width(Length::Fill)
                .style(segmented_track_style(p)),
        )
        .padding(Padding::from([0, 10]));

        let mut body = Column::new().spacing(4).padding([8, 8]);

        match self.sidebar_tab {
            SidebarTab::Design => {
                // Pages section
                body = body.push(
                    row![
                        text("Páginas").size(11.5).color(p.text_secondary),
                        space::horizontal(),
                        hint(
                            button(icons::plus(12.0, p.text_secondary))
                                .padding([2, 4])
                                .style(icon_button_style(p, false))
                                .on_press(Message::AddPage),
                            "Nova página",
                            Position::Top
                        ),
                    ]
                    .padding([2, 4])
                    .align_y(Alignment::Center),
                );
                for pg in &self.document.pages {
                    let active = pg.id == self.active_page;
                    let mut r = Row::new()
                        .spacing(7)
                        .align_y(Alignment::Center)
                        .push(icons::page(
                            12.0,
                            if active { p.accent } else { p.text_muted },
                        ))
                        .push(text(&pg.name).size(12))
                        .push(space::horizontal());
                    if active {
                        r = r.push(icons::check(12.0, p.accent));
                    }
                    body = body.push(
                        button(r)
                            .width(Length::Fill)
                            .padding([5, 8])
                            .style(layer_row_style(p, active))
                            .on_press(Message::SelectPage(pg.id.clone())),
                    );
                }

                body = body
                    .push(space::vertical().height(6))
                    .push(rule::horizontal(1).style(subtle_rule_style(p)))
                    .push(space::vertical().height(4))
                    .push(
                        container(text("Camadas").size(11.5).color(p.text_secondary))
                            .padding([2, 4]),
                    );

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
                    body = self.push_layer_tree(body, root, 0, p);
                }
            }
            SidebarTab::Kendrick => body = body.push(self.kendrick(p)),
            SidebarTab::Components => {
                body = body.push(
                    container(
                        text("Componentes locais")
                            .size(11.5)
                            .color(p.text_secondary),
                    )
                    .padding([2, 4]),
                );
                let comps: Vec<&Node> = self
                    .document
                    .nodes
                    .iter()
                    .filter(|n| n.component_main == Some(true))
                    .collect();
                if comps.is_empty() {
                    body = body.push(
                        container(
                            text("Selecione um quadro e clique em Criar componente no inspetor.")
                                .size(11.5)
                                .color(p.text_muted),
                        )
                        .padding([6, 4]),
                    );
                }
                for c in comps {
                    body = body.push(
                        row![
                            icons::component(13.0, p.accent),
                            text(format!("{} {}", c.name, c.variant.as_deref().unwrap_or("")))
                                .size(12),
                            space::horizontal(),
                            button(text("Inserir").size(11.5))
                                .padding([3, 8])
                                .style(pill_button_style(p, false))
                                .on_press(Message::InstantiateComponent(c.id.clone())),
                        ]
                        .spacing(6)
                        .padding([4, 6])
                        .align_y(Alignment::Center),
                    );
                }
            }
            SidebarTab::Theme => {
                body = body.push(
                    container(text("Modos e temas").size(11.5).color(p.text_secondary))
                        .padding([2, 4]),
                );
                if let Some(studio) = &self.document.studio {
                    let mut trow = Row::new().spacing(4).padding([2, 4]);
                    for th in &studio.themes {
                        let active = self.document.active_mode.as_deref() == Some(th.id.as_str());
                        trow = trow.push(
                            button(text(&th.id).size(11.5))
                                .padding([4, 10])
                                .style(pill_button_style(p, active))
                                .on_press(Message::ApplyThemeMode(th.id.clone())),
                        );
                    }
                    body = body.push(trow);
                }
                body = body
                    .push(space::vertical().height(6))
                    .push(rule::horizontal(1).style(subtle_rule_style(p)))
                    .push(space::vertical().height(4))
                    .push(
                        container(text("Tokens de design").size(11.5).color(p.text_secondary))
                            .padding([2, 4]),
                    );
                for tok in &self.document.tokens {
                    let val_str = tok.value.to_string().trim_matches('"').to_string();
                    let mut r = Row::new()
                        .spacing(8)
                        .padding([4, 6])
                        .align_y(Alignment::Center);
                    if imhotep_core::parse_hex_color(&val_str).is_some() {
                        r = r.push(
                            container(space::horizontal())
                                .width(14)
                                .height(14)
                                .style(swatch_style(&val_str, p)),
                        );
                    }
                    r = r
                        .push(text(format!("${}", tok.id)).size(12))
                        .push(space::horizontal())
                        .push(text(val_str).size(11.5).color(p.text_muted));
                    body = body.push(r);
                }
            }
        }

        let footer = self.presence_bar(p);

        container(
            column![
                header,
                segmented,
                space::vertical().height(6),
                rule::horizontal(1).style(subtle_rule_style(p)),
                scrollable(body).height(Length::Fill),
                rule::horizontal(1).style(hairline_rule_style(p)),
                footer,
            ]
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .width(Length::Fixed(248.0))
        .height(Length::Fill)
        .style(sidebar_style(p))
        .into()
    }

    fn push_layer_tree<'a>(
        &'a self,
        mut col: Column<'a, Message>,
        node: &'a Node,
        depth: usize,
        p: Palette,
    ) -> Column<'a, Message> {
        let selected = self.selected.contains(&node.id);
        let icon_col = if selected || node.component_main == Some(true) {
            p.accent_text
        } else {
            p.text_muted
        };
        let node_icon: Element<'a, Message> = match node.node_type {
            NodeType::Frame if node.component_main == Some(true) => {
                icons::component(12.5, icon_col).into()
            }
            NodeType::Frame => icons::frame(12.5, icon_col).into(),
            NodeType::Rectangle => icons::rect(12.5, icon_col).into(),
            NodeType::Ellipse => icons::ellipse(12.5, icon_col).into(),
            NodeType::Text => icons::text_tool(12.5, icon_col).into(),
            NodeType::Path => icons::pen(12.5, icon_col).into(),
            NodeType::Star => icons::star(12.5, icon_col).into(),
            NodeType::Polygon => icons::polygon(12.5, icon_col).into(),
            NodeType::Line => icons::line(12.5, icon_col).into(),
            NodeType::Arrow => icons::arrow(12.5, icon_col).into(),
            NodeType::Icon | NodeType::Image => icons::rect(12.5, icon_col).into(),
            NodeType::Avatar => icons::ellipse(12.5, icon_col).into(),
        };

        let left_pad = (depth as f32) * 14.0 + 6.0;
        let row_content = row![
            space::horizontal().width(left_pad),
            node_icon,
            text(&node.name).size(12),
        ]
        .spacing(7)
        .align_y(Alignment::Center);

        let vis_icon = if node.visible {
            icons::eye(12.0, p.text_muted)
        } else {
            icons::eye_off(12.0, p.text_secondary)
        };
        let lock_icon = icons::lock(11.5, if node.locked { p.accent } else { p.text_muted });

        let show = self.layer_hover.as_deref() == Some(node.id.as_str());
        let mut r = row![button(row_content)
            .width(Length::Fill)
            .padding([4, 4])
            .style(layer_row_style(p, selected))
            .on_press(Message::SelectLayer(node.id.clone()))]
        .spacing(1)
        .align_y(Alignment::Center);
        if show || !node.visible {
            r = r.push(hint(
                button(vis_icon)
                    .padding([3, 4])
                    .style(icon_button_style(p, false))
                    .on_press(Message::ToggleVisible(node.id.clone())),
                if node.visible {
                    "Ocultar camada"
                } else {
                    "Mostrar camada"
                },
                Position::Top,
            ));
        }
        if show || node.locked {
            r = r.push(hint(
                button(lock_icon)
                    .padding([3, 4])
                    .style(icon_button_style(p, node.locked))
                    .on_press(Message::ToggleLock(node.id.clone())),
                if node.locked {
                    "Desbloquear camada"
                } else {
                    "Bloquear camada"
                },
                Position::Top,
            ));
        }
        col = col.push(
            iced::widget::mouse_area(r)
                .on_enter(Message::HoverLayer(Some(node.id.clone())))
                .on_exit(Message::HoverLayer(None)),
        );
        for child in self.document.children_of(&node.id) {
            col = self.push_layer_tree(col, child, depth + 1, p);
        }
        col
    }

    /// Full-bleed Vello GPU Canvas with Paper-style floating vertical left tool rail,
    /// optional floating MCP Agent Activity card, and clean bottom canvas pill.
    fn view_canvas_stage<'a>(&'a self, p: Palette) -> Element<'a, Message> {
        if let Some(proto) = &self.proto_preview {
            let active_id = proto
                .overlay_frame_id
                .as_deref()
                .or(proto.active_frame_id.as_deref())
                .unwrap_or("");
            let copy;
            let preview = if self.device_width == 0 {
                &*self.document
            } else {
                copy =
                    imhotep_layout::responsive::viewport(&self.document, self.device_width as f64);
                &copy
            };
            let mut simulated = None;
            for (id, variant) in &proto.variant_overrides {
                if let Some(set) = preview
                    .node(id)
                    .and_then(|n| n.component_id.as_ref())
                    .and_then(|src| preview.node(src))
                    .and_then(|src| src.component_set_id.as_ref())
                {
                    if let Some(v) = preview.nodes.iter().find(|v| {
                        v.component_main == Some(true)
                            && v.component_set_id.as_ref() == Some(set)
                            && v.variant.as_ref() == Some(variant)
                    }) {
                        if let Ok(d) = apply_operations(
                            simulated.as_ref().unwrap_or(preview),
                            &[Operation::SwitchVariant {
                                id: id.clone(),
                                component_id: v.id.clone(),
                            }],
                        ) {
                            simulated = Some(d)
                        }
                    }
                }
            }
            let svg = imhotep_export::svg::render_svg_body(
                simulated.as_ref().unwrap_or(preview),
                Some(active_id),
            );
            let mut devices = Row::new().spacing(4);
            for (w, label) in [
                (0, "Original"),
                (390, "Celular"),
                (768, "Tablet"),
                (1440, "Desktop"),
            ] {
                devices = devices.push(
                    button(text(label).size(12))
                        .padding([5, 9])
                        .style(pill_button_style(p, w == self.device_width))
                        .on_press(Message::Device(w)),
                );
            }
            let active_name = self
                .document
                .node(active_id)
                .map(|n| n.name.as_str())
                .unwrap_or("Nenhum quadro");
            let mut interactables = Column::new().spacing(8);
            for inter in &self.document.interactions {
                if let Some(src) = self.document.node(&inter.source_id) {
                    let mut ancestor = Some(src);
                    while let Some(n) = ancestor {
                        if n.id == active_id {
                            break;
                        }
                        ancestor = n.parent_id.as_ref().and_then(|k| self.document.node(k));
                    }
                    if ancestor.is_none() || inter.trigger != TriggerType::Click {
                        continue;
                    }
                    interactables = interactables.push(
                        button(
                            text(format!(
                                "{} → {}",
                                src.name,
                                match inter.action {
                                    ActionType::Navigate => "Navegar",
                                    ActionType::Overlay => "Sobrepor",
                                    ActionType::Back => "Voltar",
                                    ActionType::CloseOverlay => "Fechar",
                                    ActionType::Animate => "Animar",
                                    ActionType::SetVariable => "Alterar variável",
                                    ActionType::ChangeVariant => "Trocar variante",
                                    ActionType::ScrollTo => "Rolar até",
                                }
                            ))
                            .size(12),
                        )
                        .padding([8, 14])
                        .style(pill_button_style(p, false))
                        .on_press(Message::ProtoTriggerClick(src.id.clone())),
                    );
                }
            }
            return container(
                column![
                    row![
                        text(format!("Prévia do protótipo — {active_name}")).size(14),
                        space::horizontal(),
                        button(text("Voltar").size(12))
                            .padding([5, 10])
                            .style(pill_button_style(p, false))
                            .on_press(Message::ProtoBack),
                        button(text("Fechar").size(12))
                            .padding([5, 10])
                            .style(pill_button_style(p, true))
                            .on_press(Message::CloseProtoPreview),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    rule::horizontal(1).style(hairline_rule_style(p)),
                    devices,
                    iced::widget::svg(iced::widget::svg::Handle::from_memory(svg.into_bytes()))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .content_fit(iced::ContentFit::Contain),
                    text("Interações disponíveis")
                        .size(12)
                        .color(p.text_secondary),
                    scrollable(interactables).height(96),
                ]
                .spacing(12)
                .padding(24),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .style(sidebar_style(p))
            .into();
        }

        let props = CanvasProps {
            preview: self.hub.preview(&self.project_id, self.revision),
            agents: self.hub.points(),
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
            agent_state: self.presence.state,
            agent_elapsed_ms: self.presence.changed.elapsed().as_secs_f64() * 1000.,
            alt_pressed: self.alt_pressed,
        };

        let canvas_layer = iced::widget::sensor(design_canvas(props, Message::Canvas))
            .on_show(Message::Viewport)
            .on_resize(Message::Viewport);

        // Paper-style floating vertical tool rail on the left edge of the canvas
        let tool_btn = |t: CanvasTool, ico: Element<'a, Message>| -> Element<'a, Message> {
            let label = match t {
                CanvasTool::Select => "Selecionar (V)",
                CanvasTool::Hand => "Mover canvas (H)",
                CanvasTool::Frame => "Quadro (F)",
                CanvasTool::Rectangle => "Retângulo (R)",
                CanvasTool::Ellipse => "Elipse (O)",
                CanvasTool::Line => "Linha (L)",
                CanvasTool::Arrow => "Seta",
                CanvasTool::Polygon => "Polígono",
                CanvasTool::Star => "Estrela",
                CanvasTool::Pen => "Caneta (P)",
                CanvasTool::Text => "Texto (T)",
                CanvasTool::Comment => "Comentário (C)",
            };
            hint(
                button(ico)
                    .padding(7)
                    .style(icon_button_style(p, self.tool == t))
                    .on_press(Message::SelectTool(t)),
                label,
                Position::Right,
            )
        };
        let ic = |t: CanvasTool| {
            if self.tool == t {
                p.accent
            } else {
                p.text_secondary
            }
        };
        let rail_sep = || {
            container(rule::horizontal(1).style(subtle_rule_style(p)))
                .width(Length::Fixed(22.0))
                .padding([2, 0])
        };
        let rail = container(
            column![
                tool_btn(
                    CanvasTool::Select,
                    icons::cursor(15.0, ic(CanvasTool::Select)).into()
                ),
                tool_btn(
                    CanvasTool::Frame,
                    icons::frame(15.0, ic(CanvasTool::Frame)).into()
                ),
                tool_btn(
                    CanvasTool::Hand,
                    icons::hand(15.0, ic(CanvasTool::Hand)).into()
                ),
                rail_sep(),
                tool_btn(
                    CanvasTool::Rectangle,
                    icons::rect(15.0, ic(CanvasTool::Rectangle)).into()
                ),
                tool_btn(
                    CanvasTool::Ellipse,
                    icons::ellipse(15.0, ic(CanvasTool::Ellipse)).into()
                ),
                tool_btn(
                    CanvasTool::Line,
                    icons::line(15.0, ic(CanvasTool::Line)).into()
                ),
                tool_btn(
                    CanvasTool::Arrow,
                    icons::arrow(15.0, ic(CanvasTool::Arrow)).into()
                ),
                tool_btn(
                    CanvasTool::Polygon,
                    icons::polygon(15.0, ic(CanvasTool::Polygon)).into()
                ),
                tool_btn(
                    CanvasTool::Star,
                    icons::star(15.0, ic(CanvasTool::Star)).into()
                ),
                rail_sep(),
                tool_btn(
                    CanvasTool::Pen,
                    icons::pen(15.0, ic(CanvasTool::Pen)).into()
                ),
                tool_btn(
                    CanvasTool::Text,
                    icons::text_tool(15.0, ic(CanvasTool::Text)).into()
                ),
                tool_btn(
                    CanvasTool::Comment,
                    icons::comment(15.0, ic(CanvasTool::Comment)).into()
                ),
                rail_sep(),
                hint(
                    button(icons::ellipse(15.0, p.text_secondary))
                        .padding(7)
                        .style(icon_button_style(p, false))
                        .on_press(Message::CreateMascot),
                    "Adicionar mascote (M)",
                    Position::Top
                ),
            ]
            .spacing(3)
            .align_x(Alignment::Center),
        )
        .width(Length::Fixed(38.0))
        .padding(4)
        .style(floating_rail_style(p));

        let rail_overlay = container(rail)
            .padding(Padding {
                top: 14.0,
                left: 12.0,
                right: 0.0,
                bottom: 0.0,
            })
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Start)
            .align_y(Alignment::Start);

        // Minimal bottom-center contextual pill (Booleans/Align when 2+ selected + Grid/Snap/Zoom)
        let mut pill_row = Row::new().spacing(4).align_y(Alignment::Center);
        let composite = self.selected.len() == 1
            && self
                .primary_selected()
                .is_some_and(|n| n.boolean_source.is_some());
        if composite {
            pill_row = pill_row.push(
                button(text("Separar").size(11.5))
                    .padding([4, 7])
                    .style(icon_button_style(p, false))
                    .on_press(Message::SeparateBoolean),
            );
        }
        if composite || self.selected.len() >= 2 {
            pill_row = pill_row
                .push(
                    button(text("Unir").size(11.5))
                        .padding([4, 7])
                        .style(icon_button_style(p, false))
                        .on_press(Message::BooleanOp(BooleanKind::Union)),
                )
                .push(
                    button(text("Subtrair").size(11.5))
                        .padding([4, 7])
                        .style(icon_button_style(p, false))
                        .on_press(Message::BooleanOp(BooleanKind::Subtract)),
                )
                .push(
                    button(text("Intersectar").size(11.5))
                        .padding([4, 7])
                        .style(icon_button_style(p, false))
                        .on_press(Message::BooleanOp(BooleanKind::Intersect)),
                )
                .push(
                    button(text("Excluir interseção").size(11.5))
                        .padding([4, 7])
                        .style(icon_button_style(p, false))
                        .on_press(Message::BooleanOp(BooleanKind::Exclude)),
                );
        }
        if self.selected.len() >= 2 {
            pill_row = pill_row
                .push(hint(
                    button(icons::align_left(13.0, p.text_secondary))
                        .padding(5)
                        .style(icon_button_style(p, false))
                        .on_press(Message::AlignSelected(AlignAxis::Left)),
                    "Alinhar à esquerda",
                    Position::Top,
                ))
                .push(hint(
                    button(icons::align_center_x(13.0, p.text_secondary))
                        .padding(5)
                        .style(icon_button_style(p, false))
                        .on_press(Message::AlignSelected(AlignAxis::CenterX)),
                    "Centralizar na horizontal",
                    Position::Top,
                ))
                .push(hint(
                    button(icons::align_right(13.0, p.text_secondary))
                        .padding(5)
                        .style(icon_button_style(p, false))
                        .on_press(Message::AlignSelected(AlignAxis::Right)),
                    "Alinhar à direita",
                    Position::Top,
                ))
                .push(hint(
                    button(icons::align_top(13.0, p.text_secondary))
                        .padding(5)
                        .style(icon_button_style(p, false))
                        .on_press(Message::AlignSelected(AlignAxis::Top)),
                    "Alinhar ao topo",
                    Position::Top,
                ))
                .push(hint(
                    button(icons::align_center_y(13.0, p.text_secondary))
                        .padding(5)
                        .style(icon_button_style(p, false))
                        .on_press(Message::AlignSelected(AlignAxis::CenterY)),
                    "Centralizar na vertical",
                    Position::Top,
                ))
                .push(hint(
                    button(icons::align_bottom(13.0, p.text_secondary))
                        .padding(5)
                        .style(icon_button_style(p, false))
                        .on_press(Message::AlignSelected(AlignAxis::Bottom)),
                    "Alinhar à base",
                    Position::Top,
                ));
        }

        pill_row = pill_row
            .push(hint(
                button(icons::grid_dots(
                    13.5,
                    if self.show_grid {
                        p.accent
                    } else {
                        p.text_secondary
                    },
                ))
                .padding(5)
                .style(icon_button_style(p, self.show_grid))
                .on_press(Message::ToggleGrid),
                "Alternar grade e réguas",
                Position::Top,
            ))
            .push(hint(
                button(icons::ruler(
                    13.5,
                    if self.show_rulers {
                        p.accent
                    } else {
                        p.text_secondary
                    },
                ))
                .padding(5)
                .style(icon_button_style(p, self.show_rulers))
                .on_press(Message::ToggleRulers),
                "Alternar réguas",
                Position::Top,
            ))
            .push(hint(
                button(icons::magnet(
                    13.5,
                    if self.snap_to_grid {
                        p.accent
                    } else {
                        p.text_secondary
                    },
                ))
                .padding(5)
                .style(icon_button_style(p, self.snap_to_grid))
                .on_press(Message::ToggleSnap),
                "Ajustar à grade",
                Position::Top,
            ))
            .push(hint(
                button(text("-").size(12))
                    .padding([3, 7])
                    .style(icon_button_style(p, false))
                    .on_press(Message::ZoomOut),
                "Reduzir",
                Position::Top,
            ))
            .push(hint(
                button(text(format!("{:.0}%", self.camera.zoom * 100.0)).size(11.5))
                    .padding([3, 6])
                    .style(icon_button_style(p, false))
                    .on_press(Message::ZoomFit),
                "Enquadrar conteúdo",
                Position::Top,
            ))
            .push(hint(
                button(text("+").size(12))
                    .padding([3, 7])
                    .style(icon_button_style(p, false))
                    .on_press(Message::ZoomIn),
                "Ampliar",
                Position::Top,
            ));

        let bottom_pill_overlay = container(
            container(pill_row)
                .padding([4, 8])
                .style(floating_rail_style(p)),
        )
        .padding(Padding {
            top: 0.0,
            left: 0.0,
            right: 0.0,
            bottom: 14.0,
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::End);

        let open = self.hub.screen == 2;
        let globe = container(hint(
            button(icons::globe(
                18.,
                if open {
                    iced::Color::WHITE
                } else {
                    p.text_primary
                },
            ))
            .padding(10)
            .style(pill_button_style(p, open))
            .on_press(Message::Hub(hub::HubMsg::Go(if open { 0 } else { 2 }))),
            if open {
                "Fechar navegador"
            } else {
                "Abrir navegador"
            },
            Position::Left,
        ))
        .padding(14)
        .width(Length::Fill)
        .align_x(Alignment::End);
        let mut layered = stack![canvas_layer, rail_overlay, bottom_pill_overlay, globe]
            .width(Length::Fill)
            .height(Length::Fill);

        // Paper-style floating MCP Agent Activity Card (bottom-left)
        if self.agent_drawer_open {
            let mut log_col = Column::new().spacing(6);
            log_col = log_col.push(
                row![
                    icons::terminal(13.0, p.accent),
                    text("Imhotep · Atividade MCP").size(12),
                    space::horizontal(),
                    text(format!("rev {}", self.revision))
                        .size(11.5)
                        .color(p.text_muted),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            );
            log_col = log_col.push(rule::horizontal(1).style(subtle_rule_style(p)));
            for rev in self.revisions.iter().take(8) {
                log_col = log_col.push(self.bubble(rev));
                if self.selected.len() == 1 && rev.revision < self.revision {
                    log_col = log_col.push(
                        button(text(format!("Restaurar seleção · v{}", rev.revision)).size(12))
                            .style(pill_button_style(p, false))
                            .on_press(Message::RecoverLayer(
                                rev.revision,
                                self.selected.iter().next().unwrap().clone(),
                            )),
                    );
                }
            }
            let drawer = container(
                container(scrollable(log_col).height(Length::Fixed(300.0)))
                    .padding(12)
                    .width(Length::Fixed(330.0))
                    .style(agent_drawer_style(p)),
            )
            .padding(Padding {
                top: 0.0,
                left: 62.0,
                right: 0.0,
                bottom: 14.0,
            })
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Start)
            .align_y(Alignment::End);
            layered = layered.push(drawer);
        }

        // Inline text editor floating bar when double-clicking text
        if let Some(edit_id) = &self.inline_editing {
            if self.document.node(edit_id).is_some() {
                let inline_bar = container(
                    container(
                        row![
                            icons::text_tool(13.0, p.accent),
                            text_input("Editar texto…", &self.insp_text)
                                .on_input(Message::EditText)
                                .style(flat_input_style(p))
                                .padding([5, 8])
                                .size(12)
                                .width(Length::Fixed(320.0)),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .padding([6, 10])
                    .style(floating_rail_style(p)),
                )
                .padding(Padding {
                    top: 14.0,
                    left: 0.0,
                    right: 0.0,
                    bottom: 0.0,
                })
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::Start);
                layered = layered.push(inline_bar);
            }
        }

        // Motion scrubber bar at bottom when in Motion mode
        if self.mode == StudioMode::Motion {
            let play_icon = if self.motion_playing {
                icons::pause(12.0, p.text_primary)
            } else {
                icons::play(12.0, p.text_primary)
            };
            let motion_bar = container(
                container(
                    row![
                        hint(
                            button(play_icon)
                                .padding([5, 8])
                                .style(pill_button_style(p, false))
                                .on_press(Message::ToggleMotionPlay),
                            "Reproduzir ou pausar",
                            Position::Top
                        ),
                        slider(
                            0.0..=imhotep_core::semantic::duration(&self.document) as f32,
                            self.motion_time_ms as f32,
                            Message::ScrubMotion
                        )
                        .width(Length::Fixed(340.0)),
                        text(format!("{:.0} ms", self.motion_time_ms))
                            .size(11.5)
                            .color(p.text_secondary),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .padding([6, 12])
                .style(floating_rail_style(p)),
            )
            .padding(Padding {
                top: 0.0,
                left: 0.0,
                right: 0.0,
                bottom: 58.0,
            })
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::End);
            layered = layered.push(motion_bar);
        }

        layered.into()
    }

    /// Paper-style Right Inspector (276px): airy 1px-divided sections, compact prefix inputs,
    /// live color swatches, Flex direction icon strip, Radius slider, Blending, and Effects.
    fn frame_pair(&self) -> Option<(String, String)> {
        if self.selected.len() != 2 {
            return None;
        }
        let mut frames = self.selected.iter().filter(|id| {
            self.document
                .node(id)
                .is_some_and(|n| n.node_type == NodeType::Frame)
        });
        let (a, b) = (frames.next()?.clone(), frames.next()?.clone());
        Some(if a < b { (a, b) } else { (b, a) })
    }

    fn view_right_inspector<'a>(&'a self, p: Palette) -> Element<'a, Message> {
        let mut col = Column::new().spacing(12).padding([12, 12]);

        if self.selected.len() >= 3 {
            col = col.push(
                row![
                    button(text("Distribuir X").size(12)).on_press(Message::Distribute(true)),
                    button(text("Distribuir Y").size(12)).on_press(Message::Distribute(false))
                ]
                .spacing(5),
            );
        }
        let field = |prefix: &'static str, val: &str, on_ch: fn(String) -> Message| {
            container(
                row![
                    text(prefix)
                        .font(crate::theme::MONO)
                        .size(11.5)
                        .color(p.text_muted),
                    text_input("", val)
                        .font(crate::theme::MONO)
                        .on_input(on_ch)
                        .style(flat_input_style(p))
                        .padding([4, 4])
                        .size(11.5)
                        .width(Length::Fill),
                ]
                .spacing(4)
                .padding([0, 6])
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .style(field_box_style(p))
        };

        match self.mode {
            StudioMode::Design => {
                if let Some(n) = self.primary_selected() {
                    if let Some(pair) = self.frame_pair() {
                        col = col.push(
                            button(text("Comparar quadros").size(13))
                                .padding([8, 14])
                                .style(icon_button_style(p, false))
                                .on_press(Message::CompareFrames),
                        );
                        if let Some((project, rev, ids, result)) = &self.comparison {
                            if project == &self.project_id && *rev == self.revision && *ids == pair
                            {
                                col =
                                    col.push(text(result.as_str()).size(12).color(p.text_primary));
                            }
                        }
                    }
                    // Header / Name
                    col = col
                        .push(
                            row![
                                text("Layout").size(12).color(p.text_primary),
                                space::horizontal(),
                                text(match n.node_type {
                                    NodeType::Frame => "Quadro",
                                    NodeType::Rectangle => "Retângulo",
                                    NodeType::Ellipse => "Elipse",
                                    NodeType::Text => "Texto",
                                    NodeType::Icon => "Ícone",
                                    NodeType::Path => "Traçado",
                                    NodeType::Image => "Imagem",
                                    NodeType::Line => "Linha",
                                    NodeType::Polygon => "Polígono",
                                    NodeType::Star => "Estrela",
                                    NodeType::Arrow => "Seta",
                                    NodeType::Avatar => "Mascote",
                                })
                                .size(11.5)
                                .color(p.text_muted),
                            ]
                            .align_y(Alignment::Center),
                        )
                        .push(
                            text_input("Nome da camada", &self.insp_name)
                                .on_input(Message::EditName)
                                .style(flat_input_style(p))
                                .padding([5, 8])
                                .size(12),
                        )
                        .push(
                            row![
                                field("X", &self.insp_x, Message::EditX),
                                field("Y", &self.insp_y, Message::EditY),
                            ]
                            .spacing(6),
                        )
                        .push(
                            row![
                                field("Larg.", &self.insp_w, Message::EditW),
                                field("Alt.", &self.insp_h, Message::EditH),
                            ]
                            .spacing(6),
                        )
                        .push(
                            row![
                                field("∠", &self.insp_rot, Message::EditRotation),
                                space::horizontal().width(Length::Fill),
                            ]
                            .spacing(6),
                        );

                    if n.node_type == NodeType::Avatar {
                        let state = n
                            .avatar
                            .as_ref()
                            .map(|a| a.state.as_str())
                            .unwrap_or("idle");
                        let mood = n
                            .avatar
                            .as_ref()
                            .map(|a| a.mood.as_str())
                            .unwrap_or("neutral");
                        col = col
                            .push(rule::horizontal(1).style(subtle_rule_style(p)))
                            .push(text("Mascote").size(12).color(p.text_primary))
                            .push(
                                text_input("Traçado SVG", &self.insp_avatar_path)
                                    .on_input(Message::EditAvatarPath)
                                    .style(flat_input_style(p))
                                    .padding([5, 8])
                                    .size(11.5),
                            )
                            .push(
                                row![
                                    field("Olho", &self.insp_eye_color, Message::EditEyeColor),
                                    field("Prof.", &self.insp_depth, Message::EditAvatarDepth),
                                ]
                                .spacing(6),
                            )
                            .push(
                                row![
                                    field("Olho X", &self.insp_eye_x, Message::EditEyeX),
                                    field("Olho Y", &self.insp_eye_y, Message::EditEyeY),
                                ]
                                .spacing(6),
                            )
                            .push(
                                row![
                                    field(
                                        "Espaço",
                                        &self.insp_eye_spacing,
                                        Message::EditEyeSpacing
                                    ),
                                    field("Escala", &self.insp_eye_scale, Message::EditEyeScale),
                                ]
                                .spacing(6),
                            )
                            .push(
                                row![
                                    button(
                                        text(match state {
                                            "idle" => "Em repouso",
                                            "thinking" => "Pensando",
                                            "working" => "Trabalhando",
                                            "waiting" => "Aguardando",
                                            "blocked" => "Bloqueado",
                                            "done" => "Concluído",
                                            _ => state,
                                        })
                                        .size(11.5)
                                    )
                                    .padding([4, 8])
                                    .style(pill_button_style(p, false))
                                    .on_press(Message::CycleAvatarState),
                                    button(
                                        text(match mood {
                                            "neutral" => "Neutro",
                                            "happy" => "Feliz",
                                            _ => mood,
                                        })
                                        .size(11.5)
                                    )
                                    .padding([4, 8])
                                    .style(pill_button_style(p, false))
                                    .on_press(Message::CycleAvatarMood),
                                ]
                                .spacing(6),
                            )
                            .push(
                                row![
                                    field("Olhar X", &self.insp_look_x, Message::EditLookX),
                                    field("Olhar Y", &self.insp_look_y, Message::EditLookY),
                                ]
                                .spacing(6),
                            )
                            .push(
                                text_input("Cole o JSON open-bot-avatar", &self.avatar_json_draft)
                                    .on_input(Message::AvatarJsonChanged)
                                    .style(flat_input_style(p))
                                    .padding([5, 8])
                                    .size(11.5),
                            )
                            .push(
                                row![
                                    button(text("Importar").size(11.5))
                                        .padding([4, 8])
                                        .style(pill_button_style(p, false))
                                        .on_press(Message::ImportAvatarJson),
                                    button(text("Exportar").size(11.5))
                                        .padding([4, 8])
                                        .style(pill_button_style(p, false))
                                        .on_press(Message::ExportAvatarJson),
                                    button(text("Modelo").size(11.5))
                                        .padding([4, 8])
                                        .style(pill_button_style(p, false))
                                        .on_press(Message::CycleMascotPreset),
                                ]
                                .spacing(6),
                            );
                    }

                    for (axis, label) in [("widthMode", "L"), ("heightMode", "A")] {
                        let mut line = Row::new()
                            .spacing(3)
                            .align_y(Alignment::Center)
                            .push(text(label).size(12));
                        let in_flow = n
                            .parent_id
                            .as_ref()
                            .and_then(|id| self.document.node(id))
                            .is_some_and(|p| {
                                matches!(
                                    p.layout,
                                    Some(
                                        LayoutMode::Vertical
                                            | LayoutMode::Horizontal
                                            | LayoutMode::Grid
                                    )
                                )
                            });
                        for (mode, title) in
                            [("fixed", "Fixo"), ("hug", "Ajustar"), ("fill", "Preencher")]
                        {
                            if mode == "hug"
                                && !matches!(
                                    n.layout,
                                    Some(
                                        LayoutMode::Vertical
                                            | LayoutMode::Horizontal
                                            | LayoutMode::Grid
                                    )
                                )
                                || mode == "fill" && !in_flow
                            {
                                continue;
                            }
                            line = line.push(
                                button(text(title).size(11.5))
                                    .padding([4, 7])
                                    .style(pill_button_style(
                                        p,
                                        imhotep_layout::sizing(n, axis) == mode,
                                    ))
                                    .on_press(Message::SizePolicy(axis, mode)),
                            );
                        }
                        if in_flow || n.node_type == NodeType::Frame {
                            col = col.push(line)
                        }
                    }
                    // Flex / Auto Layout (Paper style)
                    if n.node_type == NodeType::Frame {
                        let cur = n.layout.unwrap_or(LayoutMode::None);
                        if cur == LayoutMode::Grid {
                            let count = n.columns.unwrap_or(2).clamp(1, 24);
                            col = col.push(
                                row![
                                    text(format!("{count} colunas")).size(12),
                                    space::horizontal(),
                                    button(text("−"))
                                        .on_press(Message::GridCols((count - 1).max(1))),
                                    button(text("+"))
                                        .on_press(Message::GridCols((count + 1).min(24)))
                                ]
                                .spacing(6),
                            );
                        }
                        let dir_btn =
                            |m: LayoutMode, ico: Element<'a, Message>| -> Element<'a, Message> {
                                let label = match m {
                                    LayoutMode::None => "Livre",
                                    LayoutMode::Horizontal => "Linha",
                                    LayoutMode::Vertical => "Coluna",
                                    LayoutMode::Grid => "Grade",
                                };
                                iced::widget::tooltip(
                                    button(ico)
                                        .width(Length::Fill)
                                        .padding([5, 0])
                                        .style(segmented_item_style(p, cur == m))
                                        .on_press(Message::SetLayout(m)),
                                    text(label).size(12),
                                    Position::Top,
                                )
                                .style(container::rounded_box)
                                .into()
                            };
                        let lc = |m: LayoutMode| {
                            if cur == m {
                                p.text_primary
                            } else {
                                p.text_muted
                            }
                        };
                        let flex_track = container(
                            row![
                                dir_btn(
                                    LayoutMode::None,
                                    icons::layout_free(13.0, lc(LayoutMode::None)).into()
                                ),
                                dir_btn(
                                    LayoutMode::Horizontal,
                                    icons::layout_row(13.0, lc(LayoutMode::Horizontal)).into()
                                ),
                                dir_btn(
                                    LayoutMode::Vertical,
                                    icons::layout_col(13.0, lc(LayoutMode::Vertical)).into()
                                ),
                                dir_btn(
                                    LayoutMode::Grid,
                                    icons::layout_grid(13.0, lc(LayoutMode::Grid)).into()
                                ),
                            ]
                            .spacing(2),
                        )
                        .padding(2)
                        .width(Length::Fill)
                        .style(segmented_track_style(p));

                        col = col
                            .push(rule::horizontal(1).style(subtle_rule_style(p)))
                            .push(text("Layout automático").size(12).color(p.text_primary))
                            .push(flex_track)
                            .push(
                                row![
                                    field("Espaço", &self.insp_gap, Message::EditGap),
                                    field("Margem int.", &self.insp_padding, Message::EditPadding),
                                ]
                                .spacing(6),
                            )
                            .push(
                                row![
                                    checkbox(n.clip == Some(true))
                                        .label("Recortar")
                                        .size(14)
                                        .text_size(11.5)
                                        .on_toggle(Message::ToggleClip),
                                    space::horizontal(),
                                    checkbox(n.wrap == Some(true))
                                        .label("Quebrar linha")
                                        .size(14)
                                        .text_size(11.5)
                                        .on_toggle(Message::ToggleWrap),
                                ]
                                .align_y(Alignment::Center),
                            );
                    }

                    // Radius (Paper style slider + value)
                    let cur_rad = n.radius.unwrap_or(0.0).clamp(0.0, 64.0) as f32;
                    col = col
                        .push(rule::horizontal(1).style(subtle_rule_style(p)))
                        .push(text("Raio").size(12).color(p.text_primary))
                        .push(
                            row![
                                slider(0.0..=64.0, cur_rad, Message::EditRadiusSlider)
                                    .width(Length::Fill),
                                container(
                                    text_input("0", &self.insp_radius)
                                        .font(crate::theme::MONO)
                                        .on_input(Message::EditRadius)
                                        .style(flat_input_style(p))
                                        .padding([4, 6])
                                        .size(11.5)
                                )
                                .width(Length::Fixed(52.0)),
                            ]
                            .spacing(8)
                            .align_y(Alignment::Center),
                        );

                    // Blending (Paper style opacity + blend mode pill)
                    let op_pct = (n.opacity.unwrap_or(1.0) * 100.0).round();
                    col = col
                        .push(rule::horizontal(1).style(subtle_rule_style(p)))
                        .push(text("Mesclagem").size(12).color(p.text_primary))
                        .push(
                            row![
                                slider(
                                    0.0..=1.0,
                                    n.opacity.unwrap_or(1.0) as f32,
                                    Message::EditOpacity
                                )
                                .width(Length::Fill),
                                text(format!("{op_pct:.0}%"))
                                    .size(11.5)
                                    .color(p.text_secondary),
                                button(
                                    text(match n.blend_mode {
                                        BlendMode::Normal => "Normal",
                                        BlendMode::Multiply => "Multiplicar",
                                        BlendMode::Screen => "Trama",
                                        BlendMode::Overlay => "Sobrepor",
                                        BlendMode::Darken => "Escurecer",
                                        BlendMode::Lighten => "Clarear",
                                        BlendMode::ColorDodge => "Subexposição de cor",
                                        BlendMode::ColorBurn => "Superexposição de cor",
                                        BlendMode::HardLight => "Luz forte",
                                        BlendMode::SoftLight => "Luz suave",
                                        BlendMode::Difference => "Diferença",
                                        BlendMode::Exclusion => "Exclusão",
                                    })
                                    .size(11.5)
                                )
                                .padding([4, 8])
                                .style(pill_button_style(p, false))
                                .on_press(Message::CycleBlendMode),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center),
                        );

                    // Fill with live color swatch
                    col = col
                        .push(rule::horizontal(1).style(subtle_rule_style(p)))
                        .push(
                            row![
                                text("Preenchimento").size(12).color(p.text_primary),
                                space::horizontal(),
                            ]
                            .align_y(Alignment::Center),
                        )
                        .push(
                            row![
                                button(text("Cor").size(11.5))
                                    .padding([3, 5])
                                    .style(icon_button_style(p, false))
                                    .on_press(Message::SetPaint(None)),
                                button(text("Malha").size(11.5))
                                    .padding([3, 5])
                                    .style(icon_button_style(p, false))
                                    .on_press(Message::SetPaint(Some(Paint::MeshGradient {
                                        columns: 2,
                                        colors: ["#23356F", "#9378FF", "#34C5AE", "#F58B62"]
                                            .map(String::from)
                                            .to_vec(),
                                        opacity: 1.,
                                        visible: true
                                    }))),
                                button(text("Angular").size(11.5))
                                    .padding([3, 5])
                                    .style(icon_button_style(p, false))
                                    .on_press(Message::SetPaint(Some(Paint::AngularGradient {
                                        cx: 0.5,
                                        cy: 0.5,
                                        stops: [
                                            (0., "#23356F"),
                                            (0.33, "#9378FF"),
                                            (0.66, "#34C5AE"),
                                            (1., "#23356F")
                                        ]
                                        .map(|(offset, color)| GradientStop {
                                            offset,
                                            color: color.into()
                                        })
                                        .to_vec(),
                                        opacity: 1.,
                                        visible: true
                                    }))),
                                button(text("Linear").size(11.5))
                                    .padding([2, 7])
                                    .style(icon_button_style(p, false))
                                    .on_press(Message::AddGradientFill),
                            ]
                            .align_y(Alignment::Center),
                        );
                    if self.paint_colors.is_empty() {
                        col = col.push(
                            row![
                                container(space::horizontal())
                                    .width(22)
                                    .height(22)
                                    .style(swatch_style(&self.insp_fill, p)),
                                text_input("#FFFFFF", &self.insp_fill)
                                    .font(crate::theme::MONO)
                                    .on_input(Message::EditFill)
                                    .style(flat_input_style(p))
                                    .padding([4, 8])
                                    .size(11.5)
                                    .width(Length::Fill),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center),
                        );
                    } else {
                        for (line, colors) in self.paint_colors.chunks(2).enumerate() {
                            let mut inputs = Row::new().spacing(6).align_y(Alignment::Center);
                            for (k, hex) in colors.iter().enumerate() {
                                let index = 2 * line + k;
                                inputs = inputs
                                    .push(
                                        container(space::horizontal())
                                            .width(15)
                                            .height(18)
                                            .style(swatch_style(hex, p)),
                                    )
                                    .push(
                                        text_input("#FFFFFF", hex)
                                            .font(crate::theme::MONO)
                                            .on_input(move |v| Message::PaintColor(index, v))
                                            .style(flat_input_style(p))
                                            .padding([4, 5])
                                            .size(11.5)
                                            .width(Length::FillPortion(1)),
                                    );
                            }
                            col = col.push(inputs);
                        }
                    }
                    // Stroke with live color swatch
                    col = col
                        .push(rule::horizontal(1).style(subtle_rule_style(p)))
                        .push(text("Contorno").size(12).color(p.text_primary))
                        .push(
                            row![
                                container(space::horizontal())
                                    .width(22)
                                    .height(22)
                                    .style(swatch_style(&self.insp_stroke, p)),
                                text_input("Sem cor", &self.insp_stroke)
                                    .font(crate::theme::MONO)
                                    .on_input(Message::EditStroke)
                                    .style(flat_input_style(p))
                                    .padding([4, 8])
                                    .size(11.5)
                                    .width(Length::Fill),
                                text_input("1", &self.insp_stroke_w)
                                    .font(crate::theme::MONO)
                                    .on_input(Message::EditStrokeWidth)
                                    .style(flat_input_style(p))
                                    .padding([4, 6])
                                    .size(11.5)
                                    .width(Length::Fixed(42.0)),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center),
                        );

                    // Effects & Mask
                    col = col
                        .push(rule::horizontal(1).style(subtle_rule_style(p)))
                        .push(
                            row![
                                text("Efeitos").size(12).color(p.text_primary),
                                space::horizontal(),
                                button(text("+ Sombra").size(11.5))
                                    .padding([2, 7])
                                    .style(icon_button_style(p, false))
                                    .on_press(Message::AddDropShadow),
                            ]
                            .align_y(Alignment::Center),
                        );
                    for (index, effect) in n.effects.iter().enumerate() {
                        let (label, visible) = match effect {
                            Effect::DropShadow {
                                x,
                                y,
                                blur,
                                visible,
                                ..
                            } => (format!("Sombra externa · {x}, {y} · {blur} px"), visible),
                            Effect::InnerShadow {
                                x,
                                y,
                                blur,
                                visible,
                                ..
                            } => (format!("Sombra interna · {x}, {y} · {blur} px"), visible),
                            Effect::LayerBlur { radius, visible } => {
                                (format!("Desfoque · {radius} px"), visible)
                            }
                            Effect::BackgroundBlur { radius, visible } => {
                                (format!("Fundo desfocado · {radius} px"), visible)
                            }
                        };
                        col = col.push(
                            row![
                                text(if *visible {
                                    label
                                } else {
                                    format!("{label} (oculto)")
                                })
                                .width(Length::Fill)
                                .size(11.5),
                                button(text("Remover").size(11.5))
                                    .padding([3, 5])
                                    .style(danger_ghost_style(p))
                                    .on_press(Message::RemoveEffect(n.id.clone(), index))
                            ]
                            .spacing(4)
                            .align_y(Alignment::Center),
                        );
                    }
                    col = col.push(
                        checkbox(n.is_mask)
                            .label("Usar como máscara")
                            .size(14)
                            .text_size(11.5)
                            .on_toggle(Message::ToggleMask),
                    );

                    if n.node_type == NodeType::Text {
                        col = col
                            .push(rule::horizontal(1).style(subtle_rule_style(p)))
                            .push(text("Tipografia").size(12).color(p.text_primary))
                            .push(
                                text_input("Trecho em negrito", n.emphasis().unwrap_or(""))
                                    .on_input(Message::BoldPhrase)
                                    .style(flat_input_style(p))
                                    .padding([5, 8])
                                    .size(12),
                            )
                            .push(
                                text_input("Conteúdo", &self.insp_text)
                                    .on_input(Message::EditText)
                                    .style(flat_input_style(p))
                                    .padding([5, 8])
                                    .size(11.5),
                            )
                            .push(field(
                                "Tamanho",
                                &self.insp_font_size,
                                Message::EditFontSize,
                            ));
                    }

                    // Constraints
                    let c = n.constraints.unwrap_or_default();
                    col = col
                        .push(rule::horizontal(1).style(subtle_rule_style(p)))
                        .push(text("Restrições").size(12).color(p.text_primary))
                        .push(
                            row![
                                container(
                                    row![
                                        hint(
                                            button(text("E").size(11.5))
                                                .padding([3, 7])
                                                .style(segmented_item_style(
                                                    p,
                                                    c.horizontal == HorizontalConstraint::Left
                                                ))
                                                .on_press(Message::SetConstraintH(
                                                    HorizontalConstraint::Left
                                                )),
                                            "Esquerda",
                                            Position::Top
                                        ),
                                        hint(
                                            button(text("C").size(11.5))
                                                .padding([3, 7])
                                                .style(segmented_item_style(
                                                    p,
                                                    c.horizontal == HorizontalConstraint::Center
                                                ))
                                                .on_press(Message::SetConstraintH(
                                                    HorizontalConstraint::Center
                                                )),
                                            "Centro horizontal",
                                            Position::Top
                                        ),
                                        hint(
                                            button(text("D").size(11.5))
                                                .padding([3, 7])
                                                .style(segmented_item_style(
                                                    p,
                                                    c.horizontal == HorizontalConstraint::Right
                                                ))
                                                .on_press(Message::SetConstraintH(
                                                    HorizontalConstraint::Right
                                                )),
                                            "Direita",
                                            Position::Top
                                        ),
                                        hint(
                                            button(text("↔").size(11.5))
                                                .padding([3, 6])
                                                .style(segmented_item_style(
                                                    p,
                                                    c.horizontal == HorizontalConstraint::Stretch
                                                ))
                                                .on_press(Message::SetConstraintH(
                                                    HorizontalConstraint::Stretch
                                                )),
                                            "Esticar na horizontal",
                                            Position::Top
                                        ),
                                    ]
                                    .spacing(2)
                                )
                                .padding(2)
                                .style(segmented_track_style(p)),
                                space::horizontal(),
                                container(
                                    row![
                                        hint(
                                            button(text("T").size(11.5))
                                                .padding([3, 7])
                                                .style(segmented_item_style(
                                                    p,
                                                    c.vertical == VerticalConstraint::Top
                                                ))
                                                .on_press(Message::SetConstraintV(
                                                    VerticalConstraint::Top
                                                )),
                                            "Topo",
                                            Position::Top
                                        ),
                                        hint(
                                            button(text("C").size(11.5))
                                                .padding([3, 7])
                                                .style(segmented_item_style(
                                                    p,
                                                    c.vertical == VerticalConstraint::Center
                                                ))
                                                .on_press(Message::SetConstraintV(
                                                    VerticalConstraint::Center
                                                )),
                                            "Centro vertical",
                                            Position::Top
                                        ),
                                        hint(
                                            button(text("B").size(11.5))
                                                .padding([3, 7])
                                                .style(segmented_item_style(
                                                    p,
                                                    c.vertical == VerticalConstraint::Bottom
                                                ))
                                                .on_press(Message::SetConstraintV(
                                                    VerticalConstraint::Bottom
                                                )),
                                            "Base",
                                            Position::Top
                                        ),
                                        hint(
                                            button(text("↕").size(11.5))
                                                .padding([3, 6])
                                                .style(segmented_item_style(
                                                    p,
                                                    c.vertical == VerticalConstraint::Stretch
                                                ))
                                                .on_press(Message::SetConstraintV(
                                                    VerticalConstraint::Stretch
                                                )),
                                            "Esticar na vertical",
                                            Position::Top
                                        ),
                                    ]
                                    .spacing(2)
                                )
                                .padding(2)
                                .style(segmented_track_style(p)),
                            ]
                            .align_y(Alignment::Center),
                        );

                    if n.component_main == Some(true) {
                        col = col.push(
                            button(text("Criar variante").size(12))
                                .on_press(Message::NewVariant(n.id.clone())),
                        );
                    }
                    if let Some(src) = n
                        .component_id
                        .as_ref()
                        .and_then(|id| self.document.node(id))
                        .filter(|s| s.component_set_id.is_some())
                    {
                        col = col.push(text("Variante").size(12));
                        for v in self.document.nodes.iter().filter(|v| {
                            v.component_main == Some(true)
                                && v.component_set_id == src.component_set_id
                        }) {
                            col = col.push(
                                button(text(v.variant.as_deref().unwrap_or(&v.name)).size(12))
                                    .style(pill_button_style(p, src.id == v.id))
                                    .on_press(Message::Swap(n.id.clone(), v.id.clone())),
                            )
                        }
                    }
                    if n.source_id.is_some() && !n.instance_overrides.is_empty() {
                        col = col.push(
                            button(text("Restaurar propriedades").size(12))
                                .on_press(Message::ResetProperties(n.id.clone())),
                        );
                    }
                    if n.node_type == NodeType::Frame
                        && n.component_main != Some(true)
                        && n.source_id.is_none()
                    {
                        col = col.push(
                            button(
                                row![
                                    icons::component(12.5, p.text_primary),
                                    text("Criar componente").size(11.5),
                                ]
                                .spacing(6)
                                .align_y(Alignment::Center),
                            )
                            .width(Length::Fill)
                            .padding([6, 10])
                            .style(pill_button_style(p, false))
                            .on_press(Message::CreateComponent),
                        );
                    }

                    // Comments
                    col = col
                        .push(rule::horizontal(1).style(subtle_rule_style(p)))
                        .push(text("Comentários").size(12).color(p.text_primary))
                        .push(
                            row![
                                text_input("Escreva um comentário…", &self.comment_draft)
                                    .on_input(Message::CommentDraftChanged)
                                    .style(flat_input_style(p))
                                    .padding([4, 8])
                                    .size(11.5)
                                    .width(Length::Fill),
                                hint(
                                    button(icons::plus(12.0, p.text_secondary))
                                        .padding([5, 7])
                                        .style(pill_button_style(p, false))
                                        .on_press(Message::SubmitComment),
                                    "Enviar comentário",
                                    Position::Top
                                ),
                            ]
                            .spacing(4),
                        );
                    if let Some(studio) = &self.document.studio {
                        for cm in studio
                            .comments
                            .iter()
                            .filter(|c| c.node_id.as_deref() == Some(n.id.as_str()))
                        {
                            col = col.push(
                                text(format!("{}: {}", cm.author, cm.text))
                                    .size(11.5)
                                    .color(p.text_secondary),
                            );
                        }
                    }

                    // Delete action
                    col = col
                        .push(rule::horizontal(1).style(subtle_rule_style(p)))
                        .push(
                            button(
                                row![
                                    icons::trash(12.5, p.danger),
                                    text("Excluir camada").size(11.5),
                                ]
                                .spacing(6)
                                .align_y(Alignment::Center),
                            )
                            .width(Length::Fill)
                            .padding([6, 8])
                            .style(danger_ghost_style(p))
                            .on_press(Message::DeleteSelected),
                        );
                } else {
                    col = col
                        .push(text(if self.document.nodes.iter().any(|n|n.node_type==NodeType::Frame){"Nenhuma seleção"}else{"Crie seu primeiro frame"}).font(crate::theme::EDITORIAL).size(23).color(p.text_primary))
                        .push(
                            text("Selecione uma camada para ver as propriedades ou escolha uma ferramenta à esquerda.")
                                .size(11.5)
                                .color(p.text_muted),
                        );
                }
            }
            StudioMode::Prototype => {
                col = col
                    .push(text("Protótipo").size(12.5).color(p.text_primary))
                    .push(
                        text("Arraste de uma camada até um quadro principal para criar uma interação.")
                            .size(11.5)
                            .color(p.text_secondary),
                    )
                    .push(
                        button(
                            row![
                                icons::play(12.0, iced::Color::WHITE),
                                text("Iniciar prévia").size(11.5),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center),
                        )
                        .width(Length::Fill)
                        .padding([6, 12])
                        .style(pill_button_style(p, true))
                        .on_press(Message::OpenProtoPreview),
                    )
                    .push(rule::horizontal(1).style(subtle_rule_style(p)))
                    .push(
                        text(format!("Interações ({})", self.document.interactions.len()))
                            .size(11.5)
                            .color(p.text_secondary),
                    );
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
                        text(format!(
                            "{src} → {dst} ({})",
                            match inter.trigger {
                                TriggerType::Click => "clique",
                                TriggerType::Hover => "ao passar o mouse",
                                TriggerType::Key => "tecla",
                                TriggerType::Delay => "após espera",
                                TriggerType::Drag => "arrastar",
                            }
                        ))
                        .size(11.5)
                        .color(p.text_secondary),
                    );
                }
            }
            StudioMode::Dev => {
                col = col
                    .push(text("Exportar").size(12).color(p.text_primary))
                    .push(
                        row![
                            button(text("PNG 1x").size(11.5))
                                .padding([4, 8])
                                .style(pill_button_style(p, false))
                                .on_press(Message::ExportAsset("png1x")),
                            button(text("PNG 2x").size(11.5))
                                .padding([4, 8])
                                .style(pill_button_style(p, false))
                                .on_press(Message::ExportAsset("png2x")),
                            button(text("SVG").size(11.5))
                                .padding([4, 8])
                                .style(pill_button_style(p, false))
                                .on_press(Message::ExportAsset("svg")),
                        ]
                        .spacing(4),
                    )
                    .push(
                        row![
                            button(text("HTML").size(11.5))
                                .padding([4, 8])
                                .style(pill_button_style(p, false))
                                .on_press(Message::ExportAsset("html")),
                            button(text("React").size(11.5))
                                .padding([4, 8])
                                .style(pill_button_style(p, false))
                                .on_press(Message::ExportAsset("react")),
                            button(text("Tailwind").size(11.5))
                                .padding([4, 8])
                                .style(pill_button_style(p, false))
                                .on_press(Message::ExportAsset("tailwind")),
                        ]
                        .spacing(4),
                    )
                    .push(rule::horizontal(1).style(subtle_rule_style(p)));

                col = col.push(
                    button(text("Verificar e exportar React").size(12))
                        .padding([6, 10])
                        .style(pill_button_style(p, true))
                        .on_press(Message::ExportAsset("verified")),
                );
                if let Some(report) = &self.react_report {
                    col = col.push(text(report).size(12));
                }
                col = col.push(
                    button(text("Abrir pasta de entregas").size(12))
                        .style(pill_button_style(p, false))
                        .on_press(Message::Hub(hub::HubMsg::OpenExports)),
                );
                col = col.push(text("Camadas editáveis · tamanho fixo").size(12));
                for items in [
                    vec![
                        ("Vue", "vue-layers"),
                        ("Svelte", "svelte-layers"),
                        ("RN", "react-native-layers"),
                    ],
                    vec![("SwiftUI", "swiftui-layers"), ("Flutter", "flutter-layers")],
                ] {
                    let mut tools = Row::new().spacing(4);
                    for (label, key) in items {
                        tools = tools.push(
                            button(text(label).size(12))
                                .padding([5, 9])
                                .style(pill_button_style(p, false))
                                .on_press(Message::ExportAsset(key)),
                        );
                    }
                    col = col.push(tools);
                }
                col = col.push(text("Referências e recursos").size(12));
                for items in [
                    [("Vue", "vue"), ("Svelte", "svelte"), ("Tokens", "tokens")],
                    [
                        ("Flutter", "flutter"),
                        ("RN", "react-native"),
                        ("Protótipo", "prototype"),
                    ],
                ] {
                    let mut row = Row::new().spacing(4);
                    for (label, key) in items {
                        row = row.push(
                            button(text(label).size(11.5))
                                .padding([4, 8])
                                .style(pill_button_style(p, false))
                                .on_press(Message::ExportAsset(key)),
                        )
                    }
                    col = col.push(row)
                }
                col = col.push(
                    button(text("SwiftUI · referência PNG").size(12))
                        .style(pill_button_style(p, false))
                        .on_press(Message::ExportAsset("swiftui")),
                );
                if let Some(n) = self.primary_selected() {
                    col = col
                        .push(text("CSS").size(11.5).color(p.text_primary))
                        .push(
                            container(
                                text(node_css(&self.document, n))
                                    .font(crate::theme::MONO)
                                    .size(11.5),
                            )
                            .padding(8)
                            .width(Length::Fill)
                            .style(field_box_style(p)),
                        )
                        .push(text("Tailwind").size(11.5).color(p.text_primary))
                        .push(
                            container(
                                text(node_tailwind_classes(&self.document, n))
                                    .font(crate::theme::MONO)
                                    .size(11.5),
                            )
                            .padding(8)
                            .width(Length::Fill)
                            .style(field_box_style(p)),
                        )
                        .push(text("React TSX").size(11.5).color(p.text_primary))
                        .push(
                            container(
                                text(node_react_snippet(&self.document, n, true))
                                    .font(crate::theme::MONO)
                                    .size(11.5),
                            )
                            .padding(8)
                            .width(Length::Fill)
                            .style(field_box_style(p)),
                        );
                }

                let lint = lint_design(&self.document);
                let fixes = imhotep_export::review::text_fixes(&self.document);
                if !fixes.is_empty() {
                    col = col.push(
                        button(text(format!("Ajustar {} alturas de texto", fixes.len())).size(12))
                            .on_press(Message::RepairText),
                    )
                }
                col = col
                    .push(rule::horizontal(1).style(subtle_rule_style(p)))
                    .push(
                        text(format!(
                            "WCAG · {} erros, {} avisos",
                            lint.counts.error, lint.counts.warn
                        ))
                        .size(11.5)
                        .color(p.text_primary),
                    );
                for issue in lint.issues.iter().take(6) {
                    col = col.push(
                        text(format!(
                            "[{}] {}: {}",
                            issue.severity, issue.name, issue.message
                        ))
                        .size(11.5)
                        .color(p.text_secondary),
                    );
                }
            }
            StudioMode::Motion => {
                col = col
                    .push(text("Linha do tempo").size(12.5).color(p.text_primary))
                    .push(
                        text("Arraste o controle na base do canvas para visualizar a animação.")
                            .size(11.5)
                            .color(p.text_secondary),
                    )
                    .push(rule::horizontal(1).style(subtle_rule_style(p)));
                for a in &self.document.animations {
                    col = col.push(
                        container(
                            column![
                                text(&a.name).size(12),
                                text(format!(
                                    "{:.0} ms · {} · {} quadros-chave",
                                    a.duration,
                                    match &a.easing {
                                        imhotep_core::Easing::Linear => "Linear",
                                        imhotep_core::Easing::EaseIn => "Aceleração",
                                        imhotep_core::Easing::EaseOut => "Desaceleração",
                                        imhotep_core::Easing::EaseInOut => "Suave",
                                        imhotep_core::Easing::Spring { .. } => "Mola",
                                        imhotep_core::Easing::CubicBezier(..) => "Curva de Bézier",
                                    },
                                    a.keyframes.len()
                                ))
                                .size(11.5)
                                .color(p.text_muted),
                            ]
                            .spacing(2),
                        )
                        .padding(8)
                        .width(Length::Fill)
                        .style(field_box_style(p)),
                    );
                }
            }
        }

        container(scrollable(col).height(Length::Fill))
            .width(Length::Fixed(276.0))
            .height(Length::Fill)
            .style(sidebar_style(p))
            .into()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn variants_and_restored_instances_follow_main() {
        let dir = std::env::temp_dir().join(format!("studio-{}", new_id()));
        let (mut app, _) = StudioApp::new(dir.clone());
        let id = app.primary_selected().unwrap().id.clone();
        let _ = app.update(Message::CreateComponent);
        let _ = app.update(Message::NewVariant(id.clone()));
        let set = app
            .document
            .node(&id)
            .unwrap()
            .component_set_id
            .clone()
            .unwrap();
        assert_eq!(
            app.document
                .nodes
                .iter()
                .filter(|n| n.component_set_id.as_ref() == Some(&set))
                .count(),
            2
        );
        let _ = app.update(Message::InstantiateComponent(id.clone()));
        let instance = app.primary_selected().unwrap().id.clone();
        app.update_selected_field("radius", json!(13));
        let alt = app
            .document
            .nodes
            .iter()
            .find(|n| {
                n.component_set_id.as_ref() == Some(&set)
                    && n.component_main == Some(true)
                    && n.id != id
            })
            .unwrap()
            .id
            .clone();
        let _ = app.update(Message::Swap(instance.clone(), alt.clone()));
        let switched = app.document.node(&instance).unwrap();
        assert_eq!(switched.component_id.as_ref(), Some(&alt));
        assert_eq!(switched.radius, Some(13.));
        let _ = app.update(Message::Swap(instance.clone(), id.clone()));
        assert!(!app
            .document
            .node(&instance)
            .unwrap()
            .instance_overrides
            .is_empty());
        let _ = app.update(Message::ResetProperties(instance.clone()));
        assert!(app
            .document
            .node(&instance)
            .unwrap()
            .instance_overrides
            .is_empty());
        let mut changes = Map::new();
        changes.insert("radius".into(), json!(25));
        app.apply_ops(&[Operation::UpdateNode { id, changes }], "Teste");
        assert_eq!(
            json!(app.document.node(&instance).unwrap())["radius"].as_f64(),
            Some(25.)
        );
        drop(app);
        fs::remove_dir_all(dir).unwrap();
    }
    use super::*;

    #[test]
    fn shadow_controls_preserve_existing_effects_and_ignore_stale_targets() {
        let dir = std::env::temp_dir().join(format!("imhotep-effects-{}", new_id()));
        let (mut app, _) = StudioApp::new(dir.clone());
        let node = app.primary_selected().unwrap();
        let id = node.id.clone();
        let original = node.effects.clone();
        assert!(!original.is_empty());
        let _ = app.update(Message::AddDropShadow);
        let _ = app.update(Message::RemoveEffect("other".into(), 0));
        let effects = &app.primary_selected().unwrap().effects;
        assert_eq!(effects.len(), original.len() + 1);
        assert_eq!(&effects[..original.len()], original.as_slice());
        let _ = app.update(Message::RemoveEffect(id, original.len()));
        assert_eq!(app.primary_selected().unwrap().effects, original);
        drop(app);
        fs::remove_dir_all(dir).unwrap();
    }
}
