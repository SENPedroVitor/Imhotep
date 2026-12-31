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
             CREATE TABLE IF NOT EXISTS frame_claims(project TEXT,frame TEXT,author TEXT NOT NULL,expires INTEGER NOT NULL,PRIMARY KEY(project,frame));
             CREATE TABLE IF NOT EXISTS design_notes(project TEXT PRIMARY KEY,preferences TEXT NOT NULL);
             PRAGMA user_version=1;",
        )?;

        Ok(Self {
            directory: dir,
            db_path,
            conn,
        })
    }

    pub fn preferences(&self, id: &str, note: Option<&str>) -> StorageResult<String> {
        if let Some(note) = note {
            if note.len() > 8192 {
                return Err(StorageError::bad_request("Preferências acima de 8 KiB"));
            }
            self.conn.execute("INSERT INTO design_notes(project,preferences) VALUES(?,?) ON CONFLICT(project) DO UPDATE SET preferences=excluded.preferences",params![id,note])?;
        }
        Ok(self
            .conn
            .query_row(
                "SELECT preferences FROM design_notes WHERE project=?",
                [id],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or_default())
    }
    pub fn claims(&self, id: &str) -> StorageResult<Vec<(String, String, i64)>> {
        let mut stmt=self.conn.prepare("SELECT frame,author,expires FROM frame_claims WHERE project=? AND expires>? ORDER BY frame")?;
        let result = stmt
            .query_map(params![id, Utc::now().timestamp()], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(result)
    }
    pub fn claim(&self, id: &str, frame: &str, author: &str, release: bool) -> StorageResult<()> {
        if author.trim().is_empty() || author.len() > 96 {
            return Err(StorageError::bad_request("Autor inválido"));
        }
        if release {
            self.conn.execute(
                "DELETE FROM frame_claims WHERE project=? AND frame=? AND author=?",
                params![id, frame, author],
            )?;
        } else {
            let now = Utc::now().timestamp();
            if self.conn.execute("INSERT INTO frame_claims VALUES(?,?,?,?) ON CONFLICT(project,frame) DO UPDATE SET author=excluded.author,expires=excluded.expires WHERE frame_claims.author=excluded.author OR frame_claims.expires<=?",params![id,frame,author,now+120,now])?!=1{return Err(StorageError::conflict("Quadro reservado por outro agente"))}
        }
        Ok(())
    }
    pub fn recover_copy(&self, backup: &Path, id: &str) -> StorageResult<ProjectRecord> {
        let db = Connection::open_with_flags(backup, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        if db.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))? != "ok" {
            return Err(StorageError::bad_request("Backup inválido"));
        }
        let raw: String = db.query_row("SELECT document FROM projects WHERE id=?", [id], |r| {
            r.get(0)
        })?;
        let mut doc = validate_document(serde_json::from_str(&raw)?)?;
        doc.name = format!("{} · recuperado", doc.name);
        self.create("Recuperado", Some(doc))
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
        if tx.execute(
            "UPDATE projects SET name = ?, revision = ?, document = ?, updatedAt = ? WHERE id = ? AND revision = ?",
            params![next_doc.name, next_rev, json, now, project_id,project.revision],
        )?!=1{return Err(StorageError::conflict("Revisão mudou durante a gravação"))}
        // Hold the SQLite write transaction through the claim check. Rollback on conflict.
        for (frame, owner, _) in self.claims(project_id)? {
            if owner == req.author {
                continue;
            }
            fn branch<'a>(doc: &'a Document, frame: &str) -> Vec<&'a imhotep_core::Node> {
                let mut ids = std::collections::HashSet::from([frame.to_owned()]);
                let mut pending = vec![frame.to_owned()];
                while let Some(id) = pending.pop() {
                    for child in doc.children_of(&id) {
                        if ids.insert(child.id.clone()) {
                            pending.push(child.id.clone())
                        }
                    }
                }
                doc.nodes.iter().filter(|n| ids.contains(&n.id)).collect()
            }
            if branch(&project.document, &frame) != branch(&next_doc, &frame) {
                return Err(StorageError::conflict(format!(
                    "Quadro {frame} reservado por {owner}"
                )));
            }
        }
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
