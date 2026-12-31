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
    if let Some(fid) = frame_id {
        if doc.node(fid).is_none() {
            return Err(ExportError::MissingNode(fid.to_string()));
        }
    }
    let svg_str = render_svg_body(doc, frame_id);

    let tree = parse_tree(&svg_str)?;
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

fn parse_tree(svg_str: &str) -> ExportResult<Tree> {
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

    let tree = Tree::from_str(svg_str, &opt).map_err(|e| ExportError::Svg(e.to_string()))?;
    Ok(tree)
}

/// Limit the allocation to the viewport even for very large or distant artboards.
pub fn viewport_rgba(
    doc: &Document,
    page: &str,
    rects: &std::collections::HashMap<String, imhotep_layout::ComputedRect>,
    size: [u32; 2],
    camera: [f64; 3],
    dark: bool,
) -> ExportResult<Vec<u8>> {
    let [w, h] = size;
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 16_777_216 {
        return Err(ExportError::Png("Viewport inválida".into()));
    }
    let [x, y, z] = camera;
    let mut defs = String::new();
    let mut body = String::new();
    let mut index = 0;
    for root in doc.nodes.iter().filter(|n| {
        n.visible && n.parent_id.is_none() && n.page_id.as_deref().unwrap_or("page-1") == page
    }) {
        crate::svg::render_node_svg(doc, root, rects, &mut defs, &mut body, &mut index);
    }
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}"><defs>{defs}</defs><g transform="translate({x} {y}) scale({z})">{body}</g></svg>"#
    );
    let tree = parse_tree(&svg)?;
    let mut pixmap =
        Pixmap::new(w, h).ok_or_else(|| ExportError::Png("Viewport inválida".into()))?;
    let [r, g, b] = if dark { [10, 10, 9] } else { [236, 234, 228] };
    pixmap.fill(tiny_skia::Color::from_rgba8(r, g, b, 255));
    resvg::render(&tree, Transform::identity(), &mut pixmap.as_mut());
    Ok(pixmap.take())
}
