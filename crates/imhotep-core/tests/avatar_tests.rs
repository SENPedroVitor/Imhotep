use imhotep_core::{
    apply_operations, avatar_presets, export_avatar_json, mascot_node, render_avatar_svg,
    validate_avatar_json, validate_document, AvatarProps, AvatarState, Document, Node, Operation,
};
use serde_json::json;

#[test]
fn open_bot_avatar_contract_accepts_presets_and_rejects_unknown_fields() {
    for preset in avatar_presets() {
        let json = export_avatar_json(&preset);
        let parsed = validate_avatar_json(&json).expect("preset validates");
        assert_eq!(parsed.id, preset.id);
        assert_eq!(parsed.version, 1);
    }

    let bad = json!({
        "version": 1,
        "id": "box",
        "name": "Box",
        "body": { "path": "M20 20 H80 V80 H20 Z" },
        "eyes": { "x": 50, "y": 46, "spacing": 15, "scale": 1 },
        "color": "#ff6a1a"
    });
    let err = imhotep_core::validate_avatar(&bad).unwrap_err();
    assert!(err.iter().any(|e| e.contains("unknown field")));

    let outside = r#"{
        "version": 1,
        "id": "box",
        "name": "Box",
        "body": { "path": "M20 20 H80 V80 H20 Z" },
        "eyes": { "x": 8, "y": 8, "spacing": 15, "scale": 1 }
    }"#;
    assert!(validate_avatar_json(outside).is_err());
}

#[test]
fn avatar_node_roundtrips_through_document_validation() {
    let mut doc = Document::blank("Mascotes");
    let def = avatar_presets().into_iter().find(|p| p.id == "egg").unwrap();
    let mut node = mascot_node(&def, 40.0, 40.0, 160.0, Some("page-1".into()), None);
    node.id = "mascot-egg".into();
    doc = apply_operations(&doc, &[Operation::CreateNode { node }]).unwrap();
    let valid = validate_document(doc.clone()).unwrap();
    let stored = valid.node("mascot-egg").unwrap();
    assert_eq!(stored.node_type, imhotep_core::NodeType::Avatar);
    let props = stored.avatar.as_ref().unwrap();
    let svg = render_avatar_svg(&stored.name, props, Some(128.0)).unwrap();
    assert!(svg.contains("<svg"));
    assert!(svg.contains("matrix("));
    assert!(props.state == AvatarState::Idle);

    let encoded = serde_json::to_string(&valid).unwrap();
    let decoded: Document = serde_json::from_str(&encoded).unwrap();
    assert!(decoded.node("mascot-egg").unwrap().avatar.is_some());

    // Older documents without avatar nodes still deserialize.
    let legacy = Document::blank("Legado");
    let legacy_json = serde_json::to_value(&legacy).unwrap();
    assert!(legacy_json["nodes"][0].get("avatar").is_none());
    validate_document(legacy).unwrap();
}

#[test]
fn avatar_props_reject_out_of_range_runtime_fields() {
    let def = avatar_presets()[0].clone();
    let mut props = AvatarProps::from_definition(&def);
    props.depth = 20.0;
    let mut node = Node::new_avatar("Box", 0.0, 0.0, 120.0, 120.0, props);
    node.id = "bad-depth".into();
    let mut doc = Document::blank("Depth");
    doc.nodes.push(node);
    assert!(validate_document(doc).is_err());
}
