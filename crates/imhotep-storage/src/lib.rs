pub mod files;
pub mod importers;
pub mod sqlite;

pub use files::{compare_docs, decode_imhotep, encode_imhotep, load_imhotep, save_imhotep, DocDiff};
pub use importers::{import_figma_json, import_pen_json, import_svg};
pub use sqlite::{MutateRequest, MutateResult, ProjectMeta, ProjectRecord, RevisionEntry, SqliteStore};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("{0}")]
    Core(#[from] imhotep_core::CoreError),
    #[error("Erro SQLite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("Erro de IO: {0}")]
    Io(#[from] std::io::Error),
    #[error("Erro JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("{message}")]
    Custom { status: u16, message: String },
}

impl StorageError {
    pub fn bad_request(msg: impl Into<String>) -> Self {
        Self::Custom {
            status: 400,
            message: msg.into(),
        }
    }
    pub fn not_found(msg: impl Into<String>) -> Self {
        Self::Custom {
            status: 404,
            message: msg.into(),
        }
    }
    pub fn conflict(msg: impl Into<String>) -> Self {
        Self::Custom {
            status: 409,
            message: msg.into(),
        }
    }
}

pub type StorageResult<T> = Result<T, StorageError>;
