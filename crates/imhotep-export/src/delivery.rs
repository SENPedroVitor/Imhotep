use crate::{svg::render_svg_body, CodeFormat, ExportResult};
use base64::Engine;
use imhotep_core::{Document, Node, NodeType};
use serde_json::json;
impl CodeFormat {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "html" => Self::Html,
            "react" => Self::React,
            "tailwind" => Self::Tailwind,
            "vue" => Self::Vue,
            "svelte" => Self::Svelte,
            "flutter" => Self::Flutter,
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
        let data = json!({"frames":frames,"start":id,"links":doc.interactions,"names":doc.nodes.iter().map(|n|(&n.id,&n.name)).collect::<Vec<_>>()});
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
