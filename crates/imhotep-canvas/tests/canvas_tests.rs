use std::collections::HashSet;
use std::sync::Arc;

use imhotep_canvas::interaction::{compute_smart_snap, hit_test_handle, hit_test_node, ResizeHandle};
use imhotep_canvas::scene::{build_vello_scene, OverlayState};
use imhotep_canvas::{Camera, CanvasProps, CanvasTool, StudioMode};
use imhotep_core::{avatar_presets, mascot_node, Document};
use imhotep_layout::compute_layout;

#[test]
fn camera_snap_hittest_and_vello_scene_generation() {
    let doc = Arc::new(Document::sample_studio());
    let layout = Arc::new(compute_layout(&doc));

    // Camera zoom around screen point keeps world point invariant
    let mut cam = Camera::default();
    let (wx_before, wy_before) = cam.screen_to_world(320.0, 240.0);
    cam.zoom_around(320.0, 240.0, 1.5);
    let (wx_after, wy_after) = cam.screen_to_world(320.0, 240.0);
    assert!((wx_before - wx_after).abs() < 1e-6);
    assert!((wy_before - wy_after).abs() < 1e-6);

    // Hit test login button
    let btn_rect = layout.get("node-btn").unwrap();
    let hit = hit_test_node(&doc, &layout, "page-1", btn_rect.center_x(), btn_rect.center_y(), true);
    assert!(hit.is_some());

    // Resize handle hit test
    let h = hit_test_handle(*btn_rect, btn_rect.right(), btn_rect.bottom(), 1.0);
    assert_eq!(h, Some(ResizeHandle::BottomRight));

    // Smart snap aligns to sibling edge
    let moving = HashSet::from(["node-badge".to_string()]);
    let mut cand = *layout.get("node-badge").unwrap();
    cand.x += 2.0; // within snap threshold of aligned siblings
    let (dx, _dy, guides) = compute_smart_snap(&moving, cand, &layout, true, 1.0);
    assert!((dx + 2.0).abs() < 0.5);
    assert!(!guides.is_empty());

    // Vello scene builds cleanly for all 4 studio modes
    for mode in [
        StudioMode::Design,
        StudioMode::Prototype,
        StudioMode::Dev,
        StudioMode::Motion,
    ] {
        let props = CanvasProps {
        preview: None,
            agents: vec![("Kendrick".into(), 120., 80.)],
            document: Arc::clone(&doc),
            layout: Arc::clone(&layout),
            active_page: "page-1".into(),
            selected: HashSet::from(["node-btn".into()]),
            hovered: Some("node-input".into()),
            tool: CanvasTool::Select,
            mode,
            camera: cam,
            show_grid: true,
            show_rulers: true,
            snap_to_grid: true,
            dark_canvas: true,
            inline_editing: None,
            vector_editing: None,
            animation_time_ms: if mode == StudioMode::Motion { 250.0 } else { 0.0 },
        agent_state: Default::default(),
        agent_elapsed_ms: 0.,
            alt_pressed: mode == StudioMode::Dev,
        };
        let scene = build_vello_scene(&props, &OverlayState::default(), 1280.0, 800.0, 1.0);
        assert!(!scene.encoding().is_empty());
    }
}

#[test]
fn vello_scene_draws_avatar_nodes() {
    let mut doc = Document::blank("Canvas mascote");
    let def = avatar_presets()[0].clone();
    let mut node = mascot_node(&def, 40.0, 40.0, 160.0, Some("page-1".into()), None);
    node.id = "mascot-canvas".into();
    doc.nodes.push(node);
    let layout = Arc::new(compute_layout(&doc));
    let props = CanvasProps {
        preview: None,
        agents: Vec::new(),
        document: Arc::new(doc),
        layout,
        active_page: "page-1".into(),
        selected: HashSet::from(["mascot-canvas".into()]),
        hovered: None,
        tool: CanvasTool::Select,
        mode: StudioMode::Design,
        camera: Camera::default(),
        show_grid: false,
        show_rulers: false,
        snap_to_grid: false,
        dark_canvas: false,
        inline_editing: None,
        vector_editing: None,
        animation_time_ms: 0.0,
        agent_state: Default::default(),
        agent_elapsed_ms: 0.,
        alt_pressed: false,
    };
    let scene = build_vello_scene(&props, &OverlayState::default(), 800.0, 600.0, 1.0);
    assert!(!scene.encoding().is_empty());
}
