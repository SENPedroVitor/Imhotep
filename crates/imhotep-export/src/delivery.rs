use crate::{svg::render_svg_body, CodeFormat, ExportResult};
use base64::Engine;
use imhotep_core::{Document, Node, NodeType};
use serde_json::json;
impl CodeFormat {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "vue-layers" => Self::VueLayers,
            "svelte-layers" => Self::SvelteLayers,
            "react-native-layers" => Self::NativeLayers,
            "flutter-layers" => Self::FlutterLayers,
            "swiftui-layers" => Self::SwiftLayers,

            "html" => Self::Html,
            "react" => Self::React,
            "tailwind" => Self::Tailwind,
            "vue" => Self::Vue,
            "svelte" => Self::Svelte,
            "flutter" => Self::Flutter,
            "swiftui" => Self::SwiftUI,
            "react-native" => Self::ReactNative,
            "tokens" => Self::Tokens,
            "prototype" => Self::Prototype,
            _ => return None,
        })
    }
}
pub fn generate(doc: &Document, root: Option<&Node>, format: CodeFormat) -> ExportResult<String> {
    if format == CodeFormat::Tokens {
        let mut tokens = serde_json::Map::new();
        for t in &doc.tokens {
            tokens.insert(t.id.clone(),json!({"$type":t.token_type,"$value":t.value,"$description":t.name,"$extensions":{"imhotep.modes":t.modes}}));
        }
        return Ok(serde_json::to_string_pretty(&tokens)?);
    }
    let id = root.map(|n| n.id.as_str());
    if format == CodeFormat::SwiftUI {
        let bytes = crate::render_png(doc, id)?;
        let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
        let mut source = include_str!("reference.swift").replace("__DATA__", &b64);
        let label = base64::engine::general_purpose::STANDARD
            .encode(root.map(|n| n.name.as_str()).unwrap_or(&doc.name));
        source = source.replace("__LABEL__", &label);
        return Ok(source);
    }
    if format == CodeFormat::Prototype {
        let frames: Vec<_> = doc
            .nodes
            .iter()
            .filter(|n| {
                n.node_type == NodeType::Frame
                    && (n.parent_id.is_none()
                        || Some(n.id.as_str()) == id
                        || doc
                            .interactions
                            .iter()
                            .any(|i| i.target_id.as_ref() == Some(&n.id)))
            })
            .map(|n| json!([n.id, render_svg_body(doc, Some(&n.id))]))
            .collect();
        let controls=doc.nodes.iter().filter(|n|n.semantic_tag.as_deref()==Some("input")||n.semantic_tag.as_deref()==Some("button")).map(|n|{
 let props=n.semantic.as_ref().map(|s|&s.props);
 let get=|key:&str|props.and_then(|p|p.get(key)).and_then(|v|v.as_str());
 let hint=doc.children_of(&n.id).into_iter().find(|c|c.slot_name.as_deref()==Some("placeholder"));
 let placeholder=get("placeholder").or_else(||hint.and_then(|c|c.text.as_deref())).unwrap_or("");
 json!([n.id,{"tag":n.semantic_tag,"width":n.width,"height":n.height,"placeholder":placeholder,"label":get("aria-label").unwrap_or(&n.name),"type":get("type"),"disabled":props.and_then(|p|p.get("disabled")).and_then(|x|x.as_bool()).unwrap_or(false)}])
 }).collect::<Vec<_>>();
        let data = json!({"controls":controls,"frames":frames,"start":id,"links":doc.interactions,"names":doc.nodes.iter().map(|n|(&n.id,&n.name)).collect::<Vec<_>>()});
        return Ok(include_str!("prototype.html").replace(
            "__IMHOTEP_DATA__",
            &data.to_string().replace('<', "\\u003c"),
        ));
    }
    let svg = render_svg_body(doc, id);
    let raw = serde_json::to_string(&svg)?.replace('<', "\\u003c");
    let b64 = base64::engine::general_purpose::STANDARD.encode(svg.as_bytes());
    let img = format!(
        r#"<img alt="Design" style="max-width:100%;height:auto" src="data:image/svg+xml;base64,{b64}" />"#
    );
    Ok(match format{
 CodeFormat::Vue=>format!("<template>\n  {img}\n</template>\n"),
 CodeFormat::Svelte=>format!("{img}\n"),
 CodeFormat::Flutter=>format!("import 'package:flutter/widgets.dart';\nimport 'package:flutter_svg/flutter_svg.dart';\nimport 'dart:convert';\nclass Design extends StatelessWidget {{\n const Design({{super.key}});\n @override Widget build(BuildContext context) => SvgPicture.string(utf8.decode(base64Decode('{b64}')), fit: BoxFit.contain);\n}}\n"),
 CodeFormat::ReactNative=>format!("import React from 'react';\nimport {{ SvgXml }} from 'react-native-svg';\nexport default function Design() {{ return <SvgXml xml={{{raw}}} width=\"100%\" height=\"100%\" />; }}\n"),
 _=>unreachable!()
 })
}
