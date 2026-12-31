use imhotep_core::collab::CollabDoc;
use imhotep_core::geometry::BooleanKind;
use imhotep_core::motion::evaluate_animation;
use imhotep_core::prototype::PrototypeSession;
use imhotep_core::vector::{parse_svg_path, path_to_contours};
use imhotep_core::*;
use serde_json::{json, Map};

#[test]
fn sample_document_validates_and_lints_cleanly() {
    let doc = validate_document(Document::sample_studio()).expect("sample studio valid");
    let report = lint_design(&doc);
    assert!(
        report.ok,
        "expected zero WCAG errors, got {:?}",
        report.issues
    );
    let summary = describe_document(&doc);
    assert_eq!(summary.frames.len(), 2);
}

#[test]
fn constraints_resize_and_component_propagation() {
    let mut doc = Document::blank("Constraints");
    let frame_id = doc.nodes[0].id.clone();

    let mut child = Node::new_rect("Pinned Right", 860.0, 20.0, 80.0, 40.0);
    child.id = "child-1".into();
    child.parent_id = Some(frame_id.clone());
    child.page_id = Some("page-1".into());
    child.constraints = Some(Constraints {
        horizontal: HorizontalConstraint::Right,
        vertical: VerticalConstraint::Stretch,
    });
    doc = apply_operations(&doc, &[Operation::CreateNode { node: child }]).unwrap();

    let mut changes = Map::new();
    changes.insert("width".into(), json!(1060.0));
    changes.insert("height".into(), json!(740.0));
    doc = apply_operations(
        &doc,
        &[Operation::UpdateNode {
            id: frame_id.clone(),
            changes,
        }],
    )
    .unwrap();

    let c = doc.node("child-1").unwrap();
    assert!((c.x - 960.0).abs() < 1e-4);
    assert!((c.height - 140.0).abs() < 1e-4);

    // Component creation + instantiation + override preservation
    let mut comp = Node::new_frame("CardComp", 0.0, 0.0, 200.0, 100.0);
    comp.id = "comp-1".into();
    comp.fill = Some("#112233".into());
    doc = apply_operations(
        &doc,
        &[
            Operation::CreateNode { node: comp },
            Operation::CreateComponent {
                id: "comp-1".into(),
            },
            Operation::InstantiateComponent {
                component_id: "comp-1".into(),
                id: "inst-1".into(),
                x: 300.0,
                y: 0.0,
                parent_id: None,
                page_id: None,
            },
        ],
    )
    .unwrap();

    let mut main_edit = Map::new();
    main_edit.insert("fill".into(), json!("#445566"));
    doc = apply_operations(
        &doc,
        &[Operation::UpdateNode {
            id: "comp-1".into(),
            changes: main_edit,
        }],
    )
    .unwrap();
    assert_eq!(doc.node("inst-1").unwrap().fill.as_deref(), Some("#445566"));

    // Override fill on instance, then edit main again — override must stick
    let mut ov = Map::new();
    ov.insert("fill".into(), json!("#FF0000"));
    doc = apply_operations(
        &doc,
        &[Operation::UpdateNode {
            id: "inst-1".into(),
            changes: ov,
        }],
    )
    .unwrap();

    let mut main_edit2 = Map::new();
    main_edit2.insert("fill".into(), json!("#00FF00"));
    doc = apply_operations(
        &doc,
        &[Operation::UpdateNode {
            id: "comp-1".into(),
            changes: main_edit2,
        }],
    )
    .unwrap();
    assert_eq!(doc.node("inst-1").unwrap().fill.as_deref(), Some("#FF0000"));
}

#[test]
fn boolean_operations_and_bezier_subdivision() {
    let mut doc = Document::blank("Geo");
    let mut a = Node::new_rect("A", 10.0, 10.0, 100.0, 100.0);
    a.id = "rect-a".into();
    a.radius = Some(0.0);
    let mut b = Node::new_rect("B", 60.0, 10.0, 100.0, 100.0);
    b.id = "rect-b".into();
    b.radius = Some(0.0);

    doc = apply_operations(
        &doc,
        &[
            Operation::CreateNode { node: a },
            Operation::CreateNode { node: b },
            Operation::Boolean {
                ids: vec!["rect-a".into(), "rect-b".into()],
                operation: BooleanKind::Union,
                id: Some("union-1".into()),
                keep_originals: false,
            },
        ],
    )
    .unwrap();

    let u = doc.node("union-1").unwrap();
    assert_eq!(u.node_type, NodeType::Path);
    assert!((u.width - 150.0).abs() < 1.0);
    assert!((u.height - 100.0).abs() < 1.0);

    let restored = serde_json::from_slice(&serde_json::to_vec(&doc).unwrap()).unwrap();
    let edited = apply_operations(
        &restored,
        &[Operation::EditBoolean {
            id: u.id.clone(),
            operation: Some(BooleanKind::Intersect),
        }],
    )
    .unwrap();
    assert!((edited.node(&u.id).unwrap().width - 50.).abs() < 1.);
    let split = apply_operations(
        &edited,
        &[serde_json::from_str(r#"{"type":"edit_boolean","id":"union-1"}"#).unwrap()],
    )
    .unwrap();
    assert!(split.node(&u.id).is_none());
    assert_eq!(split.node("rect-b").unwrap().x, 60.);
    assert_eq!(split.node("rect-a").unwrap().width, 100.);
    let mut moved = doc.clone();
    let composed = moved.node_mut("union-1").unwrap();
    composed.rotation = Some(90.);
    composed.width *= 2.;
    composed.height *= 2.;
    let separated = apply_operations(
        &moved,
        &[Operation::EditBoolean {
            id: "union-1".into(),
            operation: None,
        }],
    )
    .unwrap();
    let a = separated.node("rect-a").unwrap();
    let b = separated.node("rect-b").unwrap();
    assert!((b.x - a.x).abs() < 1e-6);
    assert!((b.y - a.y - 100.).abs() < 1e-6);
    assert_eq!(a.width, 200.);
    assert_eq!(b.rotation, Some(90.));
    let bez = parse_svg_path("M 0 0 C 20 0 80 100 100 100").unwrap();
    let mut contours = path_to_contours(&bez);
    assert_eq!(contours.len(), 1);
    assert_eq!(contours[0].anchors.len(), 2);
    contours[0].subdivide_segment(0, 0.5).unwrap();
    assert_eq!(contours[0].anchors.len(), 3);
}

#[test]
fn prototype_motion_and_crdt_sync() {
    let doc = Document::sample_studio();
    let mut proto = PrototypeSession::start(&doc, None);
    assert_eq!(proto.active_frame_id.as_deref(), Some("frame-login"));
    assert!(proto.dispatch(&doc, "node-btn", TriggerType::Click));
    assert_eq!(proto.active_frame_id.as_deref(), Some("frame-dashboard"));

    let anim_vals = evaluate_animation(&doc.animations[0], 300.0);
    assert!(anim_vals.opacity.unwrap() > 0.5);

    // CRDT merge between two independent peers
    let peer_a = CollabDoc::from_document(&doc).unwrap();
    let peer_b = CollabDoc::new();
    peer_b
        .apply_update(&peer_a.encode_state_as_update())
        .unwrap();

    let mut extra = Node::new_ellipse("Synced Circle", 20.0, 20.0, 40.0, 40.0);
    extra.id = "crdt-circle".into();
    extra.page_id = Some("page-1".into());
    peer_b.upsert_node(&extra).unwrap();
    peer_a
        .apply_update(&peer_b.encode_state_as_update())
        .unwrap();

    let merged = peer_a.to_document(&doc).unwrap();
    assert!(merged.node("crdt-circle").is_some());
}

#[test]
fn joined_curves_keep_tangents() {
    use imhotep_core::vector::{move_junction, parse_svg_path, path_to_contours};
    let mut paths =
        path_to_contours(&parse_svg_path("M0 0 C2 3 8 9 10 10 M0 0 L10 20 M0 0 L20 10").unwrap());
    move_junction(&mut paths, (0., 0.), (3., 5.));
    assert_eq!(paths.len(), 3);
    for p in &paths {
        assert_eq!((p.anchors[0].x, p.anchors[0].y), (3., 5.));
    }
    assert_eq!(paths[0].anchors[0].handle_out, Some((5., 8.)));
    assert_eq!(paths[0].anchors[1].handle_in, Some((8., 9.)));
}

#[test]
fn angular_gradient_is_clockwise_and_handles_invalid_color() {
    use imhotep_core::Paint;
    let p: Paint = serde_json::from_str(r##"{"type":"angularGradient","stops":[{"offset":0,"color":"#000"},{"offset":1,"color":"#fff"}]}"##).unwrap();
    let pixels = p.texture_pixels(256., 256.).unwrap();
    let side = 256;
    let red = |x: usize, y: usize| pixels[(y * side + x) * 4];
    assert!(red(side / 2, 0) < 4);
    assert!(red(side - 1, side / 2).abs_diff(64) < 3);
    assert!(red(side / 2, side - 1).abs_diff(128) < 3);
    assert!(red(0, side / 2).abs_diff(191) < 3);
    assert!(imhotep_core::parse_hex_color("#éa").is_none());
}
