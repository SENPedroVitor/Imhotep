use std::collections::HashMap;
use std::fmt::Write as _;

use imhotep_core::icons::icon_svg;
use imhotep_core::shapes::node_local_path;
use imhotep_core::vector::serialize_svg_path;
use imhotep_core::{BlendMode, Document, Effect, Node, NodeType, Paint, StrokeStyle};
use imhotep_layout::{compute_layout, ComputedRect};

use crate::text::wrap_text_lines;

pub fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// Renders an entire page or a single frame into a standalone SVG document.
pub fn render_svg(doc: &Document, frame_id: Option<&str>) -> String {
    use base64::Engine;
    let mut svg = render_svg_body(doc, frame_id);
    let mut css = String::new();
    for (name, bytes) in imhotep_core::fonts::FACES {
        if svg.contains(&format!("font-family=\"{name}\"")) {
            let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
            let _=write!(css,"@font-face{{font-family:'{name}';src:url(data:font/ttf;base64,{encoded}) format('truetype');font-weight:100 900}}");
        }
    }
    if !css.is_empty() {
        svg.insert_str(
            svg.find("<defs>").unwrap() + 6,
            &format!("<style>{css}</style>"),
        );
    }
    svg
}

pub fn render_svg_body(doc: &Document, frame_id: Option<&str>) -> String {
    let rects = compute_layout(doc);

    let (vx, vy, vw, vh, roots): (f64, f64, f64, f64, Vec<&Node>) = if let Some(fid) = frame_id {
        if let (Some(node), Some(r)) = (doc.node(fid), rects.get(fid)) {
            (r.x, r.y, r.width, r.height, vec![node])
        } else {
            (0.0, 0.0, 800.0, 600.0, Vec::new())
        }
    } else {
        let page = doc.pages.first().map(|p| p.id.as_str()).unwrap_or("page-1");
        let roots: Vec<&Node> = doc
            .nodes
            .iter()
            .filter(|n| {
                n.parent_id.is_none()
                    && n.visible
                    && n.page_id.as_deref().unwrap_or("page-1") == page
            })
            .collect();
        if roots.is_empty() {
            (0.0, 0.0, 800.0, 600.0, roots)
        } else {
            let mut min_x = f64::INFINITY;
            let mut min_y = f64::INFINITY;
            let mut max_x = f64::NEG_INFINITY;
            let mut max_y = f64::NEG_INFINITY;
            for rnode in &roots {
                if let Some(r) = rects.get(&rnode.id) {
                    min_x = min_x.min(r.x);
                    min_y = min_y.min(r.y);
                    max_x = max_x.max(r.right());
                    max_y = max_y.max(r.bottom());
                }
            }
            (
                min_x,
                min_y,
                (max_x - min_x).max(1.0),
                (max_y - min_y).max(1.0),
                roots,
            )
        }
    };

    let mut defs = String::new();
    let mut body = String::new();
    let mut def_counter = 0usize;

    for root in roots {
        render_node_svg(doc, root, &rects, &mut defs, &mut body, &mut def_counter);
    }

    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{vw:.2}" height="{vh:.2}" viewBox="{vx:.2} {vy:.2} {vw:.2} {vh:.2}"><defs>{defs}</defs>{body}</svg>"#
    )
}

pub(crate) fn render_node_svg(
    doc: &Document,
    node: &Node,
    rects: &HashMap<String, ComputedRect>,
    defs: &mut String,
    body: &mut String,
    def_counter: &mut usize,
) {
    if !node.visible {
        return;
    }
    let Some(r) = rects.get(&node.id) else {
        return;
    };

    let mut transforms = Vec::new();
    transforms.push(format!("translate({:.2} {:.2})", r.x, r.y));
    if let Some(rot) = node.rotation {
        if rot.abs() > 1e-4 {
            transforms.push(format!(
                "rotate({:.2} {:.2} {:.2})",
                rot,
                r.width / 2.0,
                r.height / 2.0
            ));
        }
    }

    let opacity = node.opacity.unwrap_or(1.0);
    let needs_composite = opacity < 0.999 || node.blend_mode != BlendMode::Normal;
    if needs_composite {
        let opacity_attr = if opacity < 0.999 {
            format!(r#" opacity="{opacity:.3}""#)
        } else {
            String::new()
        };
        let blend_style = match node.blend_mode {
            BlendMode::Normal => String::new(),
            other => {
                let css_mode = serde_json::to_string(&other)
                    .unwrap_or_else(|_| "\"normal\"".into())
                    .trim_matches('"')
                    .to_string();
                format!(r#" style="mix-blend-mode:{css_mode}""#)
            }
        };
        let _ = write!(
            body,
            r#"<g data-composite-id="{}"{opacity_attr}{blend_style}>"#,
            escape_xml(&node.id)
        );
    }

    let mut filters = String::new();
    let mut layers = String::new();
    for (i, eff) in node.effects.iter().enumerate().rev() {
        if let Effect::DropShadow {
            x,
            y,
            blur,
            spread,
            color,
            visible: true,
        } = eff
        {
            let mut input = "SourceAlpha".to_owned();
            if *spread != 0. {
                let op = if *spread > 0. { "dilate" } else { "erode" };
                let _ = write!(
                    filters,
                    r#"<feMorphology in="SourceAlpha" operator="{op}" radius="{}" result="spread{i}"/>"#,
                    spread.abs()
                );
                input = format!("spread{i}");
            }
            let _ = write!(
                filters,
                r#"<feGaussianBlur in="{input}" stdDeviation="{}"/><feOffset dx="{x}" dy="{y}" result="offset{i}"/><feFlood flood-color="{}"/><feComposite in2="offset{i}" operator="in" result="shadow{i}"/>"#,
                blur / 2.,
                escape_xml(color)
            );
            let _ = write!(layers, r#"<feMergeNode in="shadow{i}"/>"#);
        }
    }
    if !layers.is_empty() {
        let _ = write!(
            filters,
            r#"<feMerge>{layers}<feMergeNode in="SourceGraphic"/></feMerge>"#
        );
    }
    for (i, eff) in node.effects.iter().enumerate() {
        if let Effect::LayerBlur {
            radius,
            visible: true,
        } = eff
        {
            let _ = write!(
                filters,
                r#"<feGaussianBlur stdDeviation="{}" result="blur{i}"/>"#,
                radius / 2.
            );
        }
        if let Effect::InnerShadow {
            x,
            y,
            blur,
            color,
            visible: true,
            ..
        } = eff
        {
            let _ = write!(
                filters,
                r#"<feOffset dx="{x}" dy="{y}" result="innerOff{i}"/><feGaussianBlur in="innerOff{i}" stdDeviation="{}" result="innerBlur{i}"/><feComposite in="innerBlur{i}" in2="SourceAlpha" operator="arithmetic" k2="-1" k3="1" result="innerInv{i}"/><feFlood flood-color="{}" result="innerColor{i}"/><feComposite in="innerColor{i}" in2="innerInv{i}" operator="in" result="inner{i}"/><feComposite in="inner{i}" in2="SourceGraphic" operator="over" result="innerOver{i}"/>"#,
                blur / 2.,
                escape_xml(color)
            );
        }
    }
    let mut filter_attr = String::new();
    if !filters.is_empty() {
        *def_counter += 1;
        let fid = format!("eff-{}", *def_counter);
        let _ = write!(
            defs,
            r#"<filter id="{fid}" x="-100%" y="-100%" width="300%" height="300%" color-interpolation-filters="sRGB">{filters}</filter>"#
        );
        filter_attr = format!(r#" filter="url(#{fid})""#);
    }

    let fills = node.effective_fills(doc);
    let visible_fills: Vec<&Paint> = fills.iter().filter(|p| is_paint_visible(p)).collect();
    let fill_attr = if let Some(first) = visible_fills.first() {
        paint_to_svg_attr(first, defs, def_counter, r.width, r.height)
    } else {
        "none".to_string()
    };

    let strokes = node.effective_strokes(doc);
    let visible_strokes: Vec<&StrokeStyle> = strokes
        .iter()
        .filter(|st| is_paint_visible(&st.paint) && st.width > 0.0)
        .collect();

    let _ = write!(
        body,
        r#"<g data-node-id="{}" transform="{}"{filter_attr}>"#,
        escape_xml(&node.id),
        transforms.join(" ")
    );

    match node.node_type {
        NodeType::Frame | NodeType::Rectangle => {
            let rad = doc.resolve_number(node, "radius").unwrap_or(0.0);
            emit_paint_layers(
                body,
                defs,
                def_counter,
                r.width,
                r.height,
                &visible_fills,
                &visible_strokes,
                |body, fill, stroke, stroke_w, extra| {
                    let _ = write!(
                        body,
                        r#"<rect width="{:.2}" height="{:.2}" rx="{rad:.2}" ry="{rad:.2}" fill="{fill}" stroke="{stroke}" stroke-width="{stroke_w:.2}"{extra}/>"#,
                        r.width, r.height
                    );
                },
            );
        }
        NodeType::Ellipse => {
            emit_paint_layers(
                body,
                defs,
                def_counter,
                r.width,
                r.height,
                &visible_fills,
                &visible_strokes,
                |body, fill, stroke, stroke_w, extra| {
                    let _ = write!(
                        body,
                        r#"<ellipse cx="{:.2}" cy="{:.2}" rx="{:.2}" ry="{:.2}" fill="{fill}" stroke="{stroke}" stroke-width="{stroke_w:.2}"{extra}/>"#,
                        r.width / 2.0,
                        r.height / 2.0,
                        r.width / 2.0,
                        r.height / 2.0
                    );
                },
            );
        }
        NodeType::Line | NodeType::Arrow | NodeType::Polygon | NodeType::Star | NodeType::Path => {
            let path = node_local_path(node, r.width, r.height);
            let d = serialize_svg_path(&path);
            emit_paint_layers(
                body,
                defs,
                def_counter,
                r.width,
                r.height,
                &visible_fills,
                &visible_strokes,
                |body, fill, stroke, stroke_w, extra| {
                    let _ = write!(
                        body,
                        r#"<path d="{}" fill="{fill}" stroke="{stroke}" stroke-width="{stroke_w:.2}" stroke-linecap="round" stroke-linejoin="round"{extra}/>"#,
                        escape_xml(&d)
                    );
                },
            );
        }
        NodeType::Text => {
            let fs = doc.resolve_number(node, "fontSize").unwrap_or(16.0);
            let fam = node.font_family.as_deref().unwrap_or("Inter");
            let fw = node.font_weight.unwrap_or(400);
            let paints: Vec<&Paint> = if visible_fills.is_empty() {
                Vec::new()
            } else {
                visible_fills.clone()
            };
            let content = node.text.as_deref().unwrap_or("");
            let (tx, ty) = imhotep_layout::responsive::cell_origin(node, r.height, fs);
            let (lines, _) = wrap_text_lines(content, fs, fw, fam, r.width);
            let text_paints: Vec<String> = if paints.is_empty() {
                vec!["#181920".into()]
            } else {
                paints
                    .iter()
                    .map(|p| paint_to_svg_attr(p, defs, def_counter, r.width, r.height))
                    .collect()
            };
            for text_fill in text_paints {
                let _ = write!(
                    body,
                    r#"<text font-family="{}" font-size="{fs:.2}" font-weight="{fw}" fill="{text_fill}" text-anchor="start">"#,
                    escape_xml(fam)
                );
                for line in &lines {
                    let inner = emphasize_line(&line.text, node.emphasis());
                    let _ = write!(
                        body,
                        r#"<tspan x="{:.2}" y="{:.2}">{inner}</tspan>"#,
                        tx + line.x,
                        ty + line.y
                    );
                }
                body.push_str("</text>");
            }
        }
        NodeType::Icon => {
            if let Some(icon_name) = node.icon.as_deref() {
                if let Some(markup) = icon_svg(icon_name) {
                    let sx = r.width / 24.0;
                    let sy = r.height / 24.0;
                    let col = if fill_attr == "none" {
                        "#242735"
                    } else {
                        &fill_attr
                    };
                    let _ = write!(
                        body,
                        r#"<g transform="scale({sx:.3} {sy:.3})" fill="none" stroke="{col}" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">{markup}</g>"#
                    );
                }
            }
        }
        NodeType::Avatar => {
            if let Some(props) = node.avatar.as_ref() {
                body.push_str(&imhotep_core::avatar_svg_fragment(
                    &node.id, &node.name, props, r.width, r.height,
                ));
            }
        }
        NodeType::Image => {
            if let Some(src) = node.src.as_deref() {
                let _ = write!(
                    body,
                    r#"<image width="{:.2}" height="{:.2}" href="{}" preserveAspectRatio="xMidYMid slice"/>"#,
                    r.width,
                    r.height,
                    escape_xml(src)
                );
            }
        }
    }

    if node.node_type == NodeType::Frame {
        let children = doc.children_of(&node.id);
        if !children.is_empty() {
            let clip_id = if node.clip == Some(true) {
                *def_counter += 1;
                let cid = format!("clip-{}", *def_counter);
                let rad = doc.resolve_number(node, "radius").unwrap_or(0.0);
                let _ = write!(
                    defs,
                    r#"<clipPath id="{cid}"><rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" rx="{rad:.2}" ry="{rad:.2}"/></clipPath>"#,
                    r.x, r.y, r.width, r.height
                );
                Some(cid)
            } else {
                None
            };
            body.push_str("</g>");
            if let Some(cid) = &clip_id {
                let _ = write!(body, r#"<g clip-path="url(#{cid})">"#);
            }
            let mut masked = false;
            for child in children {
                if child.is_mask && child.visible {
                    if let Some(m) = rects.get(&child.id) {
                        if masked {
                            body.push_str("</g>");
                        }
                        *def_counter += 1;
                        let cid = format!("mask-{}", *def_counter);
                        let path = node_local_path(child, m.width, m.height);
                        let d = serialize_svg_path(&path);
                        let _ = write!(
                            defs,
                            r#"<clipPath id="{cid}"><path d="{d}" transform="translate({} {}) rotate({} {} {})"/></clipPath>"#,
                            m.x,
                            m.y,
                            child.rotation.unwrap_or_default(),
                            m.width / 2.,
                            m.height / 2.
                        );
                        let _ = write!(body, r#"<g clip-path="url(#{cid})">"#);
                        masked = true;
                    }
                    continue;
                }
                render_node_svg(doc, child, rects, defs, body, def_counter);
            }
            if masked {
                body.push_str("</g>");
            }
            if clip_id.is_some() {
                body.push_str("</g>");
            }
            if needs_composite {
                body.push_str("</g>");
            }
            return;
        }
    }

    body.push_str("</g>");
    if needs_composite {
        body.push_str("</g>");
    }
}

fn emphasize_line(line: &str, phrase: Option<&str>) -> String {
    if let Some(phrase) = phrase {
        line.split(phrase)
            .map(escape_xml)
            .collect::<Vec<_>>()
            .join(&format!(
                "<tspan font-weight=\"700\">{}</tspan>",
                escape_xml(phrase)
            ))
    } else {
        escape_xml(line)
    }
}

fn emit_paint_layers(
    body: &mut String,
    defs: &mut String,
    def_counter: &mut usize,
    w: f64,
    h: f64,
    fills: &[&Paint],
    strokes: &[&StrokeStyle],
    mut emit: impl FnMut(&mut String, &str, &str, f64, &str),
) {
    if fills.is_empty() && strokes.is_empty() {
        emit(body, "none", "none", 0.0, "");
        return;
    }
    for paint in fills {
        let fill = paint_to_svg_attr(paint, defs, def_counter, w, h);
        emit(body, &fill, "none", 0.0, "");
    }
    for st in strokes {
        let stroke = paint_to_svg_attr(&st.paint, defs, def_counter, w, h);
        let extra = if st.dash.is_empty() {
            String::new()
        } else {
            format!(
                r#" stroke-dasharray="{}""#,
                st.dash
                    .iter()
                    .map(|v| format!("{v:.2}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            )
        };
        emit(body, "none", &stroke, st.width, &extra);
    }
}

pub(crate) fn is_paint_visible(p: &Paint) -> bool {
    match p {
        Paint::MeshGradient { visible, .. }
        | Paint::Solid { visible, .. }
        | Paint::LinearGradient { visible, .. }
        | Paint::RadialGradient { visible, .. }
        | Paint::AngularGradient { visible, .. } => *visible,
    }
}

pub(crate) fn paint_to_svg_attr(
    paint: &Paint,
    defs: &mut String,
    def_counter: &mut usize,
    w: f64,
    h: f64,
) -> String {
    use imhotep_core::model::{format_hex_color, parse_hex_color};
    let rgba = |color: &str, opacity: f64| {
        if let Some((r, g, b, a)) = parse_hex_color(color) {
            format_hex_color(r, g, b, (a as f64 * opacity.clamp(0., 1.)).round() as u8)
        } else {
            escape_xml(color)
        }
    };
    *def_counter += 1;
    let gid = format!("grad-{}", *def_counter);
    let (kind, stops, opacity) = match paint {
        Paint::MeshGradient { .. } | Paint::AngularGradient { .. } => {
            use base64::Engine;
            let (width, height) = Paint::texture_size(w, h);
            let Some(png) = paint
                .texture_pixels(w, h)
                .and_then(|pixels| {
                    tiny_skia::Pixmap::from_vec(pixels, tiny_skia::IntSize::from_wh(width, height)?)
                })
                .and_then(|p| p.encode_png().ok())
            else {
                return "none".into();
            };
            let data = base64::engine::general_purpose::STANDARD.encode(png);
            defs.push_str(&format!(r#"<pattern id="{gid}" width="{w}" height="{h}" patternUnits="userSpaceOnUse"><image width="{w}" height="{h}" preserveAspectRatio="none" href="data:image/png;base64,{data}"/></pattern>"#));
            return format!("url(#{gid})");
        }
        Paint::Solid { color, opacity, .. } => return rgba(color, *opacity),
        Paint::LinearGradient {
            angle,
            stops,
            opacity,
            ..
        } => {
            let rad = angle.to_radians();
            let dx = w * rad.cos() / 2.;
            let dy = h * rad.sin() / 2.;
            let _ = write!(
                defs,
                r#"<linearGradient id="{gid}" gradientUnits="userSpaceOnUse" x1="{}" y1="{}" x2="{}" y2="{}">"#,
                w / 2. - dx,
                h / 2. - dy,
                w / 2. + dx,
                h / 2. + dy
            );
            ("linearGradient", stops, *opacity)
        }
        Paint::RadialGradient {
            cx,
            cy,
            r,
            stops,
            opacity,
            ..
        } => {
            let _ = write!(
                defs,
                r#"<radialGradient id="{gid}" gradientUnits="userSpaceOnUse" cx="{}" cy="{}" r="{}">"#,
                cx * w,
                cy * h,
                (r * w.max(h)).max(1.)
            );
            ("radialGradient", stops, *opacity)
        }
    };
    for stop in stops {
        let _ = write!(
            defs,
            r#"<stop offset="{}" stop-color="{}"/>"#,
            stop.offset,
            rgba(&stop.color, opacity)
        );
    }
    let _ = write!(defs, "</{kind}>");
    format!("url(#{gid})")
}
