use std::collections::HashMap;
use std::fmt::Write as _;

use imhotep_core::icons::icon_svg;
use imhotep_core::shapes::node_local_path;
use imhotep_core::vector::serialize_svg_path;
use imhotep_core::{
    parse_hex_color, BlendMode, Document, Effect, Node, NodeType, Paint, StrokeStyle,
};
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
    let rects = compute_layout(doc);

    let (vx, vy, vw, vh, roots): (f64, f64, f64, f64, Vec<&Node>) = if let Some(fid) = frame_id {
        if let (Some(node), Some(r)) = (doc.node(fid), rects.get(fid)) {
            (r.x, r.y, r.width, r.height, vec![node])
        } else {
            (0.0, 0.0, 800.0, 600.0, Vec::new())
        }
    } else {
        let page = default_export_page(doc);
        let roots: Vec<&Node> = doc
            .nodes
            .iter()
            .filter(|n| n.parent_id.is_none() && n.visible && node_on_page(n, page))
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

    render_siblings(doc, &roots, &rects, &mut defs, &mut body, &mut def_counter);

    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{vw:.2}" height="{vh:.2}" viewBox="{vx:.2} {vy:.2} {vw:.2} {vh:.2}"><defs>{defs}</defs>{body}</svg>"#
    )
}

fn default_export_page(doc: &Document) -> &str {
    doc.pages.first().map(|p| p.id.as_str()).unwrap_or("page-1")
}

fn node_on_page(node: &Node, page: &str) -> bool {
    node.page_id.as_deref().unwrap_or("page-1") == page
}

fn render_siblings(
    doc: &Document,
    siblings: &[&Node],
    rects: &HashMap<String, ComputedRect>,
    defs: &mut String,
    body: &mut String,
    def_counter: &mut usize,
) {
    let mut clip_open = false;
    for child in siblings {
        if child.is_mask {
            if let Some(r) = rects.get(&child.id) {
                if clip_open {
                    body.push_str("</g>");
                }
                *def_counter += 1;
                let cid = format!("mask-{}", *def_counter);
                write_mask_clip(child, r, &cid, defs);
                let _ = write!(
                    body,
                    r#"<g clip-path="url(#{cid})" data-mask-id="{}">"#,
                    escape_xml(&child.id)
                );
                clip_open = true;
                continue;
            }
        }
        render_node_svg(doc, child, rects, defs, body, def_counter);
    }
    if clip_open {
        body.push_str("</g>");
    }
}

fn write_mask_clip(node: &Node, r: &ComputedRect, cid: &str, defs: &mut String) {
    let path = node_local_path(node, r.width, r.height);
    let d = serialize_svg_path(&path);
    let mut transform = format!("translate({:.2} {:.2})", r.x, r.y);
    if let Some(rot) = node.rotation {
        if rot.abs() > 1e-4 {
            let _ = write!(
                transform,
                " rotate({:.2} {:.2} {:.2})",
                rot,
                r.width / 2.0,
                r.height / 2.0
            );
        }
    }
    let _ = write!(
        defs,
        r#"<clipPath id="{cid}" clipPathUnits="userSpaceOnUse"><path d="{}" transform="{transform}"/></clipPath>"#,
        escape_xml(&d)
    );
}

fn render_node_svg(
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
        let blend_style = blend_style_attr(node.blend_mode);
        let _ = write!(
            body,
            r#"<g data-composite-id="{}"{opacity_attr}{blend_style}>"#,
            escape_xml(&node.id)
        );
    }

    let filter_attr = effects_filter_attr(&node.effects, defs, def_counter);

    let fills = node.effective_fills(doc);
    let visible_fills: Vec<&Paint> = fills.iter().filter(|p| is_paint_visible(p)).collect();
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
            emit_filled_shapes(
                body,
                defs,
                def_counter,
                &visible_fills,
                &visible_strokes,
                |body, fill, stroke, extra| {
                    let _ = write!(
                        body,
                        r#"<rect width="{:.2}" height="{:.2}" rx="{rad:.2}" ry="{rad:.2}" {fill} {stroke}{extra}/>"#,
                        r.width, r.height
                    );
                },
            );
        }
        NodeType::Ellipse => {
            emit_filled_shapes(
                body,
                defs,
                def_counter,
                &visible_fills,
                &visible_strokes,
                |body, fill, stroke, extra| {
                    let _ = write!(
                        body,
                        r#"<ellipse cx="{:.2}" cy="{:.2}" rx="{:.2}" ry="{:.2}" {fill} {stroke}{extra}/>"#,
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
            emit_filled_shapes(
                body,
                defs,
                def_counter,
                &visible_fills,
                &visible_strokes,
                |body, fill, stroke, extra| {
                    let _ = write!(
                        body,
                        r#"<path d="{}" {fill} {stroke} stroke-linecap="round" stroke-linejoin="round"{extra}/>"#,
                        escape_xml(&d)
                    );
                },
            );
        }
        NodeType::Text => {
            emit_text(doc, node, r, &visible_fills, body, defs, def_counter);
        }
        NodeType::Icon => {
            if let Some(icon_name) = node.icon.as_deref() {
                if let Some(markup) = icon_svg(icon_name) {
                    let sx = r.width / 24.0;
                    let sy = r.height / 24.0;
                    let paints: Vec<&Paint> = if visible_fills.is_empty() {
                        Vec::new()
                    } else {
                        visible_fills.clone()
                    };
                    if paints.is_empty() {
                        let _ = write!(
                            body,
                            r##"<g transform="scale({sx:.3} {sy:.3})" fill="none" stroke="#242735" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">{markup}</g>"##
                        );
                    } else {
                        for paint in paints {
                            let (col, opacity) = paint_svg_parts(paint, defs, def_counter);
                            let opacity_attr = opacity_attr("stroke", opacity);
                            let _ = write!(
                                body,
                                r#"<g transform="scale({sx:.3} {sy:.3})" fill="none" stroke="{col}"{opacity_attr} stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">{markup}</g>"#
                            );
                        }
                    }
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

    body.push_str("</g>");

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
            if let Some(cid) = &clip_id {
                let _ = write!(body, r#"<g clip-path="url(#{cid})">"#);
            }
            render_siblings(doc, &children, rects, defs, body, def_counter);
            if clip_id.is_some() {
                body.push_str("</g>");
            }
        }
    }

    if needs_composite {
        body.push_str("</g>");
    }
}

fn emit_text(
    doc: &Document,
    node: &Node,
    r: &ComputedRect,
    visible_fills: &[&Paint],
    body: &mut String,
    defs: &mut String,
    def_counter: &mut usize,
) {
    let fs = doc.resolve_number(node, "fontSize").unwrap_or(16.0);
    let fam = node.font_family.as_deref().unwrap_or("Inter");
    let fw = node.font_weight.unwrap_or(400);
    let content = node.text.as_deref().unwrap_or("");
    let (lines, _) = wrap_text_lines(content, fs, fw, fam, r.width);
    if lines.is_empty() {
        return;
    }

    let default_fill = Paint::Solid {
        color: "#181920".into(),
        opacity: 1.0,
        visible: true,
    };
    let paints: Vec<&Paint> = if visible_fills.is_empty() {
        vec![&default_fill]
    } else {
        visible_fills.to_vec()
    };

    for paint in paints {
        let (fill, opacity) = paint_svg_parts(paint, defs, def_counter);
        let opacity_attr = opacity_attr("fill", opacity);
        let _ = write!(
            body,
            r#"<text font-family="{}" font-size="{fs:.2}" font-weight="{fw}" fill="{fill}"{opacity_attr} text-anchor="start">"#,
            escape_xml(fam)
        );
        for line in &lines {
            let _ = write!(
                body,
                r#"<tspan x="{:.2}" y="{:.2}">{}</tspan>"#,
                line.x,
                line.y,
                escape_xml(&line.text)
            );
        }
        body.push_str("</text>");
    }
}

fn emit_filled_shapes(
    body: &mut String,
    defs: &mut String,
    def_counter: &mut usize,
    fills: &[&Paint],
    strokes: &[&StrokeStyle],
    mut emit: impl FnMut(&mut String, &str, &str, &str),
) {
    if fills.is_empty() && strokes.is_empty() {
        emit(
            body,
            r#"fill="none""#,
            r#"stroke="none" stroke-width="0.00""#,
            "",
        );
        return;
    }
    for paint in fills {
        let (fill, opacity) = paint_svg_parts(paint, defs, def_counter);
        let fill_attr = format!(r#"fill="{fill}""#);
        let extra = opacity_attr("fill", opacity);
        emit(
            body,
            &fill_attr,
            r#"stroke="none" stroke-width="0.00""#,
            &extra,
        );
    }
    for st in strokes {
        let (stroke, opacity) = paint_svg_parts(&st.paint, defs, def_counter);
        let stroke_attr = format!(r#"stroke="{stroke}" stroke-width="{:.2}""#, st.width);
        let mut extra = opacity_attr("stroke", opacity);
        if !st.dash.is_empty() {
            let dash = st
                .dash
                .iter()
                .map(|v| format!("{v:.2}"))
                .collect::<Vec<_>>()
                .join(" ");
            let _ = write!(extra, r#" stroke-dasharray="{dash}""#);
        }
        emit(body, r#"fill="none""#, &stroke_attr, &extra);
    }
}

fn blend_style_attr(mode: BlendMode) -> String {
    match mode {
        BlendMode::Normal => String::new(),
        other => {
            let css_mode = serde_json::to_string(&other)
                .unwrap_or_else(|_| "\"normal\"".into())
                .trim_matches('"')
                .to_string();
            format!(r#" style="mix-blend-mode:{css_mode}""#)
        }
    }
}

fn effects_filter_attr(effects: &[Effect], defs: &mut String, def_counter: &mut usize) -> String {
    let visible: Vec<&Effect> = effects
        .iter()
        .filter(|e| effect_visible(e) && !matches!(e, Effect::BackgroundBlur { .. }))
        .collect();
    if visible.is_empty() {
        return String::new();
    }

    *def_counter += 1;
    let fid = format!("fx-{}", *def_counter);
    let mut primitives = String::new();
    let mut last = "SourceGraphic".to_string();
    let mut step = 0usize;

    for eff in visible {
        step += 1;
        let result = format!("e{step}");
        match eff {
            Effect::DropShadow {
                x, y, blur, color, ..
            } => {
                let (flood, flood_opacity) = split_color_opacity(color, 1.0);
                let _ = write!(
                    primitives,
                    r#"<feDropShadow in="{last}" dx="{x:.2}" dy="{y:.2}" stdDeviation="{:.2}" flood-color="{flood}" flood-opacity="{flood_opacity:.3}" result="{result}"/>"#,
                    (blur / 2.0).max(0.0)
                );
            }
            Effect::InnerShadow {
                x, y, blur, color, ..
            } => {
                let (flood, flood_opacity) = split_color_opacity(color, 1.0);
                let _ = write!(
                    primitives,
                    r#"<feOffset in="{last}" dx="{x:.2}" dy="{y:.2}" result="{result}-off"/><feGaussianBlur in="{result}-off" stdDeviation="{:.2}" result="{result}-blur"/><feComposite in="{result}-blur" in2="{last}" operator="arithmetic" k2="-1" k3="1" result="{result}-inv"/><feFlood flood-color="{flood}" flood-opacity="{flood_opacity:.3}" result="{result}-color"/><feComposite in="{result}-color" in2="{result}-inv" operator="in" result="{result}-shadow"/><feComposite in="{result}-shadow" in2="{last}" operator="over" result="{result}"/>"#,
                    (blur / 2.0).max(0.0)
                );
            }
            Effect::LayerBlur { radius, .. } => {
                let _ = write!(
                    primitives,
                    r#"<feGaussianBlur in="{last}" stdDeviation="{:.2}" result="{result}"/>"#,
                    (radius / 2.0).max(0.0)
                );
            }
            Effect::BackgroundBlur { .. } => unreachable!(),
        }
        last = result;
    }

    let _ = write!(
        defs,
        r#"<filter id="{fid}" x="-80%" y="-80%" width="260%" height="260%" color-interpolation-filters="sRGB">{primitives}</filter>"#
    );
    format!(r#" filter="url(#{fid})""#)
}

fn effect_visible(eff: &Effect) -> bool {
    match eff {
        Effect::DropShadow { visible, .. }
        | Effect::InnerShadow { visible, .. }
        | Effect::LayerBlur { visible, .. }
        | Effect::BackgroundBlur { visible, .. } => *visible,
    }
}

fn is_paint_visible(p: &Paint) -> bool {
    match p {
        Paint::Solid { visible, .. }
        | Paint::LinearGradient { visible, .. }
        | Paint::RadialGradient { visible, .. }
        | Paint::AngularGradient { visible, .. } => *visible,
    }
}

fn paint_opacity(paint: &Paint) -> f64 {
    match paint {
        Paint::Solid { opacity, .. }
        | Paint::LinearGradient { opacity, .. }
        | Paint::RadialGradient { opacity, .. }
        | Paint::AngularGradient { opacity, .. } => *opacity,
    }
}

fn paint_svg_parts(paint: &Paint, defs: &mut String, def_counter: &mut usize) -> (String, f64) {
    let opacity = paint_opacity(paint).clamp(0.0, 1.0);
    match paint {
        Paint::Solid { color, .. } => {
            let (rgb, alpha) = split_color_opacity(color, 1.0);
            (rgb, (alpha * opacity).clamp(0.0, 1.0))
        }
        Paint::LinearGradient { angle, stops, .. } => {
            *def_counter += 1;
            let gid = format!("grad-{}", *def_counter);
            let rad = angle.to_radians();
            let x1 = 50.0 - 50.0 * rad.cos();
            let y1 = 50.0 - 50.0 * rad.sin();
            let x2 = 50.0 + 50.0 * rad.cos();
            let y2 = 50.0 + 50.0 * rad.sin();
            let _ = write!(
                defs,
                r#"<linearGradient id="{gid}" x1="{x1:.1}%" y1="{y1:.1}%" x2="{x2:.1}%" y2="{y2:.1}%">"#
            );
            write_gradient_stops(defs, stops);
            defs.push_str("</linearGradient>");
            (format!("url(#{gid})"), opacity)
        }
        Paint::RadialGradient { cx, cy, stops, .. }
        | Paint::AngularGradient { cx, cy, stops, .. } => {
            *def_counter += 1;
            let gid = format!("rgrad-{}", *def_counter);
            let radius = match paint {
                Paint::RadialGradient { r, .. } => *r,
                _ => 0.5,
            };
            let _ = write!(
                defs,
                r#"<radialGradient id="{gid}" cx="{:.1}%" cy="{:.1}%" r="{:.1}%">"#,
                cx * 100.0,
                cy * 100.0,
                radius * 100.0
            );
            write_gradient_stops(defs, stops);
            defs.push_str("</radialGradient>");
            (format!("url(#{gid})"), opacity)
        }
    }
}

fn write_gradient_stops(defs: &mut String, stops: &[imhotep_core::GradientStop]) {
    for s in stops {
        let (color, alpha) = split_color_opacity(&s.color, 1.0);
        let _ = write!(
            defs,
            r#"<stop offset="{:.1}%" stop-color="{color}" stop-opacity="{alpha:.3}"/>"#,
            s.offset * 100.0
        );
    }
}

fn split_color_opacity(color: &str, extra: f64) -> (String, f64) {
    if let Some((r, g, b, a)) = parse_hex_color(color) {
        (
            format!("#{r:02X}{g:02X}{b:02X}"),
            ((a as f64) / 255.0 * extra).clamp(0.0, 1.0),
        )
    } else {
        (escape_xml(color), extra.clamp(0.0, 1.0))
    }
}

fn opacity_attr(kind: &str, opacity: f64) -> String {
    if (opacity - 1.0).abs() < 1e-3 {
        String::new()
    } else {
        format!(r#" {kind}-opacity="{opacity:.3}""#)
    }
}
