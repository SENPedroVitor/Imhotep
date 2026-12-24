use imhotep_core::Document;
use resvg::usvg::{Options, Tree};
use tiny_skia::{Pixmap, Transform};

use crate::svg::render_svg;
use crate::{ExportError, ExportResult};

/// Renders a frame (or the whole document) directly to PNG bytes without any browser or Sharp dependency.
pub fn render_png(doc: &Document, frame_id: Option<&str>) -> ExportResult<Vec<u8>> {
    render_png_scaled(doc, frame_id, 1.0)
}

/// Renders at `@1x`, `@2x`, `@3x`, etc.
pub fn render_png_scaled(
    doc: &Document,
    frame_id: Option<&str>,
    scale: f32,
) -> ExportResult<Vec<u8>> {
    let scale = scale.clamp(0.25, 4.0);
    if let Some(fid) = frame_id {
        if doc.node(fid).is_none() {
            return Err(ExportError::MissingNode(fid.to_string()));
        }
    }
    let svg_str = render_svg(doc, frame_id);

    let mut opt = Options::default();
    opt.fontdb_mut().load_system_fonts();

    let tree = Tree::from_str(&svg_str, &opt).map_err(|e| ExportError::Svg(e.to_string()))?;
    let size = tree.size();
    let width = ((size.width() * scale).ceil() as u32).clamp(1, 8192);
    let height = ((size.height() * scale).ceil() as u32).clamp(1, 8192);

    let mut pixmap = Pixmap::new(width, height)
        .ok_or_else(|| ExportError::Png("Falha ao alocar pixmap".into()))?;
    resvg::render(
        &tree,
        Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );

    pixmap
        .encode_png()
        .map_err(|e| ExportError::Png(e.to_string()))
}
