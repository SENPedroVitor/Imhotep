use imhotep_core::{validate_document, Document, Node};
use imhotep_export::{export_code, render_png_scaled, CodeFormat};
use std::time::Instant;

#[test]
fn document_capacity_roundtrip_layout_and_export() {
    let mut doc = Document::blank("Capacity");
    doc.nodes.clear();
    let mut frame = Node::new_frame("Board", 0., 0., 1000., 800.);
    frame.id = "board".into();
    doc.nodes.push(frame);
    for i in 0..1999 {
        let mut tile = Node::new_rect("Tile", (i % 50 * 20) as f64, (i / 50 * 20) as f64, 16., 16.);
        tile.id = format!("tile-{i}");
        tile.parent_id = Some("board".into());
        doc.nodes.push(tile);
    }
    let start = Instant::now();
    let json = serde_json::to_vec(&doc).unwrap();
    let doc = validate_document(serde_json::from_slice(&json).unwrap()).unwrap();
    let layout = imhotep_layout::compute_layout(&doc);
    assert_eq!(layout.len(), 2000);
    assert!(layout.contains_key("tile-1998"));
    let geometry = start.elapsed();
    let react = export_code(&doc, CodeFormat::React, Some("board")).unwrap();
    assert!(react.contains("tile-1998"));
    let png = render_png_scaled(&doc, Some("board"), 1.).unwrap();
    let bitmap = tiny_skia::Pixmap::decode_png(&png).unwrap();
    assert_eq!((bitmap.width(), bitmap.height()), (1000, 800));
    eprintln!(
        "2000 layers: reload + layout {geometry:?}, including React + PNG {:?}",
        start.elapsed()
    );
    let mut over = doc;
    over.nodes.push(Node::new_rect("Extra", 0., 0., 10., 10.));
    assert!(validate_document(over).is_err());
}

#[test]
fn software_viewport_respects_camera_and_page() {
    use imhotep_export::png::viewport_rgba;
    let mut doc = Document::blank("CPU");
    let n = &mut doc.nodes[0];
    n.radius = None;
    n.fill = Some("#123456".into());
    let page = n.page_id.clone().unwrap();
    let rects = imhotep_layout::compute_layout(&doc);
    let camera = [4., 4., 2.];
    let rgba = viewport_rgba(&doc, &page, &rects, [16, 16], camera, false).unwrap();
    assert_eq!(&rgba[..4], &[236, 234, 228, 255]);
    assert_eq!(&rgba[1020..], &[18, 52, 86, 255]);
    let empty = viewport_rgba(&doc, "other", &rects, [16, 16], camera, true).unwrap();
    assert_eq!(&empty[1020..], &[10, 10, 9, 255]);
    assert!(viewport_rgba(&doc, &page, &rects, [u32::MAX, u32::MAX], camera, true).is_err());
}
