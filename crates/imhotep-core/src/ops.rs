use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::geometry::{boolean_combine, BooleanKind};
use crate::model::*;
use crate::validate::validate_document;
use crate::{new_id, CoreError, CoreResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Operation {
    CreateNode {
        node: Node,
    },
    UpdateNode {
        id: String,
        changes: Map<String, Value>,
    },
    DeleteNode {
        id: String,
    },
    RenameProject {
        name: String,
    },
    SwitchVariant {
        id: String,
        #[serde(rename = "componentId")]
        component_id: String,
    },
    CreateComponent {
        id: String,
    },
    InstantiateComponent {
        #[serde(rename = "componentId")]
        component_id: String,
        id: String,
        x: f64,
        y: f64,
        #[serde(default, rename = "parentId")]
        parent_id: Option<String>,
        #[serde(default, rename = "pageId")]
        page_id: Option<String>,
    },
    SetProjectData {
        field: String,
        value: Value,
    },
    AddPage {
        id: String,
        name: String,
    },
    DeletePage {
        id: String,
    },
    EditBoolean {
        id: String,
        operation: Option<BooleanKind>,
    },
    Boolean {
        ids: Vec<String>,
        operation: BooleanKind,
        #[serde(default)]
        id: Option<String>,
        #[serde(default)]
        keep_originals: bool,
    },
    Comment {
        id: String,
        #[serde(default, rename = "nodeId")]
        node_id: Option<String>,
        text: String,
        #[serde(default)]
        author: Option<String>,
    },
    ResolveComment {
        id: String,
        #[serde(default)]
        resolved: Option<bool>,
    },
    Task {
        id: String,
        #[serde(default, rename = "nodeId")]
        node_id: Option<String>,
        text: String,
        #[serde(default)]
        role: Option<String>,
        #[serde(default, rename = "dependsOn")]
        depends_on: Option<String>,
        #[serde(default)]
        author: Option<String>,
    },
    ClaimTask {
        id: String,
        #[serde(default)]
        author: Option<String>,
    },
    SubmitTask {
        id: String,
        result: String,
    },
    ReviewTask {
        id: String,
        approve: bool,
    },
    DefineTheme {
        id: String,
        values: BTreeMap<String, Value>,
    },
    UseTheme {
        id: String,
    },
    ConnectCode {
        id: String,
        name: String,
        from: String,
        #[serde(default)]
        default: bool,
        #[serde(default)]
        props: Option<Value>,
    },
}

const IMMUTABLE_KEYS: &[&str] = &["id", "type", "booleanSource"];
const NON_PROPAGATED_KEYS: &[&str] = &[
    "id",
    "type",
    "pageId",
    "parentId",
    "componentId",
    "componentMain",
    "componentSetId",
    "sourceId",
    "instanceOverrides",
];

pub fn apply_operations(document: &Document, operations: &[Operation]) -> CoreResult<Document> {
    if operations.is_empty() || operations.len() > 200 {
        return Err(CoreError::bad_request(
            "Lote deve conter de 1 a 200 operações",
        ));
    }

    let mut doc = document.clone();
    let mut had_delete = false;

    for op in operations {
        match op {
            Operation::SwitchVariant { id, component_id } => {
                switch_variant(&mut doc, id, component_id)?
            }
            Operation::CreateNode { node } => {
                if doc.nodes.iter().any(|n| n.id == node.id) {
                    return Err(CoreError::bad_request("ID já existe"));
                }
                doc.nodes.push(node.clone());
            }
            Operation::UpdateNode { id, changes } => {
                for key in changes.keys() {
                    if IMMUTABLE_KEYS.contains(&key.as_str()) {
                        return Err(CoreError::bad_request("Alteração inválida"));
                    }
                }
                let idx = doc
                    .nodes
                    .iter()
                    .position(|n| n.id == *id)
                    .ok_or_else(|| CoreError::not_found("Elemento não encontrado"))?;

                if doc.nodes[idx].boolean_source.is_some()
                    && ["pathData", "pathWidth", "pathHeight"]
                        .iter()
                        .any(|key| changes.contains_key(*key))
                {
                    return Err(CoreError::bad_request(
                        "Separe as formas antes de editar o caminho",
                    ));
                }
                // Apply recursive constraints resize when resizing a free-layout frame
                let is_frame = doc.nodes[idx].node_type == NodeType::Frame;
                let new_w = changes.get("width").and_then(Value::as_f64);
                let new_h = changes.get("height").and_then(Value::as_f64);
                if is_frame && (new_w.is_some() || new_h.is_some()) {
                    let old_w = doc.nodes[idx].width;
                    let old_h = doc.nodes[idx].height;
                    let target_w = new_w.unwrap_or(old_w);
                    let target_h = new_h.unwrap_or(old_h);
                    apply_constraints_resize(&mut doc.nodes, id, old_w, old_h, target_w, target_h);
                }

                // Merge JSON changes into node
                let mut val = serde_json::to_value(&doc.nodes[idx])?;
                let obj = val
                    .as_object_mut()
                    .ok_or_else(|| CoreError::bad_request("Alteração inválida"))?;
                for (k, v) in changes {
                    if v.is_null() {
                        obj.remove(k);
                    } else {
                        obj.insert(k.clone(), v.clone());
                    }
                }
                let mut updated: Node = serde_json::from_value(val)?;

                // Track instance overrides
                if updated.source_id.is_some()
                    && updated.component_main != Some(true)
                    && !changes.contains_key("instanceOverrides")
                {
                    for k in changes.keys() {
                        if !updated.instance_overrides.contains(k) {
                            updated.instance_overrides.push(k.clone());
                        }
                    }
                }
                let is_main = updated.component_main == Some(true);
                let updated_id = updated.id.clone();
                doc.nodes[idx] = updated;

                // Propagate edits from component main/children to non-overridden instances
                let inst_indices: Vec<usize> = doc
                    .nodes
                    .iter()
                    .enumerate()
                    .filter(|(_, n)| {
                        n.source_id.as_deref() == Some(updated_id.as_str())
                            && n.component_main != Some(true)
                    })
                    .map(|(i, _)| i)
                    .collect();

                for inst_idx in inst_indices {
                    let overrides = doc.nodes[inst_idx].instance_overrides.clone();
                    let mut inst_val = serde_json::to_value(&doc.nodes[inst_idx])?;
                    if let Some(inst_obj) = inst_val.as_object_mut() {
                        for (k, v) in changes {
                            if NON_PROPAGATED_KEYS.contains(&k.as_str())
                                || (is_main && matches!(k.as_str(), "x" | "y" | "name"))
                                || overrides.contains(k)
                            {
                                continue;
                            }
                            if v.is_null() {
                                inst_obj.remove(k);
                            } else {
                                inst_obj.insert(k.clone(), v.clone());
                            }
                        }
                    }
                    doc.nodes[inst_idx] = serde_json::from_value(inst_val)?;
                }
            }
            Operation::DeleteNode { id } => {
                if !doc.nodes.iter().any(|n| n.id == *id) {
                    return Err(CoreError::not_found("Elemento não encontrado"));
                }
                had_delete = true;
                let mut deleted = HashSet::from([id.clone()]);
                loop {
                    let before = deleted.len();
                    for n in &doc.nodes {
                        if let Some(pid) = &n.parent_id {
                            if deleted.contains(pid) {
                                deleted.insert(n.id.clone());
                            }
                        }
                    }
                    if deleted.len() == before {
                        break;
                    }
                }
                doc.nodes.retain(|n| !deleted.contains(&n.id));
            }
            Operation::RenameProject { name } => {
                doc.name = name.clone();
            }
            Operation::CreateComponent { id } => {
                let n = doc
                    .node_mut(id)
                    .ok_or_else(|| CoreError::not_found("Elemento não encontrado"))?;
                if n.node_type != NodeType::Frame {
                    return Err(CoreError::bad_request(
                        "Apenas frames podem se tornar componentes",
                    ));
                }
                n.component_main = Some(true);
            }
            Operation::InstantiateComponent {
                component_id,
                id,
                x,
                y,
                parent_id,
                page_id,
            } => {
                let main = doc
                    .node(component_id)
                    .ok_or_else(|| CoreError::not_found("Componente principal não existe"))?
                    .clone();
                if main.component_main != Some(true) {
                    return Err(CoreError::bad_request("Nó não é componente principal"));
                }
                let target_page = page_id
                    .clone()
                    .or_else(|| {
                        parent_id
                            .as_deref()
                            .and_then(|pid| doc.node(pid))
                            .and_then(|p| p.page_id.clone())
                    })
                    .or_else(|| main.page_id.clone());

                // Collect subtree of main component
                let mut subtree_ids = vec![main.id.clone()];
                let mut idx = 0;
                while idx < subtree_ids.len() {
                    let pid = subtree_ids[idx].clone();
                    for n in &doc.nodes {
                        if n.parent_id.as_deref() == Some(pid.as_str()) {
                            subtree_ids.push(n.id.clone());
                        }
                    }
                    idx += 1;
                }

                let mut id_map = HashMap::new();
                id_map.insert(main.id.clone(), id.clone());
                for old_id in &subtree_ids[1..] {
                    id_map.insert(old_id.clone(), new_id());
                }

                for old_id in &subtree_ids {
                    let src = doc.node(old_id).unwrap().clone();
                    let mut clone = src.clone();
                    clone.id = id_map[old_id].clone();
                    clone.component_main = None;
                    clone.source_id = Some(src.id.clone());
                    clone.instance_overrides.clear();
                    clone.page_id = target_page.clone();
                    if old_id == &main.id {
                        clone.component_id = Some(main.id.clone());
                        clone.parent_id = parent_id.clone();
                        clone.x = *x;
                        clone.y = *y;
                    } else {
                        clone.component_id = None;
                        clone.parent_id =
                            src.parent_id.as_ref().and_then(|p| id_map.get(p).cloned());
                    }
                    doc.nodes.push(clone);
                }
            }
            Operation::SetProjectData { field, value } => match field.as_str() {
                "tokens" => doc.tokens = serde_json::from_value(value.clone())?,
                "interactions" => doc.interactions = serde_json::from_value(value.clone())?,
                "animations" => doc.animations = serde_json::from_value(value.clone())?,
                "flows" => doc.flows = serde_json::from_value(value.clone())?,
                "pages" => doc.pages = serde_json::from_value(value.clone())?,
                "fonts" => doc.fonts = serde_json::from_value(value.clone())?,
                "variableModes" => doc.variable_modes = serde_json::from_value(value.clone())?,
                "activeMode" => doc.active_mode = serde_json::from_value(value.clone())?,
                "prototypeVariables" => {
                    doc.prototype_variables = serde_json::from_value(value.clone())?
                }
                _ => return Err(CoreError::bad_request("Campo de projeto não suportado")),
            },
            Operation::AddPage { id, name } => {
                doc.pages.push(Page {
                    id: id.clone(),
                    name: name.clone(),
                });
            }
            Operation::DeletePage { id } => {
                if doc.pages.len() <= 1 {
                    return Err(CoreError::bad_request(
                        "Não é possível remover a última página",
                    ));
                }
                doc.pages.retain(|p| p.id != *id);
                doc.nodes
                    .retain(|n| n.page_id.as_deref() != Some(id.as_str()));
                had_delete = true;
            }
            Operation::EditBoolean { id, operation } => {
                let index = doc
                    .nodes
                    .iter()
                    .position(|n| n.id == *id)
                    .ok_or_else(|| CoreError::not_found("Forma ausente"))?;
                let n = &mut doc.nodes[index];
                let mut src = n
                    .boolean_source
                    .take()
                    .ok_or_else(|| CoreError::bad_request("Sem formas originais"))?;
                let [x, y, w, h] = src.bounds;
                if n.locked || w <= 0. || h <= 0. || src.operands.len() < 2 {
                    return Err(CoreError::bad_request(
                        "Forma bloqueada ou composição inválida",
                    ));
                }
                let (sx, sy) = (n.width / w, n.height / h);
                let angle = n.rotation.unwrap_or_default();
                let (sin, cos) = angle.to_radians().sin_cos();
                for (_, a) in &mut src.operands {
                    if (sx - sy).abs() > 1e-8
                        && (a.rotation.unwrap_or_default() != 0.
                            || a.radius.unwrap_or_default() > 0.
                            || matches!(a.node_type, NodeType::Polygon | NodeType::Star))
                    {
                        return Err(CoreError::bad_request("Restaure as proporções da composição para preservar as curvas e rotações"));
                    }
                    // Scale around the original bounding box, then rotate each center.
                    let dx = (a.x + a.width / 2. - x - w / 2.) * sx;
                    let dy = (a.y + a.height / 2. - y - h / 2.) * sy;
                    a.width *= sx;
                    a.height *= sy;
                    a.radius = a.radius.map(|r| r * sx);
                    a.x = n.x + (n.width - a.width) / 2. + dx * cos - dy * sin;
                    a.y = n.y + (n.height - a.height) / 2. + dx * sin + dy * cos;
                    if angle != 0. {
                        a.rotation = Some(a.rotation.unwrap_or_default() + angle);
                    }
                    a.page_id = n.page_id.clone();
                    a.parent_id = n.parent_id.clone();
                }
                if let Some(op) = operation {
                    let refs = src.operands.iter().map(|(_, a)| a).collect::<Vec<_>>();
                    let path = boolean_combine(&refs, *op, id.clone())?;
                    src.operation = *op;
                    src.bounds = [path.x, path.y, path.width, path.height];
                    [n.x, n.y, n.width, n.height] = src.bounds;
                    n.rotation = None;
                    n.path_data = path.path_data;
                    n.path_width = path.path_width;
                    n.path_height = path.path_height;
                    if n.name.starts_with("Boolean ") {
                        n.name = path.name;
                    }
                    n.boolean_source = Some(src);
                } else {
                    doc.nodes.remove(index);
                    src.operands.sort_by_key(|(z, _)| *z);
                    for (z, a) in src.operands {
                        if doc.node(&a.id).is_some() {
                            return Err(CoreError::bad_request("ID da forma original em uso"));
                        }
                        doc.nodes.insert(z.min(doc.nodes.len()), a);
                    }
                    had_delete = true;
                }
            }
            Operation::Boolean {
                ids,
                operation,
                id,
                keep_originals,
            } => {
                let mut refs = Vec::new();
                for nid in ids {
                    let n = doc
                        .node(nid)
                        .ok_or_else(|| CoreError::not_found("Elemento não encontrado"))?;
                    refs.push(n);
                }
                let mut result =
                    boolean_combine(&refs, *operation, id.clone().unwrap_or_else(new_id))?;
                if !keep_originals {
                    let remove_set: HashSet<&str> = ids.iter().map(String::as_str).collect();
                    if remove_set.len() != refs.len()
                        || refs.iter().any(|a| {
                            a.locked
                                || a.page_id != result.page_id
                                || a.parent_id != result.parent_id
                                || !matches!(
                                    a.node_type,
                                    NodeType::Rectangle
                                        | NodeType::Ellipse
                                        | NodeType::Path
                                        | NodeType::Star
                                        | NodeType::Polygon
                                )
                        })
                    {
                        return Err(CoreError::bad_request(
                            "Selecione formas distintas, desbloqueadas e do mesmo grupo",
                        ));
                    }
                    result.boolean_source = Some(Box::new(BooleanSource {
                        operation: *operation,
                        bounds: [result.x, result.y, result.width, result.height],
                        operands: refs
                            .into_iter()
                            .map(|a| {
                                (
                                    doc.nodes.iter().position(|b| b.id == a.id).unwrap(),
                                    a.clone(),
                                )
                            })
                            .collect(),
                    }));
                    doc.nodes.retain(|n| !remove_set.contains(n.id.as_str()));
                    had_delete = true;
                }
                doc.nodes.push(result);
            }
            Operation::Comment {
                id,
                node_id,
                text,
                author,
            } => {
                let s = doc.studio.get_or_insert_with(StudioMeta::default);
                s.comments.push(Comment {
                    id: id.clone(),
                    node_id: node_id.clone(),
                    text: text.clone(),
                    author: author.clone().unwrap_or_else(|| "local".into()),
                    resolved: false,
                });
            }
            Operation::ResolveComment { id, resolved } => {
                let s = doc.studio.get_or_insert_with(StudioMeta::default);
                let c = s
                    .comments
                    .iter_mut()
                    .find(|c| c.id == *id)
                    .ok_or_else(|| CoreError::not_found("Comentário ausente"))?;
                c.resolved = resolved.unwrap_or(true);
            }
            Operation::Task {
                id,
                node_id,
                text,
                role,
                depends_on,
                author,
            } => {
                let s = doc.studio.get_or_insert_with(StudioMeta::default);
                s.tasks.push(StudioTask {
                    id: id.clone(),
                    node_id: node_id.clone(),
                    text: text.clone(),
                    author: author.clone().unwrap_or_else(|| "local".into()),
                    role: role.clone().unwrap_or_else(|| "designer".into()),
                    depends_on: depends_on.clone(),
                    status: "open".into(),
                    assignee: None,
                    result: None,
                });
            }
            Operation::ClaimTask { id, author } => {
                let s = doc.studio.get_or_insert_with(StudioMeta::default);
                let t = s
                    .tasks
                    .iter_mut()
                    .find(|t| t.id == *id)
                    .ok_or_else(|| CoreError::not_found("Tarefa ausente"))?;
                t.status = "working".into();
                t.assignee = Some(author.clone().unwrap_or_else(|| "local".into()));
            }
            Operation::SubmitTask { id, result } => {
                let s = doc.studio.get_or_insert_with(StudioMeta::default);
                let t = s
                    .tasks
                    .iter_mut()
                    .find(|t| t.id == *id)
                    .ok_or_else(|| CoreError::not_found("Tarefa ausente"))?;
                t.status = "review".into();
                t.result = Some(result.clone());
            }
            Operation::ReviewTask { id, approve } => {
                let s = doc.studio.get_or_insert_with(StudioMeta::default);
                let t = s
                    .tasks
                    .iter_mut()
                    .find(|t| t.id == *id)
                    .ok_or_else(|| CoreError::not_found("Tarefa ausente"))?;
                t.status = if *approve { "done" } else { "open" }.into();
            }
            Operation::DefineTheme { id, values } => {
                let s = doc.studio.get_or_insert_with(StudioMeta::default);
                if let Some(existing) = s.themes.iter_mut().find(|t| t.id == *id) {
                    existing.values = values.clone();
                } else {
                    s.themes.push(ThemeDef {
                        id: id.clone(),
                        values: values.clone(),
                    });
                }
            }
            Operation::UseTheme { id } => {
                let theme_values = doc
                    .studio
                    .as_ref()
                    .and_then(|s| s.themes.iter().find(|t| t.id == *id))
                    .map(|t| t.values.clone())
                    .ok_or_else(|| CoreError::not_found("Tema não encontrado"))?;
                for token in &mut doc.tokens {
                    if let Some(v) = theme_values.get(&token.id) {
                        token.value = v.clone();
                    }
                }
                doc.active_mode = Some(id.clone());
            }
            Operation::ConnectCode {
                id,
                name,
                from,
                default,
                props,
            } => {
                let s = doc.studio.get_or_insert_with(StudioMeta::default);
                s.links.retain(|l| l.id != *id);
                s.links.push(CodeLink {
                    id: id.clone(),
                    name: name.clone(),
                    from: from.clone(),
                    default: *default,
                    props: props.clone(),
                });
            }
        }
    }

    if had_delete {
        maintain_references(&mut doc);
    }

    validate_document(doc)
}

fn apply_constraints_resize(
    nodes: &mut [Node],
    parent_id: &str,
    old_w: f64,
    old_h: f64,
    new_w: f64,
    new_h: f64,
) {
    let layout = nodes
        .iter()
        .find(|n| n.id == parent_id)
        .and_then(|n| n.layout);
    if matches!(
        layout,
        Some(LayoutMode::Horizontal | LayoutMode::Vertical | LayoutMode::Grid)
    ) {
        return;
    }

    let child_indices: Vec<usize> = nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.parent_id.as_deref() == Some(parent_id))
        .map(|(i, _)| i)
        .collect();

    for ci in child_indices {
        let Some(c) = nodes[ci].constraints else {
            continue;
        };
        let prev_cw = nodes[ci].width;
        let prev_ch = nodes[ci].height;

        match c.horizontal {
            HorizontalConstraint::Left => {}
            HorizontalConstraint::Right => nodes[ci].x += new_w - old_w,
            HorizontalConstraint::Center => nodes[ci].x += (new_w - old_w) / 2.0,
            HorizontalConstraint::Stretch => {
                nodes[ci].width = (nodes[ci].width + new_w - old_w).max(1.0);
            }
            HorizontalConstraint::Scale => {
                if old_w > 0.0 {
                    let ratio = new_w / old_w;
                    nodes[ci].x *= ratio;
                    nodes[ci].width = (nodes[ci].width * ratio).max(1.0);
                }
            }
        }

        match c.vertical {
            VerticalConstraint::Top => {}
            VerticalConstraint::Bottom => nodes[ci].y += new_h - old_h,
            VerticalConstraint::Center => nodes[ci].y += (new_h - old_h) / 2.0,
            VerticalConstraint::Stretch => {
                nodes[ci].height = (nodes[ci].height + new_h - old_h).max(1.0);
            }
            VerticalConstraint::Scale => {
                if old_h > 0.0 {
                    let ratio = new_h / old_h;
                    nodes[ci].y *= ratio;
                    nodes[ci].height = (nodes[ci].height * ratio).max(1.0);
                }
            }
        }

        if nodes[ci].node_type == NodeType::Frame
            && ((nodes[ci].width - prev_cw).abs() > 1e-6
                || (nodes[ci].height - prev_ch).abs() > 1e-6)
        {
            let cid = nodes[ci].id.clone();
            let cw = nodes[ci].width;
            let ch = nodes[ci].height;
            apply_constraints_resize(nodes, &cid, prev_cw, prev_ch, cw, ch);
        }
    }
}

fn maintain_references(doc: &mut Document) {
    let ids: HashSet<String> = doc.nodes.iter().map(|n| n.id.clone()).collect();
    doc.flows.retain(|f| ids.contains(&f.start_frame_id));
    doc.animations.retain(|a| ids.contains(&a.node_id));
    let anim_ids: HashSet<String> = doc.animations.iter().map(|a| a.id.clone()).collect();
    doc.interactions.retain(|i| {
        ids.contains(&i.source_id)
            && i.target_id.as_ref().is_none_or(|t| ids.contains(t))
            && i.animation_id.as_ref().is_none_or(|a| anim_ids.contains(a))
    });
    for n in &mut doc.nodes {
        if let Some(cid) = &n.component_id {
            if !ids.contains(cid) {
                n.component_id = None;
            }
        }
        if let Some(sid) = &n.source_id {
            if !ids.contains(sid) {
                n.source_id = None;
            }
        }
    }
    if let Some(s) = &mut doc.studio {
        s.comments
            .retain(|c| c.node_id.as_ref().is_none_or(|nid| ids.contains(nid)));
        s.tasks
            .retain(|t| t.node_id.as_ref().is_none_or(|nid| ids.contains(nid)));
        s.links.retain(|l| ids.contains(&l.id));
    }
}

// High-level AI screen builder (parity with `src/core/ai.js::buildScreen`)

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenSpec {
    pub name: String,
    #[serde(default = "default_screen_w")]
    pub width: f64,
    #[serde(default = "default_screen_h")]
    pub height: f64,
    #[serde(default)]
    pub background: Option<String>,
    #[serde(default = "default_padding")]
    pub padding: f64,
    #[serde(default = "default_gap")]
    pub gap: f64,
    #[serde(default)]
    pub tokens: Vec<Token>,
    #[serde(default)]
    pub elements: Vec<ScreenElementSpec>,
}

fn default_screen_w() -> f64 {
    390.0
}
fn default_screen_h() -> f64 {
    844.0
}
fn default_padding() -> f64 {
    24.0
}
fn default_gap() -> f64 {
    16.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenElementSpec {
    #[serde(default, alias = "children", skip_serializing_if = "Vec::is_empty")]
    pub elements: Vec<ScreenElementSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<LayoutMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub padding: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gap: Option<f64>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub component_id: Option<String>,
    #[serde(default)]
    pub component: Option<bool>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub height: Option<f64>,
    #[serde(default)]
    pub fill: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub font_size: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
}

pub fn build_screen(spec: &ScreenSpec, doc: &Document) -> CoreResult<(String, Vec<Operation>)> {
    let mut ops = Vec::new();
    let mut all_tokens = doc.tokens.clone();
    if !spec.tokens.is_empty() {
        for t in &spec.tokens {
            if !all_tokens.iter().any(|x| x.id == t.id) {
                all_tokens.push(t.clone());
            }
        }
        ops.push(Operation::SetProjectData {
            field: "tokens".into(),
            value: serde_json::to_value(&all_tokens)?,
        });
    }

    let resolve_color = |raw: Option<&str>, fallback: &str| -> (String, Option<String>) {
        if let Some(r) = raw {
            if let Some(tid) = r.strip_prefix('$') {
                if let Some(tok) = all_tokens.iter().find(|t| t.id == tid) {
                    if let Some(hex) = tok.value.as_str() {
                        return (hex.to_string(), Some(tid.to_string()));
                    }
                }
            }
            return (r.to_string(), None);
        }
        (fallback.to_string(), None)
    };

    let next_x = doc
        .nodes
        .iter()
        .filter(|n| n.parent_id.is_none())
        .map(|n| n.x + n.width)
        .fold(0.0_f64, f64::max)
        + if doc.nodes.is_empty() { 0.0 } else { 60.0 };

    let page_id = doc
        .pages
        .first()
        .map(|p| p.id.clone())
        .unwrap_or_else(|| "page-1".into());
    let frame_id = format!("ai-frame-{}", &new_id()[..8]);
    let (bg, bg_tok) = resolve_color(spec.background.as_deref(), "#FFFFFF");

    let mut frame = Node::new_frame(&spec.name, next_x, 0.0, spec.width, spec.height);
    frame.id = frame_id.clone();
    frame.page_id = Some(page_id.clone());
    frame.fill = Some(bg);
    frame.radius = Some(16.0);
    frame.layout = Some(LayoutMode::Vertical);
    frame.padding = Some(spec.padding);
    frame.gap = Some(spec.gap);
    frame.clip = Some(true);
    if let Some(t) = bg_tok {
        frame.token_bindings.insert("fill".into(), t);
    }
    ops.push(Operation::CreateNode { node: frame });

    let content_w = (spec.width - spec.padding * 2.0).max(40.0);
    let mut y = spec.padding;

    for (i, el) in spec.elements.iter().enumerate() {
        if let Some(cid) = &el.component_id {
            ops.push(Operation::InstantiateComponent {
                component_id: cid.clone(),
                id: format!("ai-inst-{i}-{}", &new_id()[..6]),
                x: spec.padding,
                y,
                parent_id: Some(frame_id.clone()),
                page_id: Some(page_id.clone()),
            });
            y += el.height.unwrap_or(48.0) + spec.gap;
            continue;
        }

        let kind = el.kind.as_deref().unwrap_or("text");
        if !el.elements.is_empty() {
            let layout = el.layout.unwrap_or(if kind == "row" {
                LayoutMode::Horizontal
            } else {
                LayoutMode::Vertical
            });
            let pad = el.padding.unwrap_or(0.);
            let gap = el.gap.unwrap_or(8.);
            let width = if layout == LayoutMode::Horizontal {
                2. * pad
                    + (content_w - 2. * pad - gap * (el.elements.len() - 1) as f64)
                        / el.elements.len() as f64
            } else {
                content_w
            };
            if width <= 2. * pad {
                return Err(CoreError::bad_request(
                    "Largura insuficiente para as colunas",
                ));
            }
            let nested = ScreenSpec {
                name: el.name.clone().unwrap_or_else(|| kind.into()),
                width,
                height: el.height.unwrap_or(120.),
                background: el.fill.clone(),
                padding: pad,
                gap,
                tokens: vec![],
                elements: el.elements.clone(),
            };
            let (root, mut group) = build_screen(&nested, doc)?;
            let heights: Vec<f64> = group
                .iter()
                .filter_map(|op| match op {
                    Operation::CreateNode { node } if node.parent_id.as_ref() == Some(&root) => {
                        Some(node.height)
                    }
                    Operation::InstantiateComponent { component_id, .. } => {
                        doc.node(component_id).map(|n| n.height)
                    }
                    _ => None,
                })
                .collect();
            let h = el
                .height
                .unwrap_or(
                    2. * pad
                        + if layout == LayoutMode::Horizontal {
                            heights.iter().copied().fold(1., f64::max)
                        } else {
                            heights.iter().sum::<f64>()
                                + gap * heights.len().saturating_sub(1) as f64
                        },
                )
                .max(1.);
            if let Some(Operation::CreateNode { node }) = group.first_mut() {
                node.parent_id = Some(frame_id.clone());
                node.x = spec.padding;
                node.y = y;
                node.width = content_w;
                node.height = h;
                node.layout = Some(layout);
                node.radius = None;
                node.component_main = el.component;
                if el.fill.is_none() {
                    node.fill = None
                }
            }
            ops.extend(group);
            y += h + spec.gap;
            continue;
        }
        match kind {
            "heading" | "text" => {
                let fs = el
                    .font_size
                    .unwrap_or(if kind == "heading" { 26.0 } else { 15.0 });
                let h = el
                    .height
                    .unwrap_or(if kind == "heading" { 38.0 } else { 24.0 });
                let (col, col_tok) = resolve_color(
                    el.color.as_deref().or(el.fill.as_deref()),
                    if kind == "heading" {
                        "#181920"
                    } else {
                        "#475569"
                    },
                );
                let mut t = Node::new_text(
                    el.name
                        .clone()
                        .unwrap_or_else(|| format!("Texto {}", i + 1)),
                    spec.padding,
                    y,
                    content_w,
                    h,
                    el.text.clone().unwrap_or_default(),
                );
                t.parent_id = Some(frame_id.clone());
                t.page_id = Some(page_id.clone());
                t.font_size = Some(fs);
                if let Some(family) = &el.font_family {
                    t.font_family = Some(family.clone());
                }
                t.font_weight = Some(if kind == "heading" { 700 } else { 400 });
                t.fill = Some(col);
                if let Some(tok) = col_tok {
                    t.token_bindings.insert("fill".into(), tok);
                }
                ops.push(Operation::CreateNode { node: t });
                y += h + spec.gap;
            }
            "button" => {
                let h = el.height.unwrap_or(48.0).max(40.0);
                let (bg, bg_tok) = resolve_color(el.fill.as_deref(), "#565BFF");
                let mut btn = Node::new_frame(
                    el.name
                        .clone()
                        .unwrap_or_else(|| format!("Botão {}", i + 1)),
                    spec.padding,
                    y,
                    content_w,
                    h,
                );
                btn.parent_id = Some(frame_id.clone());
                btn.page_id = Some(page_id.clone());
                btn.fill = Some(bg);
                btn.radius = Some(10.0);
                btn.semantic_tag = Some("button".into());
                btn.component_main = el.component;
                btn.layout = Some(LayoutMode::Horizontal);
                btn.padding = Some(12.0);
                if let Some(tok) = bg_tok {
                    btn.token_bindings.insert("fill".into(), tok);
                }
                let btn_id = btn.id.clone();
                ops.push(Operation::CreateNode { node: btn });

                let mut label = Node::new_text(
                    "Rótulo",
                    12.0,
                    12.0,
                    (content_w - 24.0).max(20.0),
                    (h - 24.0).max(18.0),
                    el.text.clone().unwrap_or_else(|| "Continuar".into()),
                );
                label.parent_id = Some(btn_id);
                label.page_id = Some(page_id.clone());
                label.fill = Some(el.color.clone().unwrap_or_else(|| "#FFFFFF".into()));
                label.font_weight = Some(600);
                ops.push(Operation::CreateNode { node: label });
                y += h + spec.gap;
            }
            "input" => {
                let h = el.height.unwrap_or(46.0);
                let mut inp = Node::new_frame(
                    el.name
                        .clone()
                        .unwrap_or_else(|| format!("Campo {}", i + 1)),
                    spec.padding,
                    y,
                    content_w,
                    h,
                );
                inp.parent_id = Some(frame_id.clone());
                inp.page_id = Some(page_id.clone());
                inp.fill = Some(el.fill.clone().unwrap_or_else(|| "#F8FAFC".into()));
                inp.stroke = Some("#CBD5E1".into());
                inp.stroke_width = Some(1.0);
                inp.radius = Some(8.0);
                inp.component_main = el.component;
                inp.layout = Some(LayoutMode::Horizontal);
                inp.padding = Some(12.0);
                let inp_id = inp.id.clone();
                ops.push(Operation::CreateNode { node: inp });

                let mut ph = Node::new_text(
                    "Placeholder",
                    12.0,
                    12.0,
                    (content_w - 24.0).max(20.0),
                    22.0,
                    el.text.clone().unwrap_or_else(|| "Digite aqui".into()),
                );
                ph.parent_id = Some(inp_id);
                ph.page_id = Some(page_id.clone());
                ph.fill = Some("#64748B".into());
                ph.font_size = Some(14.0);
                ops.push(Operation::CreateNode { node: ph });
                y += h + spec.gap;
            }
            "card" => {
                let h = el.height.unwrap_or(96.0);
                let mut card = Node::new_frame(
                    el.name
                        .clone()
                        .unwrap_or_else(|| format!("Cartão {}", i + 1)),
                    spec.padding,
                    y,
                    content_w,
                    h,
                );
                card.parent_id = Some(frame_id.clone());
                card.page_id = Some(page_id.clone());
                card.fill = Some(el.fill.clone().unwrap_or_else(|| "#F8FAFC".into()));
                card.stroke = Some("#E2E8F0".into());
                card.stroke_width = Some(1.0);
                card.radius = Some(12.0);
                card.component_main = el.component;
                card.layout = Some(LayoutMode::Vertical);
                card.padding = Some(16.0);
                card.gap = Some(6.0);
                let card_id = card.id.clone();
                ops.push(Operation::CreateNode { node: card });

                let raw = el.text.clone().unwrap_or_default();
                let mut lines = raw.splitn(2, '\n');
                if let Some(title) = lines.next() {
                    if !title.is_empty() {
                        let mut tn = Node::new_text(
                            "Título do Cartão",
                            16.0,
                            16.0,
                            (content_w - 32.0).max(20.0),
                            22.0,
                            title,
                        );
                        tn.parent_id = Some(card_id.clone());
                        tn.page_id = Some(page_id.clone());
                        tn.font_weight = Some(600);
                        ops.push(Operation::CreateNode { node: tn });
                    }
                }
                if let Some(body) = lines.next() {
                    let mut bn = Node::new_text(
                        "Corpo do Cartão",
                        16.0,
                        44.0,
                        (content_w - 32.0).max(20.0),
                        24.0,
                        body,
                    );
                    bn.parent_id = Some(card_id);
                    bn.page_id = Some(page_id.clone());
                    bn.font_size = Some(13.0);
                    bn.fill = Some("#475569".into());
                    ops.push(Operation::CreateNode { node: bn });
                }
                y += h + spec.gap;
            }
            "divider" => {
                let mut div = Node::new_rect("Divisor", spec.padding, y, content_w, 1.0);
                div.parent_id = Some(frame_id.clone());
                div.page_id = Some(page_id.clone());
                div.fill = Some("#E2E8F0".into());
                div.radius = Some(0.0);
                ops.push(Operation::CreateNode { node: div });
                y += 1.0 + spec.gap;
            }
            "spacer" => {
                y += el.height.unwrap_or(24.0) + spec.gap;
            }
            _ => {
                let h = el.height.unwrap_or(120.0);
                let mut r = Node::new_rect(
                    el.name
                        .clone()
                        .unwrap_or_else(|| format!("Bloco {}", i + 1)),
                    spec.padding,
                    y,
                    content_w,
                    h,
                );
                r.parent_id = Some(frame_id.clone());
                r.page_id = Some(page_id.clone());
                r.fill = Some(el.fill.clone().unwrap_or_else(|| "#E2E8F0".into()));
                ops.push(Operation::CreateNode { node: r });
                y += h + spec.gap;
            }
        }
    }

    Ok((frame_id, ops))
}
// Keep instance identities and local overrides. Reject structural differences atomically.
fn switch_variant(doc: &mut Document, root: &str, target: &str) -> CoreResult<()> {
    let error = || CoreError::bad_request("Escolha uma variante da mesma família e estrutura");
    let main = doc
        .node(root)
        .and_then(|n| n.component_id.as_deref())
        .and_then(|id| doc.node(id))
        .ok_or_else(error)?;
    let set = main.component_set_id.as_deref().ok_or_else(error)?;
    let variant = doc
        .node(target)
        .filter(|n| n.component_main == Some(true) && n.component_set_id.as_deref() == Some(set))
        .ok_or_else(error)?;
    let mut queue = vec![(doc.node(root).unwrap(), variant)];
    let mut updates = vec![];
    while let Some((instance, src)) = queue.pop() {
        if instance.node_type != src.node_type || instance.locked {
            return Err(error());
        }
        let old = serde_json::to_value(instance)?;
        let mut value = serde_json::to_value(src)?;
        for k in instance
            .instance_overrides
            .iter()
            .map(String::as_str)
            .chain(["id", "pageId", "parentId", "instanceOverrides"])
        {
            if matches!(
                k,
                "sourceId"
                    | "type"
                    | "componentMain"
                    | "variant"
                    | "componentSetId"
                    | "componentId"
            ) {
                continue;
            }
            if let Some(v) = old.get(k) {
                value[k] = v.clone()
            } else {
                value.as_object_mut().unwrap().remove(k);
            }
        }
        let mut n: Node = serde_json::from_value(value)?;
        n.source_id = Some(src.id.clone());
        n.component_main = None;
        n.component_id = None;
        if instance.id == root {
            n.x = instance.x;
            n.y = instance.y;
            n.component_id = Some(src.id.clone());
        }
        updates.push(n);
        let left = doc.children_of(&instance.id);
        let right = doc.children_of(&src.id);
        if left.len() != right.len() {
            return Err(error());
        }
        queue.extend(left.into_iter().zip(right));
    }
    for n in updates {
        let id = n.id.clone();
        *doc.node_mut(&id).unwrap() = n
    }
    Ok(())
}
