pub mod avatar;
pub mod collab;
pub mod geometry;
pub mod history;
pub mod icons;
pub mod lint;
pub mod model;
pub mod motion;
pub mod ops;
pub mod prototype;
pub mod shapes;
pub mod validate;
pub mod vector;

pub use avatar::{
    avatar_frame, avatar_presets, avatar_svg_fragment, export_avatar_json, preset_by_id,
    mascot_node, render_avatar_svg, validate_avatar, validate_avatar_json, AvatarDefinition,
    AvatarEyes, AvatarMood, AvatarProps, AvatarState, EyeMark, FrameShape, LookAt,
};
pub use history::HistoryStack;
pub use lint::{contrast_ratio, describe_document, lint_design, DocumentSummary, LintIssue, LintReport};
pub use model::*;
pub use ops::{apply_operations, build_screen, Operation, ScreenElementSpec, ScreenSpec};
pub use validate::validate_document;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("{message}")]
    Validation { status: u16, message: String },
    #[error("Erro de serialização: {0}")]
    Serde(#[from] serde_json::Error),
}

impl CoreError {
    pub fn bad_request(msg: impl Into<String>) -> Self {
        Self::Validation {
            status: 400,
            message: msg.into(),
        }
    }

    pub fn not_found(msg: impl Into<String>) -> Self {
        Self::Validation {
            status: 404,
            message: msg.into(),
        }
    }

    pub fn conflict(msg: impl Into<String>) -> Self {
        Self::Validation {
            status: 409,
            message: msg.into(),
        }
    }

    pub fn status(&self) -> u16 {
        match self {
            Self::Validation { status, .. } => *status,
            Self::Serde(_) => 400,
        }
    }
}

pub type CoreResult<T> = Result<T, CoreError>;

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}
pub mod fonts;
pub mod semantic;
