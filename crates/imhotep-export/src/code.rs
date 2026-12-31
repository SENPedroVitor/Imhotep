use imhotep_core::{Document, LayoutMode, Node, NodeType, Paint};
use serde::{Deserialize, Serialize};

use crate::svg::{escape_xml, render_svg};
use crate::ExportResult;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CodeFormat {
    #[serde(rename = "vue-layers")]
    VueLayers,
    #[serde(rename = "svelte-layers")]
    SvelteLayers,
    #[serde(rename = "react-native-layers")]
    NativeLayers,
    #[serde(rename = "flutter-layers")]
    FlutterLayers,
    #[serde(rename = "swiftui-layers")]
    SwiftLayers,

    Html,
    React,
    Tailwind,
    Vue,
    Svelte,
    Flutter,
    #[serde(rename = "react-native")]
    ReactNative,
    SwiftUI,
    Tokens,
    Prototype,
}

/// Returns clean CSS declarations for Dev Mode inspection of a single node.
pub fn node_css(doc: &Document, node: &Node) -> String {
    let mut lines = Vec::new();
    lines.push(format!("width: {:.0}px;", node.width));
    lines.push(format!("height: {:.0}px;", node.height));
    if let Some(fill) = doc.resolve_color(node, "fill") {
        if fill != "none" {
            let prop = if node.node_type == NodeType::Text {
                "color"
            } else {
                "background"
            };
            lines.push(format!("{prop}: {fill};"));
        }
    }
    if let Some(Paint::LinearGradient { angle, stops, .. }) = node.fills.first() {
        let stop_str: Vec<String> = stops
            .iter()
            .map(|s| format!("{} {:.0}%", s.color, s.offset * 100.0))
            .collect();
        lines.push(format!(
            "background: linear-gradient({angle:.0}deg, {});",
            stop_str.join(", ")
        ));
    }
    if let Some(stroke) = doc.resolve_color(node, "stroke") {
        if stroke != "none" {
            let sw = doc.resolve_number(node, "strokeWidth").unwrap_or(1.0);
            lines.push(format!("border: {sw:.0}px solid {stroke};"));
        }
    }
    if let Some(rad) = doc.resolve_number(node, "radius") {
        if rad > 0.0 {
            lines.push(format!("border-radius: {rad:.0}px;"));
        }
    }
    if let Some(op) = node.opacity {
        if (op - 1.0).abs() > 1e-3 {
            lines.push(format!("opacity: {op:.2};"));
        }
    }
    if let Some(layout) = node.layout {
        match layout {
            LayoutMode::Horizontal => {
                lines.push("display: flex;".into());
                lines.push("flex-direction: row;".into());
            }
            LayoutMode::Vertical => {
                lines.push("display: flex;".into());
                lines.push("flex-direction: column;".into());
            }
            LayoutMode::Grid => {
                let cols = node.columns.unwrap_or(2);
                lines.push("display: grid;".into());
                lines.push(format!("grid-template-columns: repeat({cols}, 1fr);"));
            }
            LayoutMode::None => {}
        }
    }
    if let Some(pad) = doc.resolve_number(node, "padding") {
        if pad > 0.0 {
            lines.push(format!("padding: {pad:.0}px;"));
        }
    }
    if let Some(gap) = doc.resolve_number(node, "gap") {
        if gap > 0.0 {
            lines.push(format!("gap: {gap:.0}px;"));
        }
    }
    if node.node_type == NodeType::Text {
        if let Some(fam) = &node.font_family {
            lines.push(format!("font-family: \"{fam}\", sans-serif;"));
        }
        if let Some(fs) = doc.resolve_number(node, "fontSize") {
            lines.push(format!("font-size: {fs:.0}px;"));
        }
        if let Some(fw) = node.font_weight {
            lines.push(format!("font-weight: {fw};"));
        }
    }
    if node.clip == Some(true) {
        lines.push("overflow: hidden;".into());
    }
    lines.join("\n")
}

/// Returns utility Tailwind classes for a node.
pub fn node_tailwind_classes(doc: &Document, node: &Node) -> String {
    let mut cls = Vec::new();
    match node.layout {
        Some(LayoutMode::Horizontal) => cls.push("flex flex-row".into()),
        Some(LayoutMode::Vertical) => cls.push("flex flex-col".into()),
        Some(LayoutMode::Grid) => {
            cls.push(format!("grid grid-cols-{}", node.columns.unwrap_or(2)));
        }
        _ => cls.push("relative".into()),
    }
    if node.wrap == Some(true) {
        cls.push("flex-wrap".into());
    }
    if node.clip == Some(true) {
        cls.push("overflow-hidden".into());
    }
    if let Some(pad) = doc.resolve_number(node, "padding") {
        if pad > 0.0 {
            cls.push(format!("p-[{pad:.0}px]"));
        }
    }
    if let Some(gap) = doc.resolve_number(node, "gap") {
        if gap > 0.0 {
            cls.push(format!("gap-[{gap:.0}px]"));
        }
    }
    if let Some(rad) = doc.resolve_number(node, "radius") {
        if rad > 0.0 {
            cls.push(format!("rounded-[{rad:.0}px]"));
        }
    }
    if let Some(fill) = doc.resolve_color(node, "fill") {
        if fill != "none" {
            if node.node_type == NodeType::Text {
                cls.push(format!("text-[{fill}]"));
            } else {
                cls.push(format!("bg-[{fill}]"));
            }
        }
    }
    if node.node_type == NodeType::Text {
        if let Some(fs) = doc.resolve_number(node, "fontSize") {
            cls.push(format!("text-[{fs:.0}px]"));
        }
        if let Some(fw) = node.font_weight {
            let w = match fw {
                700..=900 => "font-bold",
                600 => "font-semibold",
                500 => "font-medium",
                _ => "font-normal",
            };
            cls.push(w.into());
        }
    }
    cls.join(" ")
}

pub fn node_react_snippet(doc: &Document, node: &Node, tailwind: bool) -> String {
    render_jsx(
        doc,
        node,
        tailwind,
        0,
        &imhotep_layout::compute_layout(doc),
        true,
    )
}

/// Exports the document/frame to HTML, React/TSX, or Tailwind/TSX.
pub fn export_code(
    doc: &Document,
    format: CodeFormat,
    frame_id: Option<&str>,
) -> ExportResult<String> {
    let root = frame_id.and_then(|id| doc.node(id)).or_else(|| {
        doc.nodes
            .iter()
            .find(|n| n.node_type == NodeType::Frame && n.parent_id.is_none())
    });

    match format {
        CodeFormat::VueLayers
        | CodeFormat::SvelteLayers
        | CodeFormat::NativeLayers
        | CodeFormat::FlutterLayers
        | CodeFormat::SwiftLayers => crate::layers::generate(doc, root, format),
        CodeFormat::Vue
        | CodeFormat::Svelte
        | CodeFormat::Flutter
        | CodeFormat::SwiftUI
        | CodeFormat::ReactNative
        | CodeFormat::Tokens
        | CodeFormat::Prototype => crate::delivery::generate(doc, root, format),
        CodeFormat::React | CodeFormat::Tailwind => {
            let tw = format == CodeFormat::Tailwind;
            let body = root
                .map(|n| render_jsx(doc, n, tw, 2, &imhotep_layout::compute_layout(doc), true))
                .unwrap_or_else(|| "  <div />".into());
            use base64::Engine;
            let mut css =
                String::from("input[data-ih-input]::placeholder{color:inherit;opacity:1}");
            let faces: [(&str, &[u8]); 3] = [
                ("Inter", include_bytes!("../../../public/fonts/Inter.woff2")),
                (
                    "Newsreader",
                    include_bytes!("../../../public/fonts/Newsreader.woff2"),
                ),
                (
                    "JetBrains Mono",
                    include_bytes!("../../../public/fonts/JetBrainsMono.woff2"),
                ),
            ];
            for (name, bytes) in faces {
                if body.contains(&format!("fontFamily: \"{name}\"")) {
                    let data = base64::engine::general_purpose::STANDARD.encode(bytes);
                    css.push_str(&format!("@font-face{{font-family:'{name}';src:url(data:font/woff2;base64,{data}) format('woff2');font-weight:100 900}}"));
                }
            }
            let fonts = if css.is_empty() {
                String::new()
            } else {
                format!("<style>{{{}}}</style>", serde_json::to_string(&css)?)
            };
            crate::react::component(doc, root, &fonts, &body)
        }
        CodeFormat::Html => {
            let svg = render_svg(doc, root.map(|r| r.id.as_str()));
            let title = escape_xml(&doc.name);
            let proto_json = serde_json::to_string(&doc.interactions)?;
            Ok(format!(
                r#"<!doctype html>
<html lang="pt-BR">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width,initial-scale=1" />
<title>{title}</title>
<style>
*{{box-sizing:border-box}}
body{{margin:0;min-height:100dvh;display:grid;place-items:center;background:#14151a;font-family:Inter,system-ui,sans-serif}}
.stage{{max-width:100%;overflow:auto;padding:24px}}
</style>
</head>
<body>
<main class="stage">{svg}</main>
<script>window.__IMHOTEP_INTERACTIONS__ = {proto_json};</script>
</body>
</html>
"#
            ))
        }
    }
}

fn render_jsx(
    doc: &Document,
    node: &Node,
    tailwind: bool,
    indent: usize,
    layout: &std::collections::HashMap<String, imhotep_layout::ComputedRect>,
    root: bool,
) -> String {
    let pad = " ".repeat(indent);
    let tag = node
        .semantic_tag
        .as_deref()
        .unwrap_or(match node.node_type {
            NodeType::Text => "p",
            NodeType::Image => "img",
            _ => "div",
        });

    let tag = match tag {
        "div" | "section" | "aside" | "main" | "nav" | "footer" | "header" | "article"
        | "button" | "input" | "img" | "h1" | "h2" | "h3" | "p" | "span" | "label" | "a"
        | "form" | "ul" | "li" | "table" | "tbody" | "thead" | "tr" | "th" | "td" => tag,
        _ => "div",
    };
    let class_attr = if tailwind {
        format!(r#" className="{}""#, node_tailwind_classes(doc, node))
    } else {
        String::new()
    };

    let r = layout.get(&node.id);
    let (w, h) = r
        .map(|r| (r.width, r.height))
        .unwrap_or((node.width, node.height));
    let mut style_entries = vec![format!(
        r#"width: {w}, height: {h}, boxSizing: "border-box", margin: 0, padding: 0, border: 0, display: "block""#
    )];
    if root {
        style_entries.push(r#"position: "relative", isolation: "isolate""#.into());
    } else {
        let parent = node.parent_id.as_ref().and_then(|id| layout.get(id));
        let (x, y) = r
            .zip(parent)
            .map(|(r, p)| (r.x - p.x, r.y - p.y))
            .unwrap_or((node.x, node.y));
        style_entries.push(format!(r#"position: "absolute", left: {x}, top: {y}"#));
    }
    let vector = matches!(
        node.node_type,
        NodeType::Path
            | NodeType::Icon
            | NodeType::Star
            | NodeType::Polygon
            | NodeType::Line
            | NodeType::Arrow
            | NodeType::Avatar
    );
    if !vector {
        if let Some(op) = node.opacity {
            style_entries.push(format!("opacity: {op}"));
        }
        if let Some(rot) = node.rotation {
            style_entries.push(format!(r#"transform: "rotate({rot}deg)""#));
        }
    }
    if node.clip == Some(true) {
        style_entries.push(r#"overflow: "hidden""#.into());
    }
    if node.node_type == NodeType::Image {
        style_entries.push(r#"objectFit: "cover""#.into());
    }
    if node.node_type == NodeType::Text {
        let fs = doc.resolve_number(node, "fontSize").unwrap_or(16.);
        let (tx, ty) = imhotep_layout::responsive::cell_origin(node, h, fs);
        style_entries.push(format!(r#"fontFamily: {}, fontSize: {fs}, fontWeight: {}, lineHeight: "{}px", whiteSpace: "pre", textAlign:"left", textRendering: "geometricPrecision", fontOpticalSizing: "none", paddingLeft: {tx}, paddingTop: {ty}"#,serde_json::to_string(node.font_family.as_deref().unwrap_or("Inter")).unwrap(),node.font_weight.unwrap_or(400),(fs*1.35).max(12.)));
    }
    let mut bg = "transparent".to_string();
    if !vector {
        let mut gradient_text = false;
        if let Some(paint) = node
            .effective_fills(doc)
            .iter()
            .find(|p| crate::svg::is_paint_visible(p))
        {
            let mut defs = String::new();
            let value = crate::svg::paint_to_svg_attr(paint, &mut defs, &mut 0, w, h);
            if !defs.is_empty() {
                use base64::Engine;
                let svg = format!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" preserveAspectRatio="none"><defs>{defs}</defs><rect width="100%" height="100%" fill="{value}"/></svg>"#
                );
                let data = base64::engine::general_purpose::STANDARD.encode(svg);
                bg = format!("url(data:image/svg+xml;base64,{data}) center / 100% 100% no-repeat");
                gradient_text = node.node_type == NodeType::Text;
            } else if node.node_type == NodeType::Text {
                style_entries.push(format!("color: {}", serde_json::to_string(&value).unwrap()));
            } else {
                bg = value
            }
        } else if node.node_type == NodeType::Text {
            style_entries.push("color: \"#181920\"".into())
        }
        if gradient_text {
            style_entries.push(r#"color:"transparent",backgroundClip:"text""#.into())
        }
        let mut shadows = Vec::new();
        if let Some(c) = doc.resolve_color(node, "stroke").filter(|c| c != "none") {
            let half = doc.resolve_number(node, "strokeWidth").unwrap_or(1.) / 2.;
            shadows.push(format!("inset 0 0 0 {half}px {c},0 0 0 {half}px {c}"));
        }
        for effect in &node.effects {
            match effect {
                imhotep_core::Effect::DropShadow {
                    x,
                    y,
                    blur,
                    spread,
                    color,
                    visible: true,
                }
                | imhotep_core::Effect::InnerShadow {
                    x,
                    y,
                    blur,
                    spread,
                    color,
                    visible: true,
                } => {
                    let prefix = if matches!(effect, imhotep_core::Effect::InnerShadow { .. }) {
                        "inset "
                    } else {
                        ""
                    };
                    shadows.push(format!("{prefix}{x}px {y}px {blur}px {spread}px {color}"));
                }
                imhotep_core::Effect::LayerBlur {
                    radius,
                    visible: true,
                } => style_entries.push(format!(r#"filter:"blur({}px)""#, radius / 2.)),
                _ => {}
            }
        }
        if !shadows.is_empty() {
            style_entries.push(format!(
                "boxShadow: {}",
                serde_json::to_string(&shadows.join(",")).unwrap()
            ));
        }
    }
    style_entries.insert(
        0,
        format!("background: {}", serde_json::to_string(&bg).unwrap()),
    );
    if node.node_type == NodeType::Ellipse {
        style_entries.push(r#"borderRadius: "50%""#.into());
    } else if let Some(rad) = doc.resolve_number(node, "radius") {
        style_entries.push(format!("borderRadius: {rad}"));
    }
    let style_attr = format!(" style={{{{ {} }}}}", style_entries.join(", "));

    if vector {
        use base64::Engine;
        let svg = render_svg(doc, Some(&node.id));
        let data = base64::engine::general_purpose::STANDARD.encode(svg);
        return format!(
            r#"{pad}<img data-node-id="{}" src="data:image/svg+xml;base64,{data}" alt="{}"{style_attr} />"#,
            escape_xml(&node.id),
            escape_xml(&node.name)
        );
    }
    if tag == "input" {
        let hint = doc
            .children_of(&node.id)
            .into_iter()
            .find(|n| n.slot_name.as_deref() == Some("placeholder"));
        let props = node.semantic.as_ref().map(|s| &s.props);
        let get = |key: &str| props.and_then(|p| p.get(key)).and_then(|s| s.as_str());
        let placeholder = get("placeholder")
            .or_else(|| hint.and_then(|n| n.text.as_deref()))
            .unwrap_or_default();
        let label = get("aria-label")
            .filter(|v| !v.is_empty())
            .or_else(|| (!placeholder.is_empty()).then_some(placeholder))
            .unwrap_or(&node.name);
        let kind = get("type")
            .filter(|v| {
                matches!(
                    *v,
                    "text" | "email" | "tel" | "url" | "number" | "password" | "search"
                )
            })
            .unwrap_or("text");
        let required =
            if props.is_some_and(|p| p.get("required").and_then(|v| v.as_bool()) == Some(true)) {
                "required"
            } else {
                ""
            };
        let name = get("name").unwrap_or(&node.id);
        if let Some(n) = hint {
            let font = serde_json::to_string(n.font_family.as_deref().unwrap_or("Inter")).unwrap();
            let fs = doc.resolve_number(n, "fontSize").unwrap_or(16.);
            let color = serde_json::to_string(
                &doc.resolve_color(n, "fill")
                    .unwrap_or_else(|| "#666666".into()),
            )
            .unwrap();
            style_entries.push(format!("paddingLeft: {}, fontSize: {fs}, fontFamily: {font}, fontWeight: {}, color: {color}",n.x,n.font_weight.unwrap_or(400)));
        }
        let props = format!(
            "type=\"{kind}\" {required} placeholder={{{}}} aria-label={{{}}} name={{{}}}",
            serde_json::to_string(placeholder).unwrap(),
            serde_json::to_string(label).unwrap(),
            serde_json::to_string(name).unwrap()
        );
        let style_attr = format!(" style={{{{ {} }}}}", style_entries.join(", "));
        return format!(
            r#"{pad}<input data-node-id="{}" data-ih-input="" {props}{class_attr}{style_attr} />"#,
            escape_xml(&node.id)
        );
    }
    if tag == "img" {
        let src = node.src.as_deref().unwrap_or("");
        return format!(
            r#"{pad}<img data-node-id="{}" src="{}" alt="{}"{class_attr}{style_attr} />"#,
            escape_xml(&node.id),
            escape_xml(src),
            escape_xml(&node.name)
        );
    }

    let children = doc.children_of(&node.id);
    if node.node_type == NodeType::Text {
        let value = node.text.as_deref().unwrap_or("");
        let expr = |t: &str| format!("{{{}}}", serde_json::to_string(t).unwrap());
        let txt = if let Some(phrase) = node.emphasis() {
            value
                .split(phrase)
                .map(expr)
                .collect::<Vec<_>>()
                .join(&format!(
                    "<strong style={{{{fontWeight:700}}}}>{}</strong>",
                    expr(phrase)
                ))
        } else {
            expr(value)
        };
        return format!(
            r#"{pad}<{tag} data-node-id="{}" data-ih-text=""{class_attr}{style_attr}>{txt}</{tag}>"#,
            escape_xml(&node.id)
        );
    }

    if children.is_empty() {
        return format!(
            r#"{pad}<{tag} data-node-id="{}"{class_attr}{style_attr} />"#,
            escape_xml(&node.id)
        );
    }

    let mut inner = Vec::new();
    let mut mask = None;
    for child in children.into_iter().filter(|c| c.visible) {
        if child.is_mask {
            mask = Some(child);
            continue;
        }
        let content = render_jsx(doc, child, tailwind, indent + 2, layout, false);
        if let Some(m) = mask {
            if let Some(path) = crate::react::clip(m, node, layout) {
                inner.push(format!(r#"<div data-mask="{}" style={{{{position:"absolute",inset:0,clipPath:"path('{path}')",pointerEvents:"none"}}}}><div style={{{{pointerEvents:"auto"}}}}>{content}</div></div>"#,escape_xml(&m.id)));
                continue;
            }
        }
        inner.push(content);
    }
    format!(
        "{pad}<{tag} data-node-id=\"{}\"{class_attr}{style_attr}>\n{}\n{pad}</{tag}>",
        escape_xml(&node.id),
        inner.join("\n")
    )
}
