use crate::{avatar::AvatarState, Animation};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Semantic {
    pub component: Option<String>,
    pub props: BTreeMap<String, Value>,
    pub slots: BTreeMap<String, String>,
    pub events: BTreeMap<String, String>,
    pub states: BTreeMap<String, BTreeMap<String, Value>>,
    pub variants: BTreeMap<String, BTreeMap<String, Value>>,
    pub layout: BTreeMap<String, Value>,
    pub motion: Option<Playback>,
    pub agent: bool,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Playback {
    pub trigger: Option<String>,
    pub preset: Option<String>,
    pub delay: u32,
    pub repeat: Option<u32>,
    pub decorative: bool,
}
impl Playback {
    pub fn time(&self, a: &Animation, elapsed: f64) -> Option<f64> {
        let ms = elapsed - self.delay as f64;
        if ms < 0. || a.duration <= 0. {
            return None;
        }
        if a.loop_anim && self.repeat.is_none() {
            return Some(ms % a.duration);
        }
        let end = a.duration * self.repeat.unwrap_or(1).max(1) as f64;
        Some(if ms >= end {
            a.duration
        } else {
            ms % a.duration
        })
    }
}
pub const EVENTS: [(&str, AvatarState); 9] = {
    use AvatarState::*;
    [
        ("task.started", Thinking),
        ("tool.started", Working),
        ("approval.required", Waiting),
        ("task.failed", Blocked),
        ("task.completed", Done),
        ("task.cancelled", Idle),
        ("connection.lost", Idle),
        ("connection.restored", Idle),
        ("animation.completed", Idle),
    ]
};
pub fn transition(state: AvatarState, event: &str) -> AvatarState {
    if event == "animation.completed" && state != AvatarState::Done {
        return state;
    }
    EVENTS
        .iter()
        .find(|(k, _)| *k == event)
        .map(|(_, v)| *v)
        .unwrap_or(state)
}
#[test]
fn animation_cannot_finish_work() {
    use AvatarState::*;
    assert_eq!(transition(Working, "animation.completed"), Working);
    assert_eq!(transition(Waiting, "task.failed"), Blocked);
    assert_eq!(transition(Done, "animation.completed"), Idle);
}

// An explicit track wins over a shared preset on the same layer.
pub fn tracks(doc: &crate::Document) -> impl Iterator<Item = (&crate::Node, &Animation, Playback)> {
    doc.nodes.iter().filter_map(|node| {
        let playback = node
            .semantic
            .as_ref()
            .and_then(|s| s.motion.clone())
            .unwrap_or_default();
        let animation = doc
            .animations
            .iter()
            .rev()
            .find(|a| a.node_id == node.id)
            .or_else(|| {
                let id = playback.preset.as_ref()?;
                doc.animations.iter().find(|a| a.id == *id)
            })?;
        Some((node, animation, playback))
    })
}
pub fn duration(doc: &crate::Document) -> f64 {
    tracks(doc)
        .map(|(_, a, p)| a.duration * p.repeat.unwrap_or(1).max(1) as f64 + p.delay as f64)
        .fold(2000., f64::max)
}

#[test]
fn preset_has_local_timing_and_holds_last_sample() {
    let mut doc = crate::Document::sample_studio();
    let animation = &doc.animations[0];
    let mut preset = Playback {
        preset: Some(animation.id.clone()),
        delay: 50,
        repeat: Some(2),
        ..Default::default()
    };
    assert_eq!(preset.time(animation, 49.), None);
    assert_eq!(preset.time(animation, 50. + animation.duration), Some(0.));
    assert_eq!(
        preset.time(animation, 50. + 2. * animation.duration),
        Some(animation.duration)
    );
    preset.trigger = Some("hover".into());
    doc.nodes[0].semantic = Some(Semantic {
        motion: Some(preset),
        ..Default::default()
    });
    assert_eq!(tracks(&doc).count(), 2);
}
