use anyhow::{Context, Result};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::core::search::fts_norm::{build_fts_ascii_text, build_fts_folded_text, build_fts_match_expr};
use crate::db::sqlite::fts::{compress_text, decompress_text};

use super::MetadataDb;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaseDocRecord {
    pub id: i64,
    pub folder_id: i64,
    pub file_name: String,
    pub orig_ext: String,
    pub sha256: String,
    pub doc_kind: String,
    pub sensitivity: String,
    pub court_name: Option<String>,
    pub esas_no: Option<String>,
    pub doc_date: Option<String>,
    pub ocr_applied: bool,
    pub has_signature: bool,
    pub blob_path: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaseDocSearchHit {
    pub doc_id: i64,
    pub folder_id: i64,
    pub file_name: String,
    pub doc_kind: String,
    pub sensitivity: String,
    pub snippet: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingDirective {
    pub id: i64,
    pub folder_id: Option<i64>,
    pub doc_id: Option<i64>,
    pub clause_no: String,
    pub actor: String,
    pub is_peremptory: bool,
    pub required_amount_tl: Option<String>,
    pub computed_due_date: Option<String>,
    pub status: String,
    pub verbatim_quote: String,
    pub note: String,
    pub linked_deadline_id: Option<i64>,
    pub created_at: String,
}

pub(super) fn init_practice_tables(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS case_documents (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            folder_id INTEGER NOT NULL,
            file_name TEXT NOT NULL,
            orig_ext TEXT NOT NULL,
            sha256 TEXT NOT NULL,
            doc_kind TEXT NOT NULL DEFAULT 'diger',
            sensitivity TEXT NOT NULL DEFAULT 'genel',
            court_name TEXT,
            esas_no TEXT,
            doc_date TEXT,
            ocr_applied INTEGER NOT NULL DEFAULT 0,
            has_signature INTEGER NOT NULL DEFAULT 0,
            blob_path TEXT,
            text_zlib BLOB NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            UNIQUE(folder_id, sha256),
            FOREIGN KEY (folder_id) REFERENCES case_folders(id) ON DELETE CASCADE
        );
        CREATE VIRTUAL TABLE IF NOT EXISTS case_doc_fts USING fts5(
            doc_id UNINDEXED,
            folder_id UNINDEXED,
            title,
            text_folded,
            text_ascii,
            tokenize='unicode61 remove_diacritics 0'
        );
        CREATE TABLE IF NOT EXISTS pending_directives (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            folder_id INTEGER,
            doc_id INTEGER,
            clause_no TEXT NOT NULL DEFAULT '',
            actor TEXT NOT NULL DEFAULT 'genel',
            is_peremptory INTEGER NOT NULL DEFAULT 0,
            required_amount_tl TEXT,
            computed_due_date TEXT,
            status TEXT NOT NULL DEFAULT 'onerildi',
            verbatim_quote TEXT NOT NULL,
            note TEXT NOT NULL DEFAULT '',
            linked_deadline_id INTEGER,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            FOREIGN KEY (folder_id) REFERENCES case_folders(id) ON DELETE SET NULL
        );
        CREATE TABLE IF NOT EXISTS firm_archive_docs (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            file_path TEXT UNIQUE NOT NULL,
            file_name TEXT NOT NULL,
            orig_ext TEXT NOT NULL,
            file_size INTEGER NOT NULL DEFAULT 0,
            mtime_secs INTEGER NOT NULL DEFAULT 0,
            doc_kind TEXT NOT NULL DEFAULT 'diger',
            text_zlib BLOB NOT NULL,
            indexed_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE VIRTUAL TABLE IF NOT EXISTS firm_archive_fts USING fts5(
            doc_id UNINDEXED,
            title,
            text_folded,
            text_ascii,
            tokenize='unicode61 remove_diacritics 0'
        );
        CREATE TABLE IF NOT EXISTS conflict_parties (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            folder_id INTEGER,
            full_name TEXT NOT NULL,
            normalized_name TEXT NOT NULL,
            role TEXT NOT NULL DEFAULT 'diger',
            id_hash TEXT,
            source_label TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            UNIQUE(normalized_name, role, source_label)
        );
        CREATE TABLE IF NOT EXISTS conflict_audit_log (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            query_name TEXT NOT NULL,
            hits_count INTEGER NOT NULL DEFAULT 0,
            checked_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE TABLE IF NOT EXISTS power_of_attorneys (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            folder_id INTEGER,
            client_name TEXT NOT NULL,
            notary_name TEXT,
            journal_no TEXT,
            issue_date TEXT,
            expiry_date TEXT,
            flags_json TEXT NOT NULL DEFAULT '[]',
            verified INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            FOREIGN KEY (folder_id) REFERENCES case_folders(id) ON DELETE SET NULL
        );
        ",
    )
    .context("Pratik çalışma alanı tabloları oluşturulamadı")?;
    Ok(())
}

impl MetadataDb {
    #[allow(clippy::too_many_arguments)]
    pub fn insert_case_document(
        &self,
        folder_id: i64,
        file_name: &str,
        orig_ext: &str,
        sha256: &str,
        doc_kind: &str,
        sensitivity: &str,
        court_name: Option<&str>,
        esas_no: Option<&str>,
        doc_date: Option<&str>,
        ocr_applied: bool,
        has_signature: bool,
        blob_path: Option<&str>,
        full_text: &str,
    ) -> Result<i64> {
        let compressed = compress_text(full_text)?;
        let folded = build_fts_folded_text(full_text);
        let ascii = build_fts_ascii_text(full_text);
        let title_fold = build_fts_folded_text(file_name);

        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT OR REPLACE INTO case_documents
             (folder_id, file_name, orig_ext, sha256, doc_kind, sensitivity, court_name, esas_no,
              doc_date, ocr_applied, has_signature, blob_path, text_zlib)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
            params![
                folder_id, file_name, orig_ext, sha256, doc_kind, sensitivity, court_name, esas_no,
                doc_date, i32::from(ocr_applied), i32::from(has_signature), blob_path, compressed,
            ],
        )?;
        let doc_id = tx.last_insert_rowid();
        tx.execute("DELETE FROM case_doc_fts WHERE doc_id = ?1", params![doc_id])?;
        tx.execute(
            "INSERT INTO case_doc_fts (doc_id, folder_id, title, text_folded, text_ascii)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![doc_id, folder_id, title_fold, folded, ascii],
        )?;
        tx.commit()?;
        Ok(doc_id)
    }

    pub fn list_case_documents(&self, folder_id: i64) -> Result<Vec<CaseDocRecord>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, folder_id, file_name, orig_ext, sha256, doc_kind, sensitivity, court_name,
                    esas_no, doc_date, ocr_applied, has_signature, blob_path, created_at
             FROM case_documents WHERE folder_id = ?1 ORDER BY id DESC",
        )?;
        let rows = stmt.query_map(params![folder_id], |r| {
            Ok(CaseDocRecord {
                id: r.get(0)?, folder_id: r.get(1)?, file_name: r.get(2)?, orig_ext: r.get(3)?,
                sha256: r.get(4)?, doc_kind: r.get(5)?, sensitivity: r.get(6)?,
                court_name: r.get(7)?, esas_no: r.get(8)?, doc_date: r.get(9)?,
                ocr_applied: r.get::<_, i32>(10)? != 0, has_signature: r.get::<_, i32>(11)? != 0,
                blob_path: r.get(12)?, created_at: r.get(13)?,
            })
        })?;
        rows.collect::<std::result::Result<Vec<_>, _>>().context("Evraklar okunamadı")
    }

    pub fn search_case_documents_fts(&self, folder_id: i64, query: &str, limit: usize) -> Result<Vec<CaseDocSearchHit>> {
        let Some(expr) = build_fts_match_expr(query) else { return Ok(Vec::new()); };
        let expr = expr.replace("citation_statutes:", "title:");
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT d.id, d.folder_id, d.file_name, d.doc_kind, d.sensitivity,
                    snippet(case_doc_fts, 3, '[[', ']]', ' … ', 24)
             FROM case_doc_fts
             JOIN case_documents d ON d.id = case_doc_fts.doc_id
             WHERE case_doc_fts MATCH ?1 AND case_doc_fts.folder_id = ?2
             LIMIT ?3",
        )?;
        let rows = stmt.query_map(params![expr, folder_id, limit as i64], |r| {
            Ok(CaseDocSearchHit {
                doc_id: r.get(0)?, folder_id: r.get(1)?, file_name: r.get(2)?,
                doc_kind: r.get(3)?, sensitivity: r.get(4)?, snippet: r.get(5)?,
            })
        })?;
        rows.collect::<std::result::Result<Vec<_>, _>>().context("Dosya içi arama başarısız")
    }

    pub fn get_case_document_text(&self, doc_id: i64) -> Result<Option<String>> {
        let conn = self.conn.lock().unwrap();
        let blob: Option<Vec<u8>> = conn
            .query_row("SELECT text_zlib FROM case_documents WHERE id = ?1", params![doc_id], |r| r.get(0))
            .ok();
        blob.map(|b| decompress_text(&b)).transpose()
    }

    pub fn delete_case_document(&self, doc_id: i64) -> Result<bool> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM case_doc_fts WHERE doc_id = ?1", params![doc_id])?;
        let n = tx.execute("DELETE FROM case_documents WHERE id = ?1", params![doc_id])?;
        tx.commit()?;
        Ok(n > 0)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_pending_directive(
        &self, folder_id: Option<i64>, doc_id: Option<i64>, clause_no: &str, actor: &str,
        is_peremptory: bool, required_amount_tl: Option<&str>, computed_due_date: Option<&str>,
        verbatim_quote: &str, note: &str,
    ) -> Result<i64> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO pending_directives
             (folder_id, doc_id, clause_no, actor, is_peremptory, required_amount_tl, computed_due_date, verbatim_quote, note)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![folder_id, doc_id, clause_no, actor, i32::from(is_peremptory), required_amount_tl, computed_due_date, verbatim_quote, note],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn list_pending_directives(&self, folder_id: Option<i64>, only_pending: bool) -> Result<Vec<PendingDirective>> {
        let conn = self.conn.lock().unwrap();
        let mut sql = String::from(
            "SELECT id, folder_id, doc_id, clause_no, actor, is_peremptory, required_amount_tl,
                    computed_due_date, status, verbatim_quote, note, linked_deadline_id, created_at
             FROM pending_directives WHERE 1=1",
        );
        if folder_id.is_some() { sql.push_str(" AND folder_id = ?1"); }
        if only_pending { sql.push_str(" AND status = 'onerildi'"); }
        sql.push_str(" ORDER BY is_peremptory DESC, id DESC LIMIT 100");
        let mut stmt = conn.prepare(&sql)?;
        let map_fn = |r: &rusqlite::Row<'_>| -> rusqlite::Result<PendingDirective> {
            Ok(PendingDirective {
                id: r.get(0)?, folder_id: r.get(1)?, doc_id: r.get(2)?, clause_no: r.get(3)?,
                actor: r.get(4)?, is_peremptory: r.get::<_, i32>(5)? != 0,
                required_amount_tl: r.get(6)?, computed_due_date: r.get(7)?, status: r.get(8)?,
                verbatim_quote: r.get(9)?, note: r.get(10)?, linked_deadline_id: r.get(11)?,
                created_at: r.get(12)?,
            })
        };
        let rows = if let Some(fid) = folder_id {
            stmt.query_map(params![fid], map_fn)?.collect::<std::result::Result<Vec<_>, _>>()?
        } else {
            stmt.query_map([], map_fn)?.collect::<std::result::Result<Vec<_>, _>>()?
        };
        Ok(rows)
    }

    pub fn resolve_pending_directive(&self, id: i64, status: &str, linked_deadline_id: Option<i64>) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let n = conn.execute(
            "UPDATE pending_directives SET status = ?2, linked_deadline_id = ?3 WHERE id = ?1",
            params![id, status, linked_deadline_id],
        )?;
        Ok(n > 0)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_firm_archive_doc(
        &self, file_path: &str, file_name: &str, orig_ext: &str,
        file_size: i64, mtime_secs: i64, doc_kind: &str, full_text: &str,
    ) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let existing: Option<(i64, i64)> = conn
            .query_row("SELECT file_size, mtime_secs FROM firm_archive_docs WHERE file_path = ?1", params![file_path], |r| Ok((r.get(0)?, r.get(1)?)))
            .ok();
        if existing == Some((file_size, mtime_secs)) {
            return Ok(false);
        }
        drop(conn);
        let compressed = compress_text(full_text)?;
        let folded = build_fts_folded_text(full_text);
        let ascii = build_fts_ascii_text(full_text);
        let title_fold = build_fts_folded_text(file_name);
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT OR REPLACE INTO firm_archive_docs (file_path, file_name, orig_ext, file_size, mtime_secs, doc_kind, text_zlib)
             VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![file_path, file_name, orig_ext, file_size, mtime_secs, doc_kind, compressed],
        )?;
        let doc_id = tx.last_insert_rowid();
        tx.execute("DELETE FROM firm_archive_fts WHERE doc_id = ?1", params![doc_id])?;
        tx.execute(
            "INSERT INTO firm_archive_fts (doc_id, title, text_folded, text_ascii) VALUES (?1,?2,?3,?4)",
            params![doc_id, title_fold, folded, ascii],
        )?;
        tx.commit()?;
        Ok(true)
    }

    pub fn search_firm_archive_fts(&self, query: &str, limit: usize) -> Result<Vec<CaseDocSearchHit>> {
        let Some(expr) = build_fts_match_expr(query) else { return Ok(Vec::new()); };
        let expr = expr.replace("citation_statutes:", "title:");
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT d.id, d.file_name, d.doc_kind, snippet(firm_archive_fts, 2, '[[', ']]', ' … ', 24)
             FROM firm_archive_fts
             JOIN firm_archive_docs d ON d.id = firm_archive_fts.doc_id
             WHERE firm_archive_fts MATCH ?1 LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![expr, limit as i64], |r| {
            Ok(CaseDocSearchHit {
                doc_id: r.get(0)?, folder_id: 0, file_name: r.get(1)?,
                doc_kind: r.get(2)?, sensitivity: "buro_arsivi".to_string(), snippet: r.get(3)?,
            })
        })?;
        rows.collect::<std::result::Result<Vec<_>, _>>().context("Büro arşivi araması başarısız")
    }

    pub fn get_firm_archive_text(&self, doc_id: i64) -> Result<Option<String>> {
        let conn = self.conn.lock().unwrap();
        let blob: Option<Vec<u8>> = conn
            .query_row("SELECT text_zlib FROM firm_archive_docs WHERE id = ?1", params![doc_id], |r| r.get(0))
            .ok();
        blob.map(|b| decompress_text(&b)).transpose()
    }

    pub fn count_firm_archive_docs(&self) -> Result<usize> {
        let conn = self.conn.lock().unwrap();
        let n: i64 = conn.query_row("SELECT COUNT(*) FROM firm_archive_docs", [], |r| r.get(0))?;
        Ok(n.max(0) as usize)
    }
}
