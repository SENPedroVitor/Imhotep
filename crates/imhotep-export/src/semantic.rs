//! Browser adapters use native samples, including springs and cubic Béziers.
use imhotep_core::{
    avatar::{render_avatar_svg, AvatarState},
    motion::evaluate_animation,
    semantic::EVENTS,
    Document,
};
use serde_json::{json, Value};
pub fn bundle(doc: &Document) -> Result<Value, String> {
    let mut avatars = serde_json::Map::new();
    for n in &doc.nodes {
        if let Some(mut props) = n.avatar.clone() {
            let mut states = serde_json::Map::new();
            use AvatarState::*;
            for s in [Idle, Thinking, Working, Waiting, Blocked, Done] {
                props.state = s;
                states.insert(
                    s.as_str().into(),
                    Value::String(
                        render_avatar_svg(&n.name, &props, None).map_err(|e| e.to_string())?,
                    ),
                );
            }
            avatars.insert(n.id.clone(), Value::Object(states));
        }
    }
    let mut tracks = vec![];
    for (node, anim, playback) in imhotep_core::semantic::tracks(doc) {
        if anim.duration <= 0. || anim.keyframes.is_empty() {
            continue;
        }
        let mut a = anim.clone();
        a.loop_anim = false;
        let steps = 2 * (a.duration * 0.03).ceil().clamp(1., 600.) as usize;
        let frames: Vec<_> = (0..=steps)
            .map(|i| evaluate_animation(&a, a.duration * i as f64 / steps as f64))
            .collect();
        tracks.push(json!({"id":node.id,"ms":a.duration,"loop":anim.loop_anim,"delay":playback.delay,"repeat":playback.repeat,"trigger":playback.trigger,"frames":frames}));
    }
    let bounds: std::collections::BTreeMap<_, _> = imhotep_layout::compute_layout(doc)
        .into_iter()
        .map(|(id, r)| (id, [r.x, r.y, r.width, r.height]))
        .collect();
    Ok(json!({"bounds":bounds,"document":doc,"avatars":avatars,"tracks":tracks,"events":EVENTS}))
}
