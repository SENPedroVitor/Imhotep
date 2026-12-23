use imhotep_core::{
    format_hex_color, new_id, validate_document, Document, LayoutMode, Node, NodeType, Page,
};
use serde_json::Value;

use crate::{StorageError, StorageResult};

/// Imports an SVG string into an Imhotep `Document`, extracting `<rect>`, `<circle>`,
/// `<ellipse>`, `<line>`, `<polygon>`, `<polyline>`, `<path>`, and `<text>` elements.
pub fn import_svg(name: &str, svg: &str) -> StorageResult<Document> {
    let mut doc = Document::blank(name);
    doc.nodes.clear();
    let page_id = "page-1".to_string();

    let (vw, vh) = extract_viewbox(svg).unwrap_or((800.0, 600.0));
    let mut root = Node::new_frame(name, 0.0, 0.0, vw.max(1.0), vh.max(1.0));
    root.page_id = Some(page_id.clone());
    root.fill = Some("#FFFFFF".into());
    root.clip = Some(true);
    let root_id = root.id.clone();
    doc.nodes.push(root);

    let mut pos = 0;
    let bytes = svg.as_bytes();
    while let Some(rel) = svg[pos..].find('<') {
        let start = pos + rel;
        let Some(end_rel) = svg[start..].find('>') else {
            break;
        };
        let end = start + end_rel;
        let tag_body = svg[start + 1..end].trim();
        pos = end + 1;

        if tag_body.starts_with('/') || tag_body.starts_with('!') || tag_body.starts_with('?') {
            continue;
        }
        let self_closing = tag_body.ends_with('/');
        let clean = tag_body.trim_end_matches('/').trim();
        let mut parts = clean.splitn(2, char::is_whitespace);
        let tag_name = parts.next().unwrap_or("");
        let attrs_str = parts.next().unwrap_or("");

        let fill = attr(attrs_str, "fill").and_then(normalize_svg_color);
        let stroke = attr(attrs_str, "stroke").and_then(normalize_svg_color);
        let stroke_width = attr(attrs_str, "stroke-width").and_then(|s| s.parse::<f64>().ok());
        let opacity = attr(attrs_str, "opacity")
            .and_then(|s| s.parse::<f64>().ok())
            .map(|v| v.clamp(0.0, 1.0));

        match tag_name {
            "rect" => {
                let x = attr_f64(attrs_str, "x").unwrap_or(0.0);
                let y = attr_f64(attrs_str, "y").unwrap_or(0.0);
                let w = attr_f64(attrs_str, "width").unwrap_or(100.0).max(1.0);
                let h = attr_f64(attrs_str, "height").unwrap_or(100.0).max(1.0);
                let rx = attr_f64(attrs_str, "rx");
                let mut n = Node::new_rect(attr(attrs_str, "id").unwrap_or("Rect"), x, y, w, h);
                n.parent_id = Some(root_id.clone());
                n.page_id = Some(page_id.clone());
                n.fill = fill.or_else(|| Some("#000000".into()));
                n.stroke = stroke;
                n.stroke_width = stroke_width;
                n.radius = rx;
                n.opacity = opacity;
                doc.nodes.push(n);
            }
            "circle" => {
                let cx = attr_f64(attrs_str, "cx").unwrap_or(0.0);
                let cy = attr_f64(attrs_str, "cy").unwrap_or(0.0);
                let r = attr_f64(attrs_str, "r").unwrap_or(20.0).max(0.5);
                let mut n = Node::new_ellipse(
                    attr(attrs_str, "id").unwrap_or("Circle"),
                    cx - r,
                    cy - r,
                    r * 2.0,
                    r * 2.0,
                );
                n.parent_id = Some(root_id.clone());
                n.page_id = Some(page_id.clone());
                n.fill = fill.or_else(|| Some("#000000".into()));
                n.stroke = stroke;
                n.stroke_width = stroke_width;
                n.opacity = opacity;
                doc.nodes.push(n);
            }
            "ellipse" => {
                let cx = attr_f64(attrs_str, "cx").unwrap_or(0.0);
                let cy = attr_f64(attrs_str, "cy").unwrap_or(0.0);
                let rx = attr_f64(attrs_str, "rx").unwrap_or(20.0).max(0.5);
                let ry = attr_f64(attrs_str, "ry").unwrap_or(20.0).max(0.5);
                let mut n = Node::new_ellipse(
                    attr(attrs_str, "id").unwrap_or("Ellipse"),
                    cx - rx,
                    cy - ry,
                    rx * 2.0,
                    ry * 2.0,
                );
                n.parent_id = Some(root_id.clone());
                n.page_id = Some(page_id.clone());
                n.fill = fill.or_else(|| Some("#000000".into()));
                n.stroke = stroke;
                n.stroke_width = stroke_width;
                n.opacity = opacity;
                doc.nodes.push(n);
            }
            "path" => {
                if let Some(d) = attr(attrs_str, "d") {
                    if let Ok(bez) = imhotep_core::vector::parse_svg_path(d) {
                        let bb = kurbo::Shape::bounding_box(&bez);
                        let x = if bb.x0.is_finite() { bb.x0 } else { 0.0 };
                        let y = if bb.y0.is_finite() { bb.y0 } else { 0.0 };
                        let w = bb.width().max(1.0);
                        let h = bb.height().max(1.0);
                        let mut shifted = bez;
                        shifted.apply_affine(kurbo::Affine::translate((-x, -y)));
                        let mut n = Node::new_path(
                            attr(attrs_str, "id").unwrap_or("Path"),
                            x,
                            y,
                            w,
                            h,
                            imhotep_core::vector::serialize_svg_path(&shifted),
                        );
                        n.parent_id = Some(root_id.clone());
                        n.page_id = Some(page_id.clone());
                        n.fill = fill.or_else(|| Some("none".into()));
                        n.stroke = stroke.or_else(|| Some("#181920".into()));
                        n.stroke_width = stroke_width.or(Some(1.5));
                        n.opacity = opacity;
                        doc.nodes.push(n);
                    }
                }
            }
            "line" => {
                let x1 = attr_f64(attrs_str, "x1").unwrap_or(0.0);
                let y1 = attr_f64(attrs_str, "y1").unwrap_or(0.0);
                let x2 = attr_f64(attrs_str, "x2").unwrap_or(100.0);
                let y2 = attr_f64(attrs_str, "y2").unwrap_or(0.0);
                let x = x1.min(x2);
                let y = y1.min(y2);
                let w = (x2 - x1).abs().max(1.0);
                let h = (y2 - y1).abs().max(1.0);
                let d = format!(
                    "M {:.2} {:.2} L {:.2} {:.2}",
                    x1 - x,
                    y1 - y,
                    x2 - x,
                    y2 - y
                );
                let mut n = Node::new_path(attr(attrs_str, "id").unwrap_or("Line"), x, y, w, h, d);
                n.parent_id = Some(root_id.clone());
                n.page_id = Some(page_id.clone());
                n.stroke = stroke.or_else(|| Some("#181920".into()));
                n.stroke_width = stroke_width.or(Some(1.5));
                n.opacity = opacity;
                doc.nodes.push(n);
            }
            "text" if !self_closing => {
                if let Some(close_rel) = svg[pos..].find("</text>") {
                    let content = svg[pos..pos + close_rel].trim();
                    let x = attr_f64(attrs_str, "x").unwrap_or(0.0);
                    let y = attr_f64(attrs_str, "y").unwrap_or(20.0);
                    let fs = attr_f64(attrs_str, "font-size").unwrap_or(16.0);
                    let mut n = Node::new_text(
                        attr(attrs_str, "id").unwrap_or("Text"),
                        x,
                        (y - fs).max(0.0),
                        (content.len() as f64 * fs * 0.65).max(40.0),
                        (fs * 1.4).max(20.0),
                        content,
                    );
                    n.parent_id = Some(root_id.clone());
                    n.page_id = Some(page_id.clone());
                    n.font_size = Some(fs);
                    n.fill = fill.or_else(|| Some("#181920".into()));
                    n.opacity = opacity;
                    doc.nodes.push(n);
                    pos += close_rel + 7;
                }
            }
            _ => {}
        }
        if pos >= bytes.len() {
            break;
        }
    }

    Ok(validate_document(doc)?)
}

/// Imports a Figma REST API JSON file (or `.fig` JSON payload) into an Imhotep `Document`.
pub fn import_figma_json(raw: &str) -> StorageResult<Document> {
    let file: Value = serde_json::from_str(raw)?;
    let root = file.get("document").unwrap_or(&file);
    let name = file
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("Figma Import")
        .to_string();

    let mut doc = Document::blank(&name);
    doc.pages.clear();
    doc.nodes.clear();

    let canvases = root
        .get("children")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    for (pi, canvas) in canvases.iter().enumerate() {
        let page_id = format!("page-{}", pi + 1);
        let page_name = canvas
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("Página")
            .to_string();
        doc.pages.push(Page {
            id: page_id.clone(),
            name: page_name,
        });

        if let Some(children) = canvas.get("children").and_then(Value::as_array) {
            for child in children {
                convert_figma_node(child, None, &page_id, (0.0, 0.0), &mut doc.nodes);
            }
        }
    }

    if doc.pages.is_empty() {
        doc.pages.push(Page {
            id: "page-1".into(),
            name: "Página 1".into(),
        });
    }
    Ok(validate_document(doc)?)
}

fn convert_figma_node(
    v: &Value,
    parent_id: Option<&str>,
    page_id: &str,
    parent_origin: (f64, f64),
    out: &mut Vec<Node>,
) {
    let ftype = v.get("type").and_then(Value::as_str).unwrap_or("FRAME");
    let node_type = match ftype {
        "FRAME" | "GROUP" | "COMPONENT" | "INSTANCE" | "SECTION" | "COMPONENT_SET" => {
            NodeType::Frame
        }
        "RECTANGLE" => NodeType::Rectangle,
        "ELLIPSE" => NodeType::Ellipse,
        "TEXT" => NodeType::Text,
        "LINE" => NodeType::Line,
        "STAR" => NodeType::Star,
        "REGULAR_POLYGON" => NodeType::Polygon,
        "VECTOR" | "BOOLEAN_OPERATION" => NodeType::Path,
        _ => NodeType::Rectangle,
    };

    let bb = v.get("absoluteBoundingBox");
    let abs_x = bb.and_then(|b| b.get("x")).and_then(Value::as_f64).unwrap_or(0.0);
    let abs_y = bb.and_then(|b| b.get("y")).and_then(Value::as_f64).unwrap_or(0.0);
    let w = bb
        .and_then(|b| b.get("width"))
        .and_then(Value::as_f64)
        .unwrap_or(100.0)
        .max(1.0);
    let h = bb
        .and_then(|b| b.get("height"))
        .and_then(Value::as_f64)
        .unwrap_or(100.0)
        .max(1.0);

    let name = v
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or(ftype)
        .to_string();

    let mut node = Node::base(
        node_type,
        name,
        abs_x - parent_origin.0,
        abs_y - parent_origin.1,
        w,
        h,
    );
    node.id = new_id();
    node.parent_id = parent_id.map(String::from);
    node.page_id = Some(page_id.to_string());
    node.radius = v.get("cornerRadius").and_then(Value::as_f64);
    node.opacity = v.get("opacity").and_then(Value::as_f64);
    node.clip = v.get("clipsContent").and_then(Value::as_bool);

    if let Some(fill) = figma_first_solid(v.get("fills")) {
        node.fill = Some(fill);
    } else if node_type == NodeType::Frame {
        node.fill = figma_color_obj(v.get("backgroundColor")).or_else(|| Some("none".into()));
    }
    if let Some(stroke) = figma_first_solid(v.get("strokes")) {
        node.stroke = Some(stroke);
        node.stroke_width = v.get("strokeWeight").and_then(Value::as_f64).or(Some(1.0));
    }

    if node_type == NodeType::Text {
        node.text = v
            .get("characters")
            .and_then(Value::as_str)
            .map(String::from)
            .or_else(|| Some(String::new()));
        node.font_size = v
            .pointer("/style/fontSize")
            .and_then(Value::as_f64)
            .or(Some(16.0));
        node.font_weight = v
            .pointer("/style/fontWeight")
            .and_then(Value::as_u64)
            .map(|w| ((w / 100) * 100).clamp(100, 900) as u16);
    }

    if node_type == NodeType::Frame {
        match v.get("layoutMode").and_then(Value::as_str) {
            Some("HORIZONTAL") => node.layout = Some(LayoutMode::Horizontal),
            Some("VERTICAL") => node.layout = Some(LayoutMode::Vertical),
            _ => {}
        }
        node.gap = v.get("itemSpacing").and_then(Value::as_f64);
        node.padding = v.get("paddingLeft").and_then(Value::as_f64);
        if ftype == "COMPONENT" {
            node.component_main = Some(true);
        }
    }

    if node_type == NodeType::Path {
        let d = v
            .pointer("/fillGeometry/0/path")
            .or_else(|| v.pointer("/strokeGeometry/0/path"))
            .and_then(Value::as_str)
            .unwrap_or("M 0 0 L 10 0 L 10 10 Z");
        node.path_data = Some(d.to_string());
        node.path_width = Some(w);
        node.path_height = Some(h);
    }

    let this_id = node.id.clone();
    out.push(node);

    if node_type == NodeType::Frame {
        if let Some(children) = v.get("children").and_then(Value::as_array) {
            for ch in children {
                convert_figma_node(ch, Some(&this_id), page_id, (abs_x, abs_y), out);
            }
        }
    }
}

/// Imports a Pencil `.pen` JSON file into an Imhotep `Document`.
pub fn import_pen_json(name: &str, raw: &str) -> StorageResult<Document> {
    let v: Value = serde_json::from_str(raw)?;
    let mut doc = Document::blank(name);
    doc.nodes.clear();
    let page_id = "page-1".to_string();

    let children = v
        .get("children")
        .and_then(Value::as_array)
        .ok_or_else(|| StorageError::bad_request("Arquivo .pen sem children"))?;

    for item in children {
        convert_pen_node(item, None, &page_id, &mut doc.nodes);
    }
    Ok(validate_document(doc)?)
}

fn convert_pen_node(v: &Value, parent_id: Option<&str>, page_id: &str, out: &mut Vec<Node>) {
    let ptype = v.get("type").and_then(Value::as_str).unwrap_or("frame");
    let node_type = match ptype {
        "frame" | "group" => NodeType::Frame,
        "rectangle" => NodeType::Rectangle,
        "ellipse" => NodeType::Ellipse,
        "text" => NodeType::Text,
        "path" => NodeType::Path,
        _ => NodeType::Rectangle,
    };

    let x = v.get("x").and_then(Value::as_f64).unwrap_or(0.0);
    let y = v.get("y").and_then(Value::as_f64).unwrap_or(0.0);
    let w = v.get("width").and_then(Value::as_f64).unwrap_or(120.0).max(1.0);
    let h = v.get("height").and_then(Value::as_f64).unwrap_or(80.0).max(1.0);
    let name = v
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or(ptype)
        .to_string();

    let mut node = Node::base(node_type, name, x, y, w, h);
    node.id = new_id();
    node.parent_id = parent_id.map(String::from);
    node.page_id = Some(page_id.to_string());
    node.fill = v
        .get("fill")
        .and_then(Value::as_str)
        .and_then(normalize_svg_color);
    node.radius = v.get("cornerRadius").and_then(Value::as_f64);
    if node_type == NodeType::Text {
        node.text = v
            .get("content")
            .or_else(|| v.get("text"))
            .and_then(Value::as_str)
            .map(String::from);
        node.font_size = v.get("fontSize").and_then(Value::as_f64).or(Some(16.0));
    }
    if node_type == NodeType::Path {
        node.path_data = v
            .get("geometry")
            .or_else(|| v.get("d"))
            .and_then(Value::as_str)
            .map(String::from)
            .or_else(|| Some("M 0 0 L 10 10 Z".into()));
        node.path_width = Some(w);
        node.path_height = Some(h);
    }

    let this_id = node.id.clone();
    out.push(node);

    if node_type == NodeType::Frame {
        if let Some(children) = v.get("children").and_then(Value::as_array) {
            for ch in children {
                convert_pen_node(ch, Some(&this_id), page_id, out);
            }
        }
    }
}

fn figma_first_solid(val: Option<&Value>) -> Option<String> {
    let arr = val?.as_array()?;
    for item in arr {
        if item.get("visible").and_then(Value::as_bool) == Some(false) {
            continue;
        }
        if item.get("type").and_then(Value::as_str) == Some("SOLID") {
            return figma_color_obj(item.get("color"));
        }
    }
    None
}

fn figma_color_obj(c: Option<&Value>) -> Option<String> {
    let c = c?;
    let r = (c.get("r")?.as_f64()? * 255.0).round().clamp(0.0, 255.0) as u8;
    let g = (c.get("g")?.as_f64()? * 255.0).round().clamp(0.0, 255.0) as u8;
    let b = (c.get("b")?.as_f64()? * 255.0).round().clamp(0.0, 255.0) as u8;
    let a = (c.get("a").and_then(Value::as_f64).unwrap_or(1.0) * 255.0)
        .round()
        .clamp(0.0, 255.0) as u8;
    Some(format_hex_color(r, g, b, a))
}

fn extract_viewbox(svg: &str) -> Option<(f64, f64)> {
    if let Some(vb) = attr(svg, "viewBox") {
        let nums: Vec<f64> = vb
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter_map(|s| s.parse::<f64>().ok())
            .collect();
        if nums.len() == 4 {
            return Some((nums[2], nums[3]));
        }
    }
    Some((attr_f64(svg, "width")?, attr_f64(svg, "height")?))
}

fn attr<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    let pattern_dq = format!("{key}=\"");
    if let Some(i) = s.find(&pattern_dq) {
        let rest = &s[i + pattern_dq.len()..];
        let end = rest.find('"')?;
        return Some(&rest[..end]);
    }
    let pattern_sq = format!("{key}='");
    if let Some(i) = s.find(&pattern_sq) {
        let rest = &s[i + pattern_sq.len()..];
        let end = rest.find('\'')?;
        return Some(&rest[..end]);
    }
    None
}

fn attr_f64(s: &str, key: &str) -> Option<f64> {
    attr(s, key)?
        .trim_end_matches("px")
        .trim()
        .parse::<f64>()
        .ok()
}

fn normalize_svg_color(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.eq_ignore_ascii_case("none") {
        return Some("none".into());
    }
    if imhotep_core::parse_hex_color(s).is_some() {
        return Some(s.to_string());
    }
    match s.to_lowercase().as_str() {
        "black" => Some("#000000".into()),
        "white" => Some("#FFFFFF".into()),
        "red" => Some("#FF0000".into()),
        "green" => Some("#008000".into()),
        "blue" => Some("#0000FF".into()),
        "gray" | "grey" => Some("#808080".into()),
        _ => None,
    }
}
