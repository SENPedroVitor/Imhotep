pub mod code;
pub mod png;
pub mod svg;

pub use code::{export_code, node_css, node_react_snippet, node_tailwind_classes, CodeFormat};
pub use png::{render_png, render_png_scaled};
pub use svg::{escape_xml, render_svg};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ExportError {
    #[error("Erro SVG/resvg: {0}")]
    Svg(String),
    #[error("Erro PNG: {0}")]
    Png(String),
    #[error("Erro JSON: {0}")]
    Json(#[from] serde_json::Error),
}

pub type ExportResult<T> = Result<T, ExportError>;
pub mod semantic;
