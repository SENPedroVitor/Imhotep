use std::collections::BTreeMap;

use serde_json::Value;

use crate::model::{ActionType, Document, NodeType, TriggerType};

/// Stateful native Prototype runner (supports flows, navigation history, overlays, variables, conditions, variant switching).
#[derive(Debug, Clone)]
pub struct PrototypeSession {
    pub active_frame_id: Option<String>,
    pub history: Vec<String>,
    pub overlay_frame_id: Option<String>,
    pub variables: BTreeMap<String, Value>,
    pub variant_overrides: BTreeMap<String, String>,
    pub triggered_animations: Vec<String>,
}

impl PrototypeSession {
    pub fn start(doc: &Document, start_frame: Option<&str>) -> Self {
        let initial = start_frame
            .map(String::from)
            .or_else(|| doc.flows.first().map(|f| f.start_frame_id.clone()))
            .or_else(|| {
                doc.nodes
                    .iter()
                    .find(|n| n.node_type == NodeType::Frame && n.parent_id.is_none())
                    .map(|n| n.id.clone())
            });
        Self {
            active_frame_id: initial,
            history: Vec::new(),
            overlay_frame_id: None,
            variables: doc.prototype_variables.clone(),
            variant_overrides: BTreeMap::new(),
            triggered_animations: Vec::new(),
        }
    }

    pub fn dispatch(&mut self, doc: &Document, source_node_id: &str, trigger: TriggerType) -> bool {
        let mut matched = false;
        for inter in &doc.interactions {
            if inter.source_id != source_node_id || inter.trigger != trigger {
                continue;
            }
            if let Some(cond) = &inter.condition {
                if self.variables.get(&cond.variable) != Some(&cond.equals) {
                    continue;
                }
            }
            matched = true;
            match inter.action {
                ActionType::Navigate => {
                    if let Some(target) = &inter.target_id {
                        if let Some(cur) = self.active_frame_id.take() {
                            self.history.push(cur);
                        }
                        self.active_frame_id = Some(target.clone());
                        self.overlay_frame_id = None;
                    }
                }
                ActionType::Overlay => {
                    self.overlay_frame_id = inter.target_id.clone();
                }
                ActionType::Back => {
                    if let Some(prev) = self.history.pop() {
                        self.active_frame_id = Some(prev);
                        self.overlay_frame_id = None;
                    }
                }
                ActionType::CloseOverlay => {
                    self.overlay_frame_id = None;
                }
                ActionType::Animate => {
                    if let Some(aid) = &inter.animation_id {
                        self.triggered_animations.push(aid.clone());
                    }
                }
                ActionType::SetVariable => {
                    if let Some(assign) = &inter.set_variable {
                        self.variables
                            .insert(assign.variable.clone(), assign.value.clone());
                    }
                }
                ActionType::ChangeVariant => {
                    if let (Some(target), Some(var)) = (&inter.target_id, &inter.target_variant) {
                        self.variant_overrides.insert(target.clone(), var.clone());
                    }
                }
                ActionType::ScrollTo => {}
            }
        }
        matched
    }

    pub fn dispatch_key(&mut self, doc: &Document, key: &str) -> bool {
        let Some(active) = self.active_frame_id.clone() else {
            return false;
        };
        let mut matched = false;
        for inter in &doc.interactions {
            if inter.trigger == TriggerType::Key
                && inter.key.as_deref() == Some(key)
                && (inter.source_id == active
                    || doc
                        .node(&inter.source_id)
                        .is_some_and(|n| is_descendant(doc, &n.id, &active)))
            {
                let src = inter.source_id.clone();
                if self.dispatch(doc, &src, TriggerType::Key) {
                    matched = true;
                    break;
                }
            }
        }
        matched
    }
}

fn is_descendant(doc: &Document, node_id: &str, ancestor_id: &str) -> bool {
    let mut cur = doc.node(node_id).and_then(|n| n.parent_id.as_deref());
    while let Some(pid) = cur {
        if pid == ancestor_id {
            return true;
        }
        cur = doc.node(pid).and_then(|n| n.parent_id.as_deref());
    }
    false
}
