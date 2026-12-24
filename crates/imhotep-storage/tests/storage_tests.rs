use imhotep_core::{new_id, Document, Node, Operation};
use imhotep_storage::{
    decode_imhotep, encode_imhotep, import_figma_json, import_pen_json, import_svg, MutateRequest,
    SqliteStore,
};
use serde_json::json;

#[test]
fn sqlite_store_transactions_idempotency_and_backup() {
    let dir = std::env::temp_dir().join(format!("imhotep-store-{}", new_id()));
    let store = SqliteStore::open(&dir).unwrap();
    let proj = store.create("Teste Nativo", None).unwrap();
    assert_eq!(proj.revision, 0);

    let mut rect = Node::new_rect("Hero", 20.0, 20.0, 200.0, 100.0);
    rect.id = "hero-rect".into();
    let req = MutateRequest {
        base_revision: 0,
        operation_id: "op-1".into(),
        author: "pedro".into(),
        operations: Some(vec![Operation::CreateNode { node: rect }]),
        restore_revision: None,
        spec: None,
    };

    let r1 = store.mutate(&proj.id, &req).unwrap();
    assert!(store.save_checked(&proj.id, &proj.document, "studio", "edição atrasada", 0).is_err());
    assert_eq!(store.get(&proj.id).unwrap().revision, 1);
    assert_eq!(r1.revision, 1);
    assert!(!r1.replayed);

    // Same operationId + same content is idempotent
    let r2 = store.mutate(&proj.id, &req).unwrap();
    assert_eq!(r2.revision, 1);
    assert!(r2.replayed);

    // Stale baseRevision conflicts
    let stale = MutateRequest {
        base_revision: 0,
        operation_id: "op-2".into(),
        author: "pedro".into(),
        operations: Some(vec![Operation::RenameProject {
            name: "Outro".into(),
        }]),
        restore_revision: None,
        spec: None,
    };
    assert!(store.mutate(&proj.id, &stale).is_err());

    // Backup & integrity verification
    let bak = dir.join("backup.sqlite");
    store.backup_to(&bak).unwrap();
    assert!(bak.exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn imhotep_format_and_importers() {
    let doc = Document::sample_studio();
    let encoded = encode_imhotep(&doc).unwrap();
    let decoded = decode_imhotep(&encoded).unwrap();
    assert_eq!(decoded.name, doc.name);
    assert_eq!(decoded.nodes.len(), doc.nodes.len());

    let svg = r##"<svg viewBox="0 0 200 100"><rect x="10" y="10" width="80" height="40" fill="#565BFF" rx="8"/><circle cx="150" cy="50" r="20" fill="#EC4899"/><text x="10" y="80" font-size="16">Ola</text></svg>"##;
    let svg_doc = import_svg("Icone", svg).unwrap();
    assert!(svg_doc.nodes.len() >= 4);

    let figma = json!({
        "name": "Demo Fig",
        "document": {
            "children": [{
                "name": "Page 1",
                "children": [{
                    "type": "FRAME",
                    "name": "Card",
                    "absoluteBoundingBox": { "x": 0, "y": 0, "width": 320, "height": 200 },
                    "fills": [{ "type": "SOLID", "color": { "r": 1.0, "g": 1.0, "b": 1.0, "a": 1.0 } }],
                    "children": [{
                        "type": "TEXT",
                        "name": "Title",
                        "characters": "Hello Figma",
                        "absoluteBoundingBox": { "x": 16, "y": 16, "width": 180, "height": 24 }
                    }]
                }]
            }]
        }
    });
    let fig_doc = import_figma_json(&figma.to_string()).unwrap();
    assert_eq!(fig_doc.nodes.len(), 2);

    let pen = json!({
        "children": [{
            "type": "frame",
            "name": "Pen Frame",
            "x": 0, "y": 0, "width": 400, "height": 300,
            "fill": "#FFFFFF"
        }]
    });
    let pen_doc = import_pen_json("Pen", &pen.to_string()).unwrap();
    assert_eq!(pen_doc.nodes.len(), 1);
}
