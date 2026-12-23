use yrs::updates::decoder::Decode;
use yrs::{Doc, Map, ReadTxn, StateVector, Transact, Update};

use crate::model::{Document, Node};
use crate::{CoreError, CoreResult};

/// CRDT-backed collaborative document session powered by `yrs` (Yjs),
/// enabling conflict-free merging between multiple users and AI agents.
pub struct CollabDoc {
    ydoc: Doc,
}

impl Default for CollabDoc {
    fn default() -> Self {
        Self::new()
    }
}

impl CollabDoc {
    pub fn new() -> Self {
        Self { ydoc: Doc::new() }
    }

    pub fn from_document(doc: &Document) -> CoreResult<Self> {
        let collab = Self::new();
        collab.write_document(doc)?;
        Ok(collab)
    }

    pub fn write_document(&self, doc: &Document) -> CoreResult<()> {
        let meta = self.ydoc.get_or_insert_map("meta");
        let nodes = self.ydoc.get_or_insert_map("nodes");
        let mut txn = self.ydoc.transact_mut();
        meta.insert(&mut txn, "name", doc.name.clone());
        meta.insert(
            &mut txn,
            "pages",
            serde_json::to_string(&doc.pages)?,
        );
        meta.insert(
            &mut txn,
            "tokens",
            serde_json::to_string(&doc.tokens)?,
        );
        meta.insert(
            &mut txn,
            "order",
            serde_json::to_string(
                &doc.nodes.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(),
            )?,
        );

        let existing_keys: Vec<String> = nodes.keys(&txn).map(String::from).collect();
        let current_ids: std::collections::HashSet<&str> =
            doc.nodes.iter().map(|n| n.id.as_str()).collect();
        for key in existing_keys {
            if !current_ids.contains(key.as_str()) {
                nodes.remove(&mut txn, &key);
            }
        }
        for node in &doc.nodes {
            nodes.insert(&mut txn, node.id.clone(), serde_json::to_string(node)?);
        }
        Ok(())
    }

    pub fn upsert_node(&self, node: &Node) -> CoreResult<()> {
        let nodes = self.ydoc.get_or_insert_map("nodes");
        let mut txn = self.ydoc.transact_mut();
        nodes.insert(&mut txn, node.id.clone(), serde_json::to_string(node)?);
        Ok(())
    }

    pub fn encode_state_as_update(&self) -> Vec<u8> {
        let txn = self.ydoc.transact();
        txn.encode_state_as_update_v1(&StateVector::default())
    }

    pub fn apply_update(&self, bytes: &[u8]) -> CoreResult<()> {
        let update = Update::decode_v1(bytes)
            .map_err(|e| CoreError::bad_request(format!("Update CRDT inválido: {e}")))?;
        let mut txn = self.ydoc.transact_mut();
        txn.apply_update(update)
            .map_err(|e| CoreError::bad_request(format!("Falha ao aplicar CRDT: {e}")))?;
        Ok(())
    }

    pub fn to_document(&self, fallback: &Document) -> CoreResult<Document> {
        let meta = self.ydoc.get_or_insert_map("meta");
        let nodes_map = self.ydoc.get_or_insert_map("nodes");
        let txn = self.ydoc.transact();

        let mut doc = fallback.clone();
        if let Some(yrs::Out::Any(yrs::Any::String(name))) = meta.get(&txn, "name") {
            doc.name = name.to_string();
        }
        if let Some(yrs::Out::Any(yrs::Any::String(pages_json))) = meta.get(&txn, "pages") {
            doc.pages = serde_json::from_str(&pages_json)?;
        }
        if let Some(yrs::Out::Any(yrs::Any::String(tokens_json))) = meta.get(&txn, "tokens") {
            doc.tokens = serde_json::from_str(&tokens_json)?;
        }

        let order: Vec<String> = match meta.get(&txn, "order") {
            Some(yrs::Out::Any(yrs::Any::String(s))) => serde_json::from_str(&s).unwrap_or_default(),
            _ => Vec::new(),
        };

        let mut parsed = std::collections::HashMap::new();
        for (k, v) in nodes_map.iter(&txn) {
            if let yrs::Out::Any(yrs::Any::String(json)) = v {
                if let Ok(node) = serde_json::from_str::<Node>(&json) {
                    parsed.insert(k.to_string(), node);
                }
            }
        }

        let mut out_nodes = Vec::with_capacity(parsed.len());
        for id in order {
            if let Some(n) = parsed.remove(&id) {
                out_nodes.push(n);
            }
        }
        let mut remaining: Vec<Node> = parsed.into_values().collect();
        remaining.sort_by(|a, b| a.id.cmp(&b.id));
        out_nodes.extend(remaining);
        doc.nodes = out_nodes;
        Ok(doc)
    }
}
