// Editable fixed-size exports. Keep text and primitive geometry native.
// Rasterize only unsupported subtrees, never silently drop them.
use crate::{escape_xml, render_png, CodeFormat as F, ExportError, ExportResult};
use base64::Engine;
use imhotep_core::{Document, Node, NodeType};
use std::fmt::Write;

fn color(input: Option<String>, fallback: &str) -> String {
    let val = input.as_deref().unwrap_or(fallback).trim_start_matches('#');
    if !val.bytes().all(|b| b.is_ascii_hexdigit()) {
        return fallback.to_string();
    }
    match val.len() {
        3 => val.chars().flat_map(|c| [c, c]).chain(['f', 'f']).collect(),
        6 => format!("{val}ff"),
        8 => val.to_string(),
        _ => fallback.to_string(),
    }
}
fn quote(value: &str, fmt: F) -> String {
    let mut result = String::from("\"");
    for c in value.chars() {
        match c {
            '\\' => result.push_str("\\\\"),
            '"' => result.push_str("\\\""),
            '\n' => result.push_str("\\n"),
            '\r' => result.push_str("\\r"),
            '\t' => result.push_str("\\t"),
            '$' if fmt == F::FlutterLayers => result.push_str("\\$"),
            c if c.is_control() => result.push(' '),
            _ => result.push(c),
        }
    }
    result.push('"');
    result
}
fn markup(v: &str) -> String {
    escape_xml(v).replace('{', "&#123;").replace('}', "&#125;")
}

pub fn generate(doc: &Document, root: Option<&Node>, fmt: F) -> ExportResult<String> {
    let root = root.ok_or_else(|| ExportError::Svg("Selecione um quadro".into()))?;
    let layout = imhotep_layout::compute_layout(doc);
    let rect = layout
        .get(&root.id)
        .ok_or_else(|| ExportError::Svg("Quadro sem dimensões".into()))?;
    let (width, height) = (rect.width, rect.height);
    let mut out = String::new();
    let mut pending = vec![(root, 1.0)];
    let mut visited = std::collections::HashSet::new();
    let mut children = std::collections::HashMap::new();
    for node in doc.nodes.iter().filter(|n| n.visible) {
        if let Some(parent) = node.parent_id.as_deref() {
            children.entry(parent).or_insert_with(Vec::new).push(node)
        }
    }
    while let Some((n, opacity)) = pending.pop() {
        if !visited.insert(n.id.as_str()) {
            return Err(ExportError::Svg("Ciclo de camadas".into()));
        }
        let Some(b) = layout.get(&n.id) else { continue };
        let (x, y, w, h) = (b.x - rect.x, b.y - rect.y, b.width, b.height);
        let text = n.node_type == NodeType::Text;
        let ellipse = n.node_type == NodeType::Ellipse;
        let kids = children
            .get(n.id.as_str())
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let raster = !matches!(
            n.node_type,
            NodeType::Text | NodeType::Frame | NodeType::Rectangle | NodeType::Ellipse
        ) || !n.fills.is_empty()
            || !n.strokes.is_empty()
            || kids.iter().any(|v| v.is_mask);
        let alpha = if raster {
            opacity
        } else {
            opacity * n.opacity.unwrap_or(1.)
        };
        let image = if raster {
            if w * h > 5000000. || w > 4096. || h > 4096. {
                return Err(ExportError::Svg("Camada raster muito grande".into()));
            }
            Some(base64::engine::general_purpose::STANDARD.encode(render_png(doc, Some(&n.id))?))
        } else {
            pending.extend(kids.iter().rev().map(|n| (*n, alpha)));
            None
        };
        let val = n.text.as_deref().unwrap_or("");
        let q = quote(val, fmt);
        let size = doc.resolve_number(n, "fontSize").unwrap_or(16.);
        let weight = (n.font_weight.unwrap_or(400).clamp(100, 900) + 50) / 100 * 100;
        let radius = if ellipse {
            w.max(h) / 2.
        } else {
            doc.resolve_number(n, "radius").unwrap_or(0.)
        };
        let fill = color(
            doc.resolve_color(n, "fill"),
            if text { "141413ff" } else { "00000000" },
        );
        let argb = format!("{}{}", &fill[6..], &fill[..6]);
        let stroke = color(doc.resolve_color(n, "stroke"), "00000000");
        let sw = if &stroke[6..] == "00" {
            0.
        } else {
            doc.resolve_number(n, "strokeWidth").unwrap_or(1.)
        };
        let rotation = if raster { 0. } else { n.rotation.unwrap_or(0.) };
        let family = n.font_family.as_deref().unwrap_or("Inter");
        let family_q = quote(family, fmt);
        match fmt {
            F::VueLayers | F::SvelteLayers => {
                let name = markup(&n.id);
                let style=format!("position:absolute;left:{x}px;top:{y}px;width:{w}px;height:{h}px;box-sizing:border-box;opacity:{alpha};transform:rotate({rotation}deg)");
                if let Some(png) = image {
                    writeln!(out,r#"  <img data-layer="{name}" alt="{}" style="{style}" src="data:image/png;base64,{png}" />"#,markup(&n.name)).unwrap()
                } else if text {
                    let font = if family
                        .chars()
                        .all(|c| c.is_alphanumeric() || c == ' ' || c == '-')
                    {
                        family
                    } else {
                        "sans-serif"
                    };
                    writeln!(out,r##"  <span data-layer="{name}" style="{style};white-space:pre-wrap;color:#{fill};font-family:'{font}',sans-serif;font-weight:{weight};font-size:{size}px;line-height:1.35">{}</span>"##,markup(val)).unwrap()
                } else {
                    let r = if ellipse {
                        "50%".into()
                    } else {
                        format!("{radius}px")
                    };
                    writeln!(out,r##"  <div data-layer="{name}" style="{style};border:{sw}px solid #{stroke};background:#{fill};border-radius:{r}"></div>"##).unwrap()
                }
            }
            F::NativeLayers => {
                let style=format!("position:'absolute', left:{x}, top:{y}, width:{w}, height:{h}, opacity:{alpha}, transform:[{{rotate:'{rotation}deg'}}]");
                let id = quote(&n.id, fmt);
                if let Some(img) = image {
                    writeln!(out,"    <Image nativeID={{{id}}} style={{{{{style}}}}} source={{{{uri:'data:image/png;base64,{img}'}}}} />").unwrap()
                } else if text {
                    writeln!(out,"    <Text nativeID={{{id}}} style={{{{{style}, fontFamily:{family_q}, fontWeight:'{weight}', fontSize:{size}, color:'#{fill}'}}}}>{{{q}}}</Text>").unwrap()
                } else {
                    writeln!(out,"    <View nativeID={{{id}}} style={{{{{style}, backgroundColor:'#{fill}',borderRadius:{radius},borderWidth:{sw},borderColor:'#{stroke}'}}}} />").unwrap()
                }
            }
            F::FlutterLayers => {
                let content = if let Some(img) = image {
                    format!("Image.memory(base64Decode('{img}'),fit:BoxFit.fill)")
                } else if text {
                    format!("Text({q},style:TextStyle(color:Color(0x{argb}),fontSize:{size},fontWeight:FontWeight.w{weight},fontFamily:{family_q}))")
                } else {
                    format!("DecoratedBox(decoration:BoxDecoration(color:Color(0x{argb}),borderRadius:BorderRadius.circular({radius}),border:Border.all(color:Color(0x{}{}),width:{sw})))",&stroke[6..],&stroke[..6])
                };
                writeln!(out,"      Positioned(left:{x},top:{y},width:{w},height:{h},child:Opacity(opacity:{alpha},child:Transform.rotate(angle:{},child:{content}))),",rotation.to_radians()).unwrap()
            }
            F::SwiftLayers => {
                let content = if let Some(img) = image {
                    format!("bitmap(\"{img}\").resizable()")
                } else if text {
                    format!("Text(verbatim: {q}).font(.custom({family_q}, size: {size})).fontWeight(.{}).foregroundColor(ink(0x{fill}))",["ultraLight","thin","light","regular","medium","semibold","bold","heavy","black"][weight as usize/100-1])
                } else {
                    let shape = if ellipse {
                        "Ellipse()".to_string()
                    } else {
                        format!("RoundedRectangle(cornerRadius:{radius})")
                    };
                    format!("{shape}.fill(ink(0x{fill})).overlay({shape}.strokeBorder(ink(0x{stroke}),lineWidth:{sw}))")
                };
                writeln!(out,"      {content}.frame(width:{w},height:{h},alignment:.topLeading).rotationEffect(.degrees({rotation})).opacity({alpha}).offset(x:{x},y:{y})").unwrap()
            }
            _ => unreachable!(),
        }
        if out.len() > 16000000 {
            return Err(ExportError::Svg("Exportação acima de 16 MB".into()));
        }
    }
    Ok(match fmt{
 F::VueLayers|F::SvelteLayers=>{
 let body=format!("<div style=\"position:relative;width:{width}px;height:{height}px;overflow:hidden\">\n{out}</div>\n");
 if fmt==F::VueLayers{format!("<template>\n{body}</template>\n")}else{body}},
 F::NativeLayers=>format!("import React from 'react';\nimport {{ View, Text, Image }} from 'react-native';\nexport default function Design(){{\n  return <View style={{{{width:{width},height:{height},overflow:'hidden'}}}}>\n{out}  </View>;\n}}\n"),
 F::FlutterLayers=>format!("import 'dart:convert';\nimport 'package:flutter/widgets.dart';\nclass Design extends StatelessWidget {{\n const Design({{super.key}});\n @override Widget build(BuildContext context)=>SizedBox(width:{width},height:{height},child:Stack(children:[\n{out} ]));\n}}\n"),
 F::SwiftLayers=>format!("{}\n  var body: some View {{\n    ZStack(alignment:.topLeading) {{\n      Color.clear\n{out}    }}.frame(width:{width},height:{height}).clipped()\n  }}\n}}\n",include_str!("layers.swift")),
 _=>unreachable!()
 })
}
