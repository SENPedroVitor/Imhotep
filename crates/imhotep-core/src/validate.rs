use std::collections::{HashMap, HashSet};

use crate::icons::has_icon;
use crate::model::{parse_hex_color, Document, Node, NodeType, Page};
use crate::{CoreError, CoreResult};

const BUILTIN_FONTS: &[&str] = &[
    "Inter",
    "Manrope",
    "Newsreader",
    "JetBrains Mono",
    "sans-serif",
    "monospace",
];

const SEMANTIC_TAGS: &[&str] = &[
    "div", "section", "main", "header", "footer", "article", "button", "p", "h1", "h2", "h3",
    "span", "nav", "input", "form", "table", "thead", "tbody", "tr", "th", "td", "label", "dialog", "aside", "a", "select", "option", "textarea", "ul", "li",
];

pub fn is_valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 100
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub fn is_valid_color(color: &str) -> bool {
    color.eq_ignore_ascii_case("none") || parse_hex_color(color).is_some()
}

pub fn is_valid_path_data(d: &str) -> bool {
    !d.is_empty()
        && d.len() <= 40_000
        && d.bytes().all(|b| {
            matches!(
                b,
                b'M' | b'm'
                    | b'L'
                    | b'l'
                    | b'H'
                    | b'h'
                    | b'V'
                    | b'v'
                    | b'C'
                    | b'c'
                    | b'S'
                    | b's'
                    | b'Q'
                    | b'q'
                    | b'T'
                    | b't'
                    | b'A'
                    | b'a'
                    | b'Z'
                    | b'z'
                    | b'0'..=b'9'
                    | b'e'
                    | b'E'
                    | b'.'
                    | b','
                    | b'+'
                    | b'-'
                    | b' '
                    | b'\t'
                    | b'\n'
                    | b'\r'
            )
        })
}

pub fn validate_document(mut doc: Document) -> CoreResult<Document> {
    if doc.schema_version != 1 {
        return Err(CoreError::bad_request("Versão de documento inválida"));
    }
    if doc.name.trim().is_empty() || doc.name.len() > 160 {
        return Err(CoreError::bad_request("Nome inválido"));
    }
    if doc.nodes.len() > 2000 {
        return Err(CoreError::bad_request("Limite de 2000 elementos"));
    }

    if doc.pages.is_empty() {
        doc.pages.push(Page {
            id: "page-1".into(),
            name: "Página 1".into(),
        });
    }
    if doc.pages.len() > 100 {
        return Err(CoreError::bad_request("Páginas inválidas"));
    }
    let mut page_ids = HashSet::new();
    for p in &doc.pages {
        if !is_valid_id(&p.id)
            || p.name.trim().is_empty()
            || p.name.len() > 100
            || !page_ids.insert(p.id.clone())
        {
            return Err(CoreError::bad_request("Página inválida"));
        }
    }
    let default_page = doc.pages[0].id.clone();

    let custom_fonts: HashSet<String> = doc.fonts.iter().map(|f| f.id.clone()).collect();
    let mut node_ids = HashSet::new();

    for n in &mut doc.nodes {
        if !is_valid_id(&n.id) || !node_ids.insert(n.id.clone()) {
            return Err(CoreError::bad_request("ID duplicado ou inválido"));
        }
        if n.name.len() > 200 {
            return Err(CoreError::bad_request("Nome de elemento inválido"));
        }
        for (k, v) in [
            ("x", n.x),
            ("y", n.y),
            ("width", n.width),
            ("height", n.height),
        ] {
            if !v.is_finite() || v.abs() > 20_000.0 {
                return Err(CoreError::bad_request(format!("Geometria inválida: {k}")));
            }
        }
        if n.width <= 0.0 || n.height <= 0.0 {
            return Err(CoreError::bad_request("Dimensões precisam ser positivas"));
        }
        if !n.fills.iter().chain(n.strokes.iter().map(|s|&s.paint)).all(|p|p.valid_mesh()) {
            return Err(CoreError::bad_request("Use uma malha de 2 a 16 linhas e colunas com cores hexadecimais"));
        }
        if let Some(fill) = &n.fill {
            if !is_valid_color(fill) {
                return Err(CoreError::bad_request("Cor inválida"));
            }
        }
        if let Some(stroke) = &n.stroke {
            if !is_valid_color(stroke) {
                return Err(CoreError::bad_request("Cor inválida"));
            }
        }
        for (k, opt) in [
            ("strokeWidth", n.stroke_width),
            ("radius", n.radius),
            ("fontSize", n.font_size),
        ] {
            if let Some(v) = opt {
                if !v.is_finite() || !(0.0..=1000.0).contains(&v) {
                    return Err(CoreError::bad_request(format!("{k} inválido")));
                }
            }
        }
        if let Some(op) = n.opacity {
            if !op.is_finite() || !(0.0..=1.0).contains(&op) {
                return Err(CoreError::bad_request("Opacidade inválida"));
            }
        }
        if let Some(text) = &n.text {
            if text.len() > 10_000 {
                return Err(CoreError::bad_request("Texto inválido"));
            }
        }
        if let Some(fam) = &n.font_family {
            if !BUILTIN_FONTS.contains(&fam.as_str()) && !custom_fonts.contains(fam) {
                return Err(CoreError::bad_request("Fonte não suportada"));
            }
        }
        if let Some(w) = n.font_weight {
            if ![100, 200, 300, 400, 500, 600, 700, 800, 900].contains(&w) {
                return Err(CoreError::bad_request("Peso inválido"));
            }
        }
        if n.node_type == NodeType::Icon {
            match &n.icon {
                Some(icon) if has_icon(icon) => {}
                _ => return Err(CoreError::bad_request("Ícone não suportado")),
            }
        }
        if n.node_type == NodeType::Avatar {
            let Some(props) = &n.avatar else {
                return Err(CoreError::bad_request("Mascote sem definição open-bot-avatar"));
            };
            if let Err(msg) = crate::avatar::validate_avatar_props(props, &n.name) {
                return Err(CoreError::bad_request(msg));
            }
        }
        if n.node_type == NodeType::Path {
            match &n.path_data {
                Some(d) if is_valid_path_data(d) => {}
                _ => return Err(CoreError::bad_request("Caminho vetorial inválido")),
            }
        } else if n.node_type != NodeType::Avatar {
            if let Some(d) = &n.path_data {
                if !is_valid_path_data(d) {
                    return Err(CoreError::bad_request("Caminho vetorial inválido"));
                }
            }
        }
        if n.path_width.is_some() != n.path_height.is_some() {
            return Err(CoreError::bad_request(
                "Informe largura e altura de referência do vetor juntas",
            ));
        }
        if n.node_type == NodeType::Image {
            let valid = n.src.as_ref().is_some_and(|s| {
                s.len() <= 1_000_000
                    && (s.starts_with("data:image/png;base64,")
                        || s.starts_with("data:image/webp;base64,")
                        || s.starts_with("data:image/jpeg;base64,"))
            });
            if !valid {
                return Err(CoreError::bad_request("Imagem inválida"));
            }
        }
        if let Some(tag) = &n.semantic_tag {
            if !SEMANTIC_TAGS.contains(&tag.as_str()) {
                return Err(CoreError::bad_request("Tag semântica inválida"));
            }
        }
        if let Some(cols) = n.columns {
            if !(1..=24).contains(&cols) {
                return Err(CoreError::bad_request("Colunas inválidas"));
            }
        }
        for opt in [n.gap, n.padding] {
            if let Some(v) = opt {
                if !v.is_finite() || !(0.0..=2000.0).contains(&v) {
                    return Err(CoreError::bad_request("Espaçamento inválido"));
                }
            }
        }
        if let Some(rot) = n.rotation {
            if !rot.is_finite() || rot.abs() > 36_000.0 {
                return Err(CoreError::bad_request("Rotação inválida"));
            }
        }
        if n.page_id.is_none() {
            n.page_id = Some(default_page.clone());
        }
        if !page_ids.contains(n.page_id.as_deref().unwrap_or("")) {
            return Err(CoreError::bad_request("Página do elemento não existe"));
        }
    }

    // Validate hierarchy cycles, parent types, page consistency, and component references
    let map: HashMap<String, &Node> = doc.nodes.iter().map(|n| (n.id.clone(), n)).collect();
    for n in &doc.nodes {
        let mut seen = HashSet::from([n.id.as_str()]);
        let mut parent = n.parent_id.as_deref();
        while let Some(pid) = parent {
            let pnode = map
                .get(pid)
                .ok_or_else(|| CoreError::bad_request("Hierarquia inválida"))?;
            if !seen.insert(pid) {
                return Err(CoreError::bad_request("Hierarquia inválida"));
            }
            if pnode.node_type != NodeType::Frame {
                return Err(CoreError::bad_request("Parent deve ser frame"));
            }
            if pnode.page_id != n.page_id {
                return Err(CoreError::bad_request("Pai em página diferente"));
            }
            parent = pnode.parent_id.as_deref();
        }
        if let Some(cid) = &n.component_id {
            let main = map.get(cid.as_str());
            if !main.is_some_and(|m| m.component_main == Some(true)) {
                return Err(CoreError::bad_request("Componente principal não existe"));
            }
        }
    }

    // Validate flows
    if doc.flows.len() > 50 {
        return Err(CoreError::bad_request("Fluxos inválidos"));
    }
    let mut flow_ids = HashSet::new();
    for f in &doc.flows {
        let start = map.get(f.start_frame_id.as_str());
        if !is_valid_id(&f.id)
            || !flow_ids.insert(f.id.clone())
            || f.name.trim().is_empty()
            || !start.is_some_and(|s| s.node_type == NodeType::Frame && s.parent_id.is_none())
        {
            return Err(CoreError::bad_request("Fluxo inválido"));
        }
    }

    // Validate tokens
    if doc.tokens.len() > 500 {
        return Err(CoreError::bad_request("Tokens inválidos"));
    }
    let mut token_ids = HashSet::new();
    for t in &doc.tokens {
        if !is_valid_id(&t.id) || !token_ids.insert(t.id.clone()) || t.name.trim().is_empty() {
            return Err(CoreError::bad_request("Token inválido"));
        }
    }

    Ok(doc)
}
