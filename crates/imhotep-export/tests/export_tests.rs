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
