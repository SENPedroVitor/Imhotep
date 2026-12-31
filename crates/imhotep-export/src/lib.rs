pub mod code;
mod delivery;
mod layers;
pub mod png;
pub mod review;
pub mod svg;
pub mod text;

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
    #[error("Frame ou nó '{0}' não encontrado no documento. Consulte describe_document ou get_document_tree para listar os IDs disponíveis.")]
    MissingNode(String),
}

pub type ExportResult<T> = Result<T, ExportError>;
pub mod semantic;

/// Compare independent renders. Keep strict pixel counts separate from AA heuristics.
pub fn compare_png(a: &[u8], b: &[u8]) -> Result<serde_json::Value, String> {
    let decode = |data: &[u8]| {
        let mut reader =
            image::ImageReader::with_format(std::io::Cursor::new(data), image::ImageFormat::Png);
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(8192);
        limits.max_image_height = Some(8192);
        limits.max_alloc = Some(128 * 1024 * 1024);
        reader.limits(limits);
        reader
            .decode()
            .map(|img| img.into_rgba8())
            .map_err(|e| e.to_string())
    };
    let (a, b) = (decode(a)?, decode(b)?);
    let perceptual = desigma_diff::compare(&a, &b, &Default::default());
    let strict = desigma_diff::compare(
        &a,
        &b,
        &desigma_diff::DiffOptions {
            detect_aa: false,
            ..Default::default()
        },
    );
    Ok(serde_json::json!({"strict":strict,"antialias":perceptual}))
}

pub fn compare_frames(
    doc: &imhotep_core::Document,
    reference: &str,
    actual: &str,
) -> Result<serde_json::Value, String> {
    let render = |id: &str| {
        let frame = doc.node(id).ok_or("Frame ausente")?;
        if frame.node_type != imhotep_core::NodeType::Frame
            || frame.width > 8192.
            || frame.height > 8192.
            || frame.width * frame.height > 16000000.
        {
            return Err("Informe frames de até 16 MP e 8192 px por lado".to_owned());
        }
        render_png(doc, Some(id)).map_err(|e| e.to_string())
    };

    compare_png(&render(reference)?, &render(actual)?)
}
mod react;
