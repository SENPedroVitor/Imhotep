mod spatial;
pub mod interaction;
pub mod program;
pub mod renderer;
pub mod scene;

pub use interaction::{Camera, ResizeHandle, SmartGuide};
pub use program::{CanvasEvent, CanvasTool, DesignCanvas, StudioMode};
pub use renderer::{VelloCanvasPipeline, VelloCanvasPrimitive};

use iced::widget::shader;
use iced::Length;
use imhotep_core::Document;
use imhotep_layout::ComputedRect;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Non-interactive design layer. Previews never participate in hit testing or undo.
#[derive(Debug)]
pub struct DesignPreview {
    pub document: Document,
    pub layout: HashMap<String, ComputedRect>,
}

/// Snapshot of editor state passed into the GPU Vello canvas each frame.
#[derive(Debug, Clone)]
pub struct CanvasProps {
    pub preview: Option<Arc<DesignPreview>>,
    pub agents:Vec<(String,f64,f64)>,
    pub document: Arc<Document>,
    pub layout: Arc<HashMap<String, ComputedRect>>,
    pub active_page: String,
    pub selected: HashSet<String>,
    pub hovered: Option<String>,
    pub tool: CanvasTool,
    pub mode: StudioMode,
    pub camera: Camera,
    pub show_grid: bool,
    pub show_rulers: bool,
    pub snap_to_grid: bool,
    pub dark_canvas: bool,
    pub inline_editing: Option<String>,
    pub vector_editing: Option<String>,
    pub animation_time_ms: f64,
    pub agent_state: imhotep_core::avatar::AvatarState,
    pub agent_elapsed_ms: f64,
    pub alt_pressed: bool,
}

pub fn design_canvas<'a, Message: 'a>(
    props: CanvasProps,
    on_event: impl Fn(CanvasEvent) -> Message + 'a,
) -> iced::Element<'a, Message> {
    iced::Element::from(
        shader(DesignCanvas::new(props))
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .map(on_event)
}
