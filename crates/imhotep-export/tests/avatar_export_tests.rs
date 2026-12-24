use imhotep_core::{
    avatar_presets, mascot_node, render_avatar_svg, AvatarMood, AvatarProps, AvatarState, Document,
};
use imhotep_export::{render_png_scaled, render_svg};

fn doc_with_mascot(state: AvatarState, mood: AvatarMood) -> Document {
    let mut doc = Document::blank("Mascote");
    let def = avatar_presets()
        .into_iter()
        .find(|p| p.id == "egg")
        .unwrap();
    let mut node = mascot_node(&def, 80.0, 80.0, 180.0, Some("page-1".into()), None);
    node.id = "mascot-1".into();
    if let Some(props) = node.avatar.as_mut() {
        props.state = state;
        props.mood = mood;
        props.color = "#1fbf68".into();
    }
    node.fill = Some("#1fbf68".into());
    doc.nodes.push(node);
    doc
}

#[test]
fn avatar_svg_and_png_export_match_canvas_geometry() {
    let doc = doc_with_mascot(AvatarState::Idle, AvatarMood::Neutral);
    let svg = render_svg(&doc, None);
    assert!(svg.contains("data-node-id=\"mascot-1\""));
    assert!(svg.contains("<use "));
    assert!(svg.contains("#1fbf68") || svg.contains("#1FBF68"));

    let png = render_png_scaled(&doc, None, 1.0).unwrap();
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    assert!(png.len() > 400);

    let props = doc.node("mascot-1").unwrap().avatar.clone().unwrap();
    let still = render_avatar_svg("Egg", &props, Some(160.0)).unwrap();
    assert!(still.starts_with("<svg"));
    assert!(still.contains("matrix("));
}

#[test]
fn avatar_states_and_moods_change_the_still() {
    let idle = doc_with_mascot(AvatarState::Idle, AvatarMood::Neutral);
    let happy = doc_with_mascot(AvatarState::Idle, AvatarMood::Happy);
    let thinking = doc_with_mascot(AvatarState::Thinking, AvatarMood::Neutral);
    let waiting = doc_with_mascot(AvatarState::Waiting, AvatarMood::Neutral);

    let idle_svg = render_svg(&idle, None);
    let happy_svg = render_svg(&happy, None);
    let thinking_svg = render_svg(&thinking, None);
    let waiting_svg = render_svg(&waiting, None);

    assert_ne!(idle_svg, happy_svg);
    assert_ne!(idle_svg, thinking_svg);
    assert_ne!(idle_svg, waiting_svg);
    assert!(thinking_svg.contains("dot-0") || thinking_svg.contains("av-mascot-1-dot-0"));

    let happy_props: AvatarProps = happy.node("mascot-1").unwrap().avatar.clone().unwrap();
    let happy_still = render_avatar_svg("Egg", &happy_props, None).unwrap();
    assert!(happy_still.contains("stroke-linecap=\"round\""));
}
