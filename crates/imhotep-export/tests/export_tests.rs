use imhotep_core::Document;
use imhotep_export::{export_code, node_css, node_tailwind_classes, render_png_scaled, render_svg, CodeFormat};

#[test]
fn exports_svg_png_html_react_tailwind() {
    let doc = Document::sample_studio();

    let svg = render_svg(&doc, Some("frame-login"));
    assert!(svg.starts_with("<svg"));
    assert!(svg.contains("Bem-vindo ao Imhotep"));

    let png1 = render_png_scaled(&doc, Some("frame-login"), 1.0).unwrap();
    assert_eq!(&png1[..8], b"\x89PNG\r\n\x1a\n");
    let png2 = render_png_scaled(&doc, Some("frame-login"), 2.0).unwrap();
    assert!(png2.len() > png1.len());

    let html = export_code(&doc, CodeFormat::Html, Some("frame-login")).unwrap();
    assert!(html.contains("<!doctype html>"));

    let react = export_code(&doc, CodeFormat::React, Some("frame-login")).unwrap();
    assert!(react.contains("export default function Design"));

    let tw = export_code(&doc, CodeFormat::Tailwind, Some("frame-login")).unwrap();
    assert!(tw.contains("flex flex-col"));

    let btn = doc.node("node-btn").unwrap();
    let css = node_css(&doc, btn);
    assert!(css.contains("border-radius: 12px;"));
    let cls = node_tailwind_classes(&doc, btn);
    assert!(cls.contains("rounded-[12px]"));
}

#[test]
fn mesh_survives_svg_png_and_react() {
    use imhotep_core::{Node, Paint};
    let mut doc = Document::blank("Mesh");
    let mut frame = Node::new_frame("Grid", 0., 0., 128., 128.);
    frame.id = "grid".into();
    let mut paint = Paint::MeshGradient {
        columns: 2,
        colors: ["#ff0000", "#00ff00", "#0000ff", "#ffffff"].map(String::from).to_vec(),
        opacity: 1.,
        visible: true,
    };
    frame.fills.push(paint.clone());
    doc.nodes.push(frame);
    let rgba = paint.texture_pixels(128.,128.).unwrap();
    assert_eq!(&rgba[0..4], &[255, 0, 0, 255]);
    if let Paint::MeshGradient { columns, .. } = &mut paint { *columns = 0; }
    assert!(paint.texture_pixels(128.,128.).is_none());
    let png = render_png_scaled(&doc, Some("grid"), 1.).unwrap();
    let pix = tiny_skia::Pixmap::decode_png(&png).unwrap();
    assert!(pix.pixel(5, 5).unwrap().red() > 220);
    assert!(pix.pixel(5, 5).unwrap().green() < 30);
    assert!(pix.pixel(120, 5).unwrap().green() > 220);
    assert!(pix.pixel(5, 120).unwrap().blue() > 220);
    let react = export_code(&doc, CodeFormat::React, Some("grid")).unwrap();
    assert!(react.contains("data:image/svg+xml;base64"));
}
