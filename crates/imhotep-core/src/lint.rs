use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::model::{parse_hex_color, Document, Node, NodeType};

fn relative_luminance(r: u8, g: u8, b: u8) -> f64 {
    let channel = |c: u8| {
        let s = (c as f64) / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

pub fn contrast_ratio(fg: &str, bg: &str) -> Option<f64> {
    let (r1, g1, b1, _) = parse_hex_color(fg)?;
    let (r2, g2, b2, _) = parse_hex_color(bg)?;
    let l1 = relative_luminance(r1, g1, b1);
    let l2 = relative_luminance(r2, g2, b2);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    Some((hi + 0.05) / (lo + 0.05))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LintIssue {
    pub severity: String,
    pub node_id: String,
    pub name: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LintCounts {
    pub error: usize,
    pub warn: usize,
    pub info: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LintReport {
    pub ok: bool,
    pub counts: LintCounts,
    pub issues: Vec<LintIssue>,
}

fn is_generic_name(name: &str) -> bool {
    let lower = name.trim().to_lowercase();
    let trimmed = lower.trim_end_matches(|c: char| c.is_ascii_digit() || c.is_whitespace());
    matches!(
        trimmed,
        "frame" | "rectangle" | "ellipse" | "text" | "group" | "retângulo" | "elipse" | "texto"
    )
}

pub fn lint_design(doc: &Document) -> LintReport {
    let by_id: HashMap<&str, &Node> = doc.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let mut issues = Vec::new();

    let ancestor_fill = |node: &Node| -> String {
        let mut cur = node.parent_id.as_deref().and_then(|p| by_id.get(p).copied());
        while let Some(p) = cur {
            if let Some(fill) = doc.resolve_color(p, "fill") {
                if fill != "none" {
                    return fill;
                }
            }
            cur = p.parent_id.as_deref().and_then(|pid| by_id.get(pid).copied());
        }
        "#FFFFFF".to_string()
    };

    for n in &doc.nodes {
        if is_generic_name(&n.name) {
            issues.push(LintIssue {
                severity: "info".into(),
                node_id: n.id.clone(),
                name: n.name.clone(),
                message: "Nome genérico; nomeie pelo papel no layout.".into(),
            });
        }

        if let Some(parent) = n.parent_id.as_deref().and_then(|p| by_id.get(p)) {
            if n.x < 0.0
                || n.y < 0.0
                || n.x + n.width > parent.width + 0.5
                || n.y + n.height > parent.height + 0.5
            {
                issues.push(LintIssue {
                    severity: "warn".into(),
                    node_id: n.id.clone(),
                    name: n.name.clone(),
                    message: format!("Fora dos limites do pai \"{}\".", parent.name),
                });
            }
        }

        if n.node_type == NodeType::Text {
            if n.text.as_deref().unwrap_or("").trim().is_empty() {
                issues.push(LintIssue {
                    severity: "warn".into(),
                    node_id: n.id.clone(),
                    name: n.name.clone(),
                    message: "Texto vazio.".into(),
                });
            }
            let fs = doc.resolve_number(n, "fontSize").unwrap_or(16.0);
            if fs < 10.0 {
                issues.push(LintIssue {
                    severity: "warn".into(),
                    node_id: n.id.clone(),
                    name: n.name.clone(),
                    message: format!("Fonte de {fs}px, abaixo de 10px legível."),
                });
            }
            let fg = doc
                .resolve_color(n, "fill")
                .unwrap_or_else(|| "#000000".into());
            let bg = ancestor_fill(n);
            if let Some(ratio) = contrast_ratio(&fg, &bg) {
                let large = fs >= 24.0 || (fs >= 18.66 && n.font_weight.unwrap_or(400) >= 700);
                let min_ratio = if large { 3.0 } else { 4.5 };
                if ratio < min_ratio {
                    issues.push(LintIssue {
                        severity: "error".into(),
                        node_id: n.id.clone(),
                        name: n.name.clone(),
                        message: format!(
                            "Contraste {ratio:.2}:1 abaixo do mínimo WCAG {min_ratio}:1."
                        ),
                    });
                }
            }
        }

        let looks_button = n.node_type != NodeType::Text
            && (n.semantic_tag.as_deref() == Some("button")
                || n.name.to_lowercase().contains("button")
                || n.name.to_lowercase().contains("botão")
                || n.name.to_lowercase().contains("botao"));
        if looks_button && n.height < 40.0 {
            issues.push(LintIssue {
                severity: "warn".into(),
                node_id: n.id.clone(),
                name: n.name.clone(),
                message: format!("Alvo de toque de {}px de altura; use 40px+.", n.height),
            });
        }
    }

    // Sibling text overlap check
    let mut text_groups: HashMap<&str, Vec<&Node>> = HashMap::new();
    for n in doc.nodes.iter().filter(|n| n.node_type == NodeType::Text) {
        text_groups
            .entry(n.parent_id.as_deref().unwrap_or("root"))
            .or_default()
            .push(n);
    }
    for group in text_groups.values() {
        for i in 0..group.len() {
            for j in (i + 1)..group.len() {
                let a = group[i];
                let b = group[j];
                if a.x < b.x + b.width
                    && b.x < a.x + a.width
                    && a.y < b.y + b.height
                    && b.y < a.y + a.height
                {
                    issues.push(LintIssue {
                        severity: "warn".into(),
                        node_id: a.id.clone(),
                        name: a.name.clone(),
                        message: format!("Texto sobreposto a \"{}\".", b.name),
                    });
                }
            }
        }
    }

    let error = issues.iter().filter(|i| i.severity == "error").count();
    let warn = issues.iter().filter(|i| i.severity == "warn").count();
    let info = issues.iter().filter(|i| i.severity == "info").count();

    LintReport {
        ok: error == 0,
        counts: LintCounts { error, warn, info },
        issues,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameSummary {
    pub id: String,
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub fill: Option<String>,
    pub descendants: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextSummary {
    pub id: String,
    pub name: String,
    pub text: Option<String>,
    pub font_size: Option<f64>,
    pub fill: Option<String>,
    pub parent_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentSummary {
    pub name: String,
    pub pages: Vec<crate::model::Page>,
    pub node_counts: BTreeMap<String, usize>,
    pub frames: Vec<FrameSummary>,
    pub texts: Vec<TextSummary>,
    pub tokens: Vec<crate::model::Token>,
    pub interactions: usize,
    pub animations: usize,
}

pub fn describe_document(doc: &Document) -> DocumentSummary {
    let by_id: HashMap<&str, &Node> = doc.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let mut counts = BTreeMap::new();
    for n in &doc.nodes {
        let key = format!("{:?}", n.node_type).to_lowercase();
        *counts.entry(key).or_insert(0) += 1;
    }
    let frames = doc
        .nodes
        .iter()
        .filter(|n| n.node_type == NodeType::Frame && n.parent_id.is_none())
        .map(|f| {
            let descendants = doc
                .nodes
                .iter()
                .filter(|n| {
                    let mut p = n.parent_id.as_deref();
                    while let Some(pid) = p {
                        if pid == f.id {
                            return true;
                        }
                        p = by_id.get(pid).and_then(|x| x.parent_id.as_deref());
                    }
                    false
                })
                .count();
            FrameSummary {
                id: f.id.clone(),
                name: f.name.clone(),
                x: f.x,
                y: f.y,
                width: f.width,
                height: f.height,
                fill: f.fill.clone(),
                descendants,
            }
        })
        .collect();

    let texts = doc
        .nodes
        .iter()
        .filter(|n| n.node_type == NodeType::Text)
        .map(|n| TextSummary {
            id: n.id.clone(),
            name: n.name.clone(),
            text: n.text.clone(),
            font_size: n.font_size,
            fill: n.fill.clone(),
            parent_id: n.parent_id.clone(),
        })
        .collect();

    DocumentSummary {
        name: doc.name.clone(),
        pages: doc.pages.clone(),
        node_counts: counts,
        frames,
        texts,
        tokens: doc.tokens.clone(),
        interactions: doc.interactions.len(),
        animations: doc.animations.len(),
    }
}
