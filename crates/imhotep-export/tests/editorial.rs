use imhotep_core::{apply_operations, build_screen, Document, ScreenSpec};
use imhotep_export::{render_png, render_svg};

#[test]
fn editorial_heading_and_default_body_export_together() {
    let doc = Document::blank("Editorial");
    let spec: ScreenSpec = serde_json::from_value(serde_json::json!({
        "name":"Studio",
        "elements":[
            {"kind":"heading","text":"Estúdio","fontFamily":"Newsreader"},
            {"kind":"text","text":"Conteúdo"}
        ]
    }))
    .unwrap();
    let (frame, ops) = build_screen(&spec, &doc).unwrap();
    let doc = apply_operations(&doc, &ops).unwrap();
    let svg = render_svg(&doc, Some(&frame));
    assert!(svg.contains("font-family:'Newsreader';src:url(data:font/ttf;base64,"));
    assert!(svg.contains("font-family=\"Inter\""));
    assert!(render_png(&doc, Some(&frame))
        .unwrap()
        .starts_with(b"\x89PNG"));
}
