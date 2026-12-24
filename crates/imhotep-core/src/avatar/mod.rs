//! Native mascot support compatible with the open-bot-avatar JSON v1 contract.

pub mod contract;
pub mod geom;
pub mod render;
pub mod volume;

pub use contract::{
    avatar_presets, export_avatar_json, preset_by_id, slug_from_name, validate_avatar,
    validate_avatar_json, validate_avatar_props, AvatarBody, AvatarDefinition, AvatarEyes,
    AvatarMood, AvatarProps, AvatarState, LookAt, DEFAULT_COLOR, DEFAULT_DEPTH, DEFAULT_EYE_COLOR,
};
pub use render::{
    avatar_frame, avatar_svg_fragment, render_avatar_svg, AvatarFrame, EyeMark, FramePath,
    FrameShape,
};

use crate::model::Node;

/// Builds a document node from a validated definition, placed in page space.
pub fn mascot_node(
    def: &AvatarDefinition,
    x: f64,
    y: f64,
    size: f64,
    page_id: Option<String>,
    parent_id: Option<String>,
) -> Node {
    let props = AvatarProps::from_definition(def);
    let mut node = Node::new_avatar(&def.name, x, y, size, size, props);
    node.page_id = page_id;
    node.parent_id = parent_id;
    node
}
