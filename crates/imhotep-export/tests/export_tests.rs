use imhotep_core::Document;
use imhotep_export::{
    export_code, node_css, node_tailwind_classes, render_png_scaled, render_svg, CodeFormat,
};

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
        colors: ["#ff0000", "#00ff00", "#0000ff", "#ffffff"]
            .map(String::from)
            .to_vec(),
        opacity: 1.,
        visible: true,
    };
    frame.fills.push(paint.clone());
    doc.nodes.push(frame);
    let rgba = paint.texture_pixels(128., 128.).unwrap();
    assert_eq!(&rgba[0..4], &[255, 0, 0, 255]);
    if let Paint::MeshGradient { columns, .. } = &mut paint {
        *columns = 0;
    }
    assert!(paint.texture_pixels(128., 128.).is_none());
    let png = render_png_scaled(&doc, Some("grid"), 1.).unwrap();
    let pix = tiny_skia::Pixmap::decode_png(&png).unwrap();
    assert!(pix.pixel(5, 5).unwrap().red() > 220);
    assert!(pix.pixel(5, 5).unwrap().green() < 30);
    assert!(pix.pixel(120, 5).unwrap().green() > 220);
    assert!(pix.pixel(5, 120).unwrap().blue() > 220);
    let react = export_code(&doc, CodeFormat::React, Some("grid")).unwrap();
    assert!(react.contains("data:image/svg+xml;base64"));
}

fn decode_png(bytes: &[u8]) -> tiny_skia::Pixmap {
    tiny_skia::Pixmap::decode_png(bytes).expect("PNG válido")
}

fn pixel(pixmap: &tiny_skia::Pixmap, x: u32, y: u32) -> (u8, u8, u8, u8) {
    let p = pixmap.pixel(x, y).expect("pixel dentro do PNG");
    (p.red(), p.green(), p.blue(), p.alpha())
}

fn solid(color: &str, opacity: f64) -> imhotep_core::Paint {
    imhotep_core::Paint::Solid {
        color: color.into(),
        opacity,
        visible: true,
    }
}

#[test]
fn text_wraps_to_node_width_with_tspans_and_newlines() {
    use imhotep_core::Node;
    let mut doc = Document::blank("Wrap");
    doc.nodes.clear();
    let mut frame = Node::new_frame("Tela", 0.0, 0.0, 240.0, 180.0);
    frame.id = "frame-wrap".into();
    frame.page_id = Some("page-1".into());
    frame.fill = Some("#FFFFFF".into());

    let mut text = Node::new_text(
        "Parágrafo",
        12.0,
        12.0,
        90.0,
        150.0,
        "Design vetorial nativo em Rust com GPU Vello e agentes MCP.\nSegunda linha explícita.",
    );
    text.id = "node-wrap-text".into();
    text.parent_id = Some(frame.id.clone());
    text.page_id = Some("page-1".into());
    text.font_size = Some(16.0);
    text.fill = Some("#181920".into());
    doc.nodes.extend([frame, text]);

    let svg = render_svg(&doc, Some("frame-wrap"));
    let tspan_count = svg.matches("<tspan ").count();
    assert!(
        tspan_count >= 3,
        "esperava várias linhas em <tspan>, obtido {tspan_count}: {svg}"
    );
    assert!(
        svg.contains("Segunda linha") || svg.contains("explícita") || svg.contains("explicita")
    );
    assert!(svg.contains(r#"text-anchor="start""#));

    let png = decode_png(&render_png_scaled(&doc, Some("frame-wrap"), 1.0).unwrap());
    let mut ink_rows = 0u32;
    for y in 12..160 {
        let mut dark = false;
        for x in 12..110 {
            let (r, g, b, a) = pixel(&png, x, y);
            if a > 0 && r < 80 && g < 80 && b < 80 {
                dark = true;
                break;
            }
        }
        if dark {
            ink_rows += 1;
        }
    }
    assert!(
        ink_rows >= 24,
        "o PNG deveria mostrar várias faixas de texto quebrado, ink_rows={ink_rows}"
    );

    let mut wide = doc.clone();
    wide.node_mut("node-wrap-text").unwrap().width = 400.0;
    wide.node_mut("frame-wrap").unwrap().width = 440.0;
    let wide_svg = render_svg(&wide, Some("frame-wrap"));
    assert!(
        wide_svg.matches("<tspan ").count() < tspan_count,
        "caixa larga deve quebrar menos linhas"
    );
}

#[test]
fn sibling_mask_clips_following_nodes() {
    use imhotep_core::Node;
    let mut doc = Document::blank("Mask");
    doc.nodes.clear();
    let mut frame = Node::new_frame("Tela", 0.0, 0.0, 200.0, 200.0);
    frame.id = "frame-mask".into();
    frame.page_id = Some("page-1".into());
    frame.fill = Some("#FFFFFF".into());
    frame.clip = Some(false);

    let mut backdrop = Node::new_rect("Fundo", 0.0, 0.0, 200.0, 200.0);
    backdrop.id = "node-backdrop".into();
    backdrop.parent_id = Some(frame.id.clone());
    backdrop.page_id = Some("page-1".into());
    backdrop.fill = Some("#FF0000".into());
    backdrop.radius = Some(0.0);

    let mut mask = Node::new_ellipse("Máscara", 50.0, 50.0, 100.0, 100.0);
    mask.id = "node-mask".into();
    mask.parent_id = Some(frame.id.clone());
    mask.page_id = Some("page-1".into());
    mask.is_mask = true;
    mask.fill = Some("#000000".into());

    let mut overlay = Node::new_rect("Overlay", 0.0, 0.0, 200.0, 200.0);
    overlay.id = "node-overlay".into();
    overlay.parent_id = Some(frame.id.clone());
    overlay.page_id = Some("page-1".into());
    overlay.fill = Some("#0000FF".into());
    overlay.radius = Some(0.0);

    doc.nodes.extend([frame, backdrop, mask, overlay]);

    let svg = render_svg(&doc, Some("frame-mask"));
    assert!(svg.contains("<clipPath id=\"mask-"));
    assert!(!svg.contains("data-node-id=\"node-mask\""));

    let png = decode_png(&render_png_scaled(&doc, Some("frame-mask"), 1.0).unwrap());
    let outside = pixel(&png, 10, 10);
    let inside = pixel(&png, 100, 100);
    assert!(
        outside.0 > 200 && outside.2 < 40,
        "fora da máscara o overlay azul deve ser recortado, pixel={outside:?}"
    );
    assert!(
        inside.2 > 200 && inside.0 < 40,
        "dentro da máscara o overlay azul deve aparecer, pixel={inside:?}"
    );
}

#[test]
fn exports_all_fills_strokes_and_effect_chain() {
    use imhotep_core::{Effect, Node, StrokeStyle};
    let mut doc = Document::blank("Paints");
    doc.nodes.clear();
    let mut frame = Node::new_frame("Tela", 0.0, 0.0, 160.0, 160.0);
    frame.id = "frame-paints".into();
    frame.page_id = Some("page-1".into());
    frame.fill = Some("#FFFFFF".into());

    let mut rect = Node::new_rect("Camadas", 20.0, 20.0, 80.0, 80.0);
    rect.id = "node-layers".into();
    rect.parent_id = Some(frame.id.clone());
    rect.page_id = Some("page-1".into());
    rect.radius = Some(0.0);
    rect.fills = vec![solid("#FF0000", 1.0), solid("#0000FF", 0.5)];
    rect.strokes = vec![
        StrokeStyle {
            paint: solid("#00FF00", 1.0),
            width: 4.0,
            align: Default::default(),
            dash: vec![6.0, 3.0],
        },
        StrokeStyle {
            paint: solid("#111111", 1.0),
            width: 2.0,
            align: Default::default(),
            dash: Vec::new(),
        },
    ];
    rect.effects = vec![
        Effect::DropShadow {
            x: 0.0,
            y: 8.0,
            blur: 12.0,
            spread: 0.0,
            color: "#00000080".into(),
            visible: true,
        },
        Effect::DropShadow {
            x: 4.0,
            y: 0.0,
            blur: 6.0,
            spread: 0.0,
            color: "#FF00AA".into(),
            visible: true,
        },
        Effect::InnerShadow {
            x: 0.0,
            y: 2.0,
            blur: 4.0,
            spread: 0.0,
            color: "#00000066".into(),
            visible: true,
        },
        Effect::LayerBlur {
            radius: 1.5,
            visible: true,
        },
    ];
    doc.nodes.extend([frame, rect]);

    let svg = render_svg(&doc, Some("frame-paints"));
    assert!(svg.contains("#FF0000") || svg.contains("#ff0000") || svg.contains("#FF0000FF"));
    assert!(svg.contains("stroke-dasharray=\"6.00 3.00\""));
    assert!(svg.contains("shadow0") || svg.contains("shadow1"));
    assert!(svg.contains("inner0") || svg.contains("innerInv"));
    assert!(svg.contains("<feGaussianBlur"));
    assert_eq!(svg.matches("<filter ").count(), 1);

    let png = decode_png(&render_png_scaled(&doc, Some("frame-paints"), 1.0).unwrap());
    let center = pixel(&png, 60, 60);
    assert!(
        center.2 > center.0,
        "o segundo fill azul semitransparente deve prevalecer sobre o vermelho, pixel={center:?}"
    );
}

#[test]
fn frame_opacity_and_blend_apply_to_children() {
    use imhotep_core::{BlendMode, Node};
    let mut doc = Document::blank("Opacity");
    doc.nodes.clear();
    let mut frame = Node::new_frame("Tela", 0.0, 0.0, 80.0, 80.0);
    frame.id = "frame-opacity".into();
    frame.page_id = Some("page-1".into());
    frame.fill = Some("#FFFFFF".into());

    let mut group = Node::new_frame("Grupo", 0.0, 0.0, 80.0, 80.0);
    group.id = "node-group".into();
    group.parent_id = Some(frame.id.clone());
    group.page_id = Some("page-1".into());
    group.fill = Some("none".into());
    group.opacity = Some(0.5);

    let mut child = Node::new_rect("Filho", 0.0, 0.0, 80.0, 80.0);
    child.id = "node-child".into();
    child.parent_id = Some(group.id.clone());
    child.page_id = Some("page-1".into());
    child.fill = Some("#FF0000".into());
    child.radius = Some(0.0);
    doc.nodes.extend([frame, group, child]);

    let svg = render_svg(&doc, Some("frame-opacity"));
    assert!(svg.contains("data-composite-id=\"node-group\""));
    assert!(svg.contains("opacity=\"0.500\""));
    let group_open = svg.find("data-composite-id=\"node-group\"").unwrap();
    let child_pos = svg.find("data-node-id=\"node-child\"").unwrap();
    assert!(child_pos > group_open);

    let png = decode_png(&render_png_scaled(&doc, Some("frame-opacity"), 1.0).unwrap());
    let sample = pixel(&png, 40, 40);
    assert!(
        sample.0 > 180 && sample.1 > 80 && sample.1 < 180,
        "vermelho a 50% sobre branco deve ficar rosado, pixel={sample:?}"
    );

    let mut blended = doc.clone();
    blended.node_mut("frame-opacity").unwrap().fill = Some("#0000FF".into());
    {
        let group = blended.node_mut("node-group").unwrap();
        group.opacity = Some(1.0);
        group.blend_mode = BlendMode::Multiply;
        group.fill = Some("none".into());
    }
    let blend_svg = render_svg(&blended, Some("frame-opacity"));
    assert!(blend_svg.contains("mix-blend-mode:multiply"));
    let blend_png = decode_png(&render_png_scaled(&blended, Some("frame-opacity"), 1.0).unwrap());
    let multiplied = pixel(&blend_png, 40, 40);
    assert!(
        multiplied.0 < 40 && multiplied.1 < 40 && multiplied.2 < 40,
        "multiply do filho vermelho sobre o frame azul deve escurecer, pixel={multiplied:?}"
    );
}

#[test]
fn missing_frame_png_returns_error_and_default_export_stays_on_first_page() {
    use imhotep_core::Node;
    let err = render_png_scaled(&Document::sample_studio(), Some("frame-inexistente"), 1.0)
        .unwrap_err()
        .to_string();
    assert!(err.contains("frame-inexistente"));

    let mut doc = Document::blank("Páginas");
    doc.pages.push(imhotep_core::Page {
        id: "page-2".into(),
        name: "Página 2".into(),
    });
    let mut first = Node::new_frame("P1", 0.0, 0.0, 80.0, 80.0);
    first.id = "frame-page-1".into();
    first.page_id = Some("page-1".into());
    first.fill = Some("#FF0000".into());
    let mut second = Node::new_frame("P2", 400.0, 0.0, 80.0, 80.0);
    second.id = "frame-page-2".into();
    second.page_id = Some("page-2".into());
    second.fill = Some("#0000FF".into());
    doc.nodes = vec![first, second];

    let svg = render_svg(&doc, None);
    assert!(svg.contains("frame-page-1"));
    assert!(!svg.contains("frame-page-2"));
    assert!(svg.contains("width=\"80.00\""));

    let png = decode_png(&render_png_scaled(&doc, None, 1.0).unwrap());
    assert_eq!(png.width(), 80);
    assert_eq!(png.height(), 80);
    let sample = pixel(&png, 40, 40);
    assert!(sample.0 > 200 && sample.2 < 40, "pixel={sample:?}");
}
