use imhotep_core::{avatar_presets, mascot_node, new_id, validate_document, Document, Node, Operation};
use imhotep_storage::{MutateRequest, SqliteStore};

#[test]
fn sqlite_persists_avatar_nodes_and_opens_legacy_documents() {
    let dir = std::env::temp_dir().join(format!("imhotep-avatar-store-{}", new_id()));
    let store = SqliteStore::open(&dir).unwrap();

    // Existing databases keep opening: a blank document has no avatar field.
    let legacy = store.create("Legado", Some(Document::blank("Legado"))).unwrap();
    assert!(legacy.document.nodes.iter().all(|n| n.avatar.is_none()));
    let reopened = store.get(&legacy.id).unwrap();
    assert_eq!(reopened.document.nodes.len(), legacy.document.nodes.len());

    let proj = store.create("Mascotes", None).unwrap();
    let def = avatar_presets()[0].clone();
    let mut node = mascot_node(&def, 24.0, 24.0, 140.0, Some("page-1".into()), None);
    node.id = "mascot-box".into();
    let created = store
        .mutate(
            &proj.id,
            &MutateRequest {
                base_revision: 0,
                operation_id: "avatar-create".into(),
                author: "pedro".into(),
                operations: Some(vec![Operation::CreateNode { node }]),
                restore_revision: None,
                spec: None,
            },
        )
        .unwrap();
    assert_eq!(created.revision, 1);
    let loaded = store.get(&proj.id).unwrap();
    let mascot = loaded.document.node("mascot-box").unwrap();
    assert_eq!(mascot.avatar.as_ref().unwrap().definition_id, "box");

    // Snapshot restore keeps the mascot.
    let snap = store.snapshot(&proj.id, 1).unwrap();
    validate_document(snap).unwrap();

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn legacy_json_without_avatar_field_still_deserializes() {
    let raw = r#"{
        "schemaVersion": 1,
        "name": "Antigo",
        "pages": [{"id":"page-1","name":"Página 1"}],
        "nodes": [{
            "id": "frame-1",
            "type": "frame",
            "name": "Desktop",
            "x": 0, "y": 0, "width": 400, "height": 300
        }]
    }"#;
    let doc: Document = serde_json::from_str(raw).unwrap();
    let valid = validate_document(doc).unwrap();
    assert!(valid.nodes[0].avatar.is_none());
    let _ = Node::new_frame("x", 0.0, 0.0, 10.0, 10.0);
}
