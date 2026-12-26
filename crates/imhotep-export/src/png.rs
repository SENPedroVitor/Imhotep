use imhotep_core::Document;
use resvg::usvg::{Options, Tree};
use tiny_skia::{Pixmap, Transform};

use crate::svg::render_svg_body;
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
    raster(doc, frame_id, scale.clamp(0.25, 4.), 8192, false)
}
pub fn thumbnail(doc: &Document, edge: u32) -> ExportResult<Vec<u8>> {
    raster(doc, None, 1., edge.clamp(64, 1600), true)
}
fn raster(
    doc: &Document,
    frame_id: Option<&str>,
    scale: f32,
    edge: u32,
    fit: bool,
) -> ExportResult<Vec<u8>> {
    let svg_str = render_svg_body(doc, frame_id);

    let mut opt = Options::default();
    static FONTS: std::sync::OnceLock<std::sync::Arc<resvg::usvg::fontdb::Database>> =
        std::sync::OnceLock::new();
    opt.fontdb = FONTS
        .get_or_init(|| {
            let mut opt = Options::default();
            for (_, bytes) in imhotep_core::fonts::FACES {
                opt.fontdb_mut().load_font_data(bytes.to_vec());
            }
            for bytes in imhotep_core::fonts::BOLD {
                opt.fontdb_mut().load_font_data(bytes.to_vec());
            }
            opt.fontdb_mut().load_system_fonts();
            opt.fontdb
        })
        .clone();

    let tree = Tree::from_str(&svg_str, &opt).map_err(|e| ExportError::Svg(e.to_string()))?;
    let size = tree.size();
    let scale = if fit {
        scale.min(edge as f32 / size.width().max(size.height()))
    } else {
        scale
    };
    let width = ((size.width() * scale).ceil() as u32).clamp(1, edge);
    let height = ((size.height() * scale).ceil() as u32).clamp(1, edge);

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
