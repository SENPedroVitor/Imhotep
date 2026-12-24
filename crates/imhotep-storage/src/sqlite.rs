use std::fs;
use std::path::{Path, PathBuf};

use chrono::Utc;
use imhotep_core::{
    apply_operations, build_screen, new_id, validate_document, Document, Operation, ScreenSpec,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{StorageError, StorageResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectMeta {
    pub id: String,
    pub name: String,
    pub revision: i64,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRecord {
    pub id: String,
    pub name: String,
    pub revision: i64,
    pub updated_at: String,
    pub document: Document,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RevisionEntry {
    pub revision: i64,
    pub author: String,
    pub operation_id: String,
    pub summary: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MutateRequest {
    pub base_revision: i64,
    pub operation_id: String,
    pub author: String,
    #[serde(default)]
    pub operations: Option<Vec<Operation>>,
    #[serde(default)]
    pub restore_revision: Option<i64>,
    #[serde(default)]
    pub spec: Option<ScreenSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MutateResult {
    pub project_id: String,
    pub revision: i64,
    pub document: Document,
    pub author: String,
    pub operation_id: String,
    pub replayed: bool,
}

/// Native Rust SQLite store 100% schema-compatible with `src/core/store.js` (`imhotep.sqlite`).
pub struct SqliteStore {
    pub directory: PathBuf,
    pub db_path: PathBuf,
    conn: Connection,
}

impl SqliteStore {
    pub fn open(directory: impl AsRef<Path>) -> StorageResult<Self> {
        let dir = directory.as_ref().to_path_buf();
        fs::create_dir_all(&dir)?;
        let db_path = dir.join("imhotep.sqlite");
        let conn = Connection::open(&db_path)?;

        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version > 1 {
            return Err(StorageError::bad_request(
                "Banco pertence a uma versão mais recente do Imhotep",
            ));
        }

        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA busy_timeout=5000;
             PRAGMA foreign_keys=ON;
             CREATE TABLE IF NOT EXISTS projects(
                 id TEXT PRIMARY KEY,
                 name TEXT NOT NULL,
                 revision INTEGER NOT NULL,
                 document TEXT NOT NULL,
                 updatedAt TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS revisions(
                 projectId TEXT NOT NULL,
                 revision INTEGER NOT NULL,
                 document TEXT NOT NULL,
                 author TEXT NOT NULL,
                 operationId TEXT NOT NULL,
                 fingerprint TEXT NOT NULL,
                 summary TEXT NOT NULL,
                 createdAt TEXT NOT NULL,
                 PRIMARY KEY(projectId, revision),
                 UNIQUE(projectId, operationId)
             );
             PRAGMA user_version=1;",
        )?;

        Ok(Self {
            directory: dir,
            db_path,
            conn,
        })
    }

    pub fn list(&self) -> StorageResult<Vec<ProjectMeta>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, revision, updatedAt FROM projects ORDER BY updatedAt DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(ProjectMeta {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    revision: r.get(2)?,
                    updated_at: r.get(3)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn get(&self, project_id: &str) -> StorageResult<ProjectRecord> {
        let row = self
            .conn
            .query_row(
                "SELECT id, name, revision, document, updatedAt FROM projects WHERE id = ?",
                params![project_id],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                    ))
                },
            )
            .optional()?
            .ok_or_else(|| StorageError::not_found("Projeto não encontrado"))?;

        let doc: Document = validate_document(serde_json::from_str(&row.3)?)?;
        Ok(ProjectRecord {
            id: row.0,
            name: row.1,
            revision: row.2,
            updated_at: row.4,
            document: doc,
        })
    }

    pub fn create(&self, name: &str, document: Option<Document>) -> StorageResult<ProjectRecord> {
        let doc = validate_document(document.unwrap_or_else(|| Document::blank(name)))?;
        let project_id = new_id();
        let now = Utc::now().to_rfc3339();
        let json = serde_json::to_string(&doc)?;

        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO projects(id, name, revision, document, updatedAt) VALUES(?, ?, ?, ?, ?)",
            params![project_id, doc.name, 0i64, json, now],
        )?;
        tx.execute(
            "INSERT INTO revisions(projectId, revision, document, author, operationId, fingerprint, summary, createdAt) VALUES(?, ?, ?, ?, ?, ?, ?, ?)",
            params![
                project_id,
                0i64,
                json,
                "system",
                new_id(),
                "initial",
                "Projeto criado",
                now
            ],
        )?;
        tx.commit()?;
        self.get(&project_id)
    }

    pub fn ensure_default_project(&self) -> StorageResult<ProjectRecord> {
        let list = self.list()?;
        if let Some(first) = list.first() {
            return self.get(&first.id);
        }
        let sample = Document::sample_studio();
        self.create(&sample.name.clone(), Some(sample))
    }

    pub fn snapshot(&self, project_id: &str, revision: i64) -> StorageResult<Document> {
        let raw: Option<String> = self
            .conn
            .query_row(
                "SELECT document FROM revisions WHERE projectId = ? AND revision = ?",
                params![project_id, revision],
                |r| r.get(0),
            )
            .optional()?;
        let raw = raw.ok_or_else(|| StorageError::not_found("Revisão inexistente"))?;
        Ok(validate_document(serde_json::from_str(&raw)?)?)
    }

    pub fn history(&self, project_id: &str) -> StorageResult<Vec<RevisionEntry>> {
        self.get(project_id)?;
        let mut stmt = self.conn.prepare(
            "SELECT revision, author, operationId, summary, createdAt FROM revisions WHERE projectId = ? ORDER BY revision DESC LIMIT 100",
        )?;
        let rows = stmt
            .query_map(params![project_id], |r| {
                Ok(RevisionEntry {
                    revision: r.get(0)?,
                    author: r.get(1)?,
                    operation_id: r.get(2)?,
                    summary: r.get(3)?,
                    created_at: r.get(4)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Saves a full document directly (used by interactive desktop studio edits) with optimistic revision bump.
    pub fn save_direct(
        &self,
        project_id: &str,
        doc: &Document,
        author: &str,
        summary: &str,
    ) -> StorageResult<ProjectRecord> {
        self.save_checked(
            project_id,
            doc,
            author,
            summary,
            self.get(project_id)?.revision,
        )
    }

    pub fn save_checked(
        &self,
        project_id: &str,
        doc: &Document,
        author: &str,
        summary: &str,
        expected: i64,
    ) -> StorageResult<ProjectRecord> {
        let validated = validate_document(doc.clone())?;
        let next_rev = expected + 1;
        let now = Utc::now().to_rfc3339();
        let json = serde_json::to_string(&validated)?;
        let op_id = new_id();
        let fp = sha256_hex(&json);

        let tx = self.conn.unchecked_transaction()?;
        if tx.execute(
            "UPDATE projects SET name = ?, revision = ?, document = ?, updatedAt = ? WHERE id = ? AND revision = ?",
            params![validated.name, next_rev, json, now, project_id,expected],
        )?!=1{return Err(StorageError::conflict("Outra sessão editou o documento. Atualize e tente de novo."));}
        tx.execute(
            "INSERT INTO revisions(projectId, revision, document, author, operationId, fingerprint, summary, createdAt) VALUES(?, ?, ?, ?, ?, ?, ?, ?)",
            params![project_id, next_rev, json, author, op_id, fp, summary, now],
        )?;
        tx.commit()?;
        self.get(project_id)
    }

    pub fn mutate(&self, project_id: &str, req: &MutateRequest) -> StorageResult<MutateResult> {
        if req.base_revision < 0 {
            return Err(StorageError::bad_request("Revisão obrigatória"));
        }
        if !imhotep_core::validate::is_valid_id(&req.operation_id) {
            return Err(StorageError::bad_request("ID de operação inválido"));
        }
        if req.author.trim().is_empty() || req.author.len() > 100 {
            return Err(StorageError::bad_request("Autor obrigatório"));
        }
        let kind_count = [
            req.operations.is_some(),
            req.restore_revision.is_some(),
            req.spec.is_some(),
        ]
        .into_iter()
        .filter(|b| *b)
        .count();
        if kind_count != 1 {
            return Err(StorageError::bad_request(
                "Informe operações, spec ou revisão para restaurar",
            ));
        }

        let fingerprint = sha256_hex(&serde_json::to_string(req)?);

        // Idempotency check
        let previous: Option<(String, String, i64)> = self
            .conn
            .query_row(
                "SELECT fingerprint, document, revision FROM revisions WHERE projectId = ? AND operationId = ?",
                params![project_id, req.operation_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;

        if let Some((prev_fp, prev_doc, prev_rev)) = previous {
            if prev_fp != fingerprint {
                return Err(StorageError::conflict(
                    "ID de operação reutilizado com outro conteúdo",
                ));
            }
            return Ok(MutateResult {
                project_id: project_id.to_string(),
                revision: prev_rev,
                document: serde_json::from_str(&prev_doc)?,
                author: req.author.clone(),
                operation_id: req.operation_id.clone(),
                replayed: true,
            });
        }

        let project = self.get(project_id)?;
        if project.revision != req.base_revision {
            return Err(StorageError::conflict(format!(
                "Conflito de revisão: esperada {}, atual {}",
                req.base_revision, project.revision
            )));
        }

        let (next_doc, summary) = if let Some(restore_rev) = req.restore_revision {
            let snap = self.snapshot(project_id, restore_rev)?;
            (snap, format!("Restaurado para revisão {restore_rev}"))
        } else if let Some(spec) = &req.spec {
            let (_, ops) = build_screen(spec, &project.document)?;
            let doc = apply_operations(&project.document, &ops)?;
            (doc, format!("Tela criada: {}", spec.name))
        } else {
            let ops = req.operations.as_ref().unwrap();
            let doc = apply_operations(&project.document, ops)?;
            (doc, format!("{} operação(ões) aplicada(s)", ops.len()))
        };

        let next_rev = project.revision + 1;
        let now = Utc::now().to_rfc3339();
        let json = serde_json::to_string(&next_doc)?;

        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "UPDATE projects SET name = ?, revision = ?, document = ?, updatedAt = ? WHERE id = ?",
            params![next_doc.name, next_rev, json, now, project_id],
        )?;
        tx.execute(
            "INSERT INTO revisions(projectId, revision, document, author, operationId, fingerprint, summary, createdAt) VALUES(?, ?, ?, ?, ?, ?, ?, ?)",
            params![
                project_id,
                next_rev,
                json,
                req.author,
                req.operation_id,
                fingerprint,
                summary,
                now
            ],
        )?;
        tx.commit()?;

        Ok(MutateResult {
            project_id: project_id.to_string(),
            revision: next_rev,
            document: next_doc,
            author: req.author.clone(),
            operation_id: req.operation_id.clone(),
            replayed: false,
        })
    }

    pub fn backup_to(&self, dest_path: impl AsRef<Path>) -> StorageResult<()> {
        if let Some(parent) = dest_path.as_ref().parent() {
            fs::create_dir_all(parent)?;
        }
        let mut dst = Connection::open(dest_path.as_ref())?;
        {
            let backup = rusqlite::backup::Backup::new(&self.conn, &mut dst)?;
            backup.run_to_completion(64, std::time::Duration::from_millis(10), None)?;
        }
        let integrity: String = dst.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        if integrity != "ok" {
            return Err(StorageError::bad_request(format!(
                "Falha na integridade do backup: {integrity}"
            )));
        }
        Ok(())
    }
}

fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    let bytes = hasher.finalize();
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
