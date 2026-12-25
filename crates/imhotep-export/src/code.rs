use imhotep_core::{Document, LayoutMode, Node, NodeType, Paint};
use serde::{Deserialize, Serialize};

use crate::svg::{escape_xml, render_svg};
use crate::ExportResult;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CodeFormat {
    Html,
    React,
    Tailwind,
    Vue,
    Svelte,
    Flutter,
    #[serde(rename = "react-native")]
    ReactNative,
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
    render_jsx(doc, node, tailwind, 0)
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
        CodeFormat::Vue
        | CodeFormat::Svelte
        | CodeFormat::Flutter
        | CodeFormat::ReactNative
        | CodeFormat::Tokens
        | CodeFormat::Prototype => crate::delivery::generate(doc, root, format),
        CodeFormat::React | CodeFormat::Tailwind => {
            let tw = format == CodeFormat::Tailwind;
            let body = root
                .map(|n| render_jsx(doc, n, tw, 2))
                .unwrap_or_else(|| "  <div />".into());
            Ok(format!(
                "// Exportado pelo Imhotep Studio (Rust)\nexport default function Design() {{\n  return (\n{body}\n  );\n}}\n"
            ))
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

fn render_jsx(doc: &Document, node: &Node, tailwind: bool, indent: usize) -> String {
    let pad = " ".repeat(indent);
    let tag = node
        .semantic_tag
        .as_deref()
        .unwrap_or(match node.node_type {
            NodeType::Text => "p",
            NodeType::Image => "img",
            _ => "div",
        });

    let class_attr = if tailwind {
        format!(r#" className="{}""#, node_tailwind_classes(doc, node))
    } else {
        String::new()
    };

    let mut style_entries = Vec::new();
    style_entries.push(format!("width: {}", node.width.round() as i64));
    style_entries.push(format!("height: {}", node.height.round() as i64));
    if node.node_type == NodeType::Text {
        if let Some(family) = &node.font_family {
            style_entries.push(format!(
                "fontFamily: {}",
                serde_json::to_string(family).unwrap()
            ));
        }
        if let Some(size) = doc.resolve_number(node, "fontSize") {
            style_entries.push(format!("fontSize: {size}"));
        }
        if let Some(weight) = node.font_weight {
            style_entries.push(format!("fontWeight: {weight}"));
        }
    }
    if !tailwind {
        if let Some(fill) = doc.resolve_color(node, "fill") {
            if fill != "none" {
                let k = if node.node_type == NodeType::Text {
                    "color"
                } else {
                    "background"
                };
                style_entries.push(format!(r#"{k}: "{fill}""#));
            }
        }
        if let Some(rad) = doc.resolve_number(node, "radius") {
            if rad > 0.0 {
                style_entries.push(format!("borderRadius: {}", rad.round() as i64));
            }
        }
    }
    let style_attr = format!(" style={{{{ {} }}}}", style_entries.join(", "));

    if tag == "input" {
        return format!(
            r#"{pad}<input data-node-id="{}"{class_attr}{style_attr} />"#,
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
        let txt = serde_json::to_string(node.text.as_deref().unwrap_or("")).unwrap_or_default();
        return format!(
            r#"{pad}<{tag} data-node-id="{}"{class_attr}{style_attr}>{{{txt}}}</{tag}>"#,
            escape_xml(&node.id)
        );
    }

    if children.is_empty() {
        return format!(
            r#"{pad}<{tag} data-node-id="{}"{class_attr}{style_attr} />"#,
            escape_xml(&node.id)
        );
    }

    let inner: Vec<String> = children
        .into_iter()
        .map(|c| render_jsx(doc, c, tailwind, indent + 2))
        .collect();
    format!(
        "{pad}<{tag} data-node-id=\"{}\"{class_attr}{style_attr}>\n{}\n{pad}</{tag}>",
        escape_xml(&node.id),
        inner.join("\n")
    )
}
