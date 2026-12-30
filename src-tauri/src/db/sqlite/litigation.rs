use anyhow::{Context, Result};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::core::litigation::rebuttal::ParsedClaim;

use super::MetadataDb;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaseClaimRow {
    pub id: i64,
    pub folder_id: i64,
    pub source_doc_name: String,
    pub claim_index: usize,
    pub section: String,
    pub claim_type: String,
    pub claim_text: String,
    pub warnings: Vec<String>,
    pub stance: String,
    pub response_note: String,
    pub linked_evidence: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HearingOutcomeRow {
    pub id: i64,
    pub folder_id: i64,
    pub hearing_date: String,
    pub tefhim_flag: bool,
    pub next_hearing_date: Option<String>,
    pub summary_note: String,
    pub created_at: String,
}

pub(super) fn init_litigation_tables(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS case_claims (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            folder_id INTEGER NOT NULL,
            source_doc_name TEXT NOT NULL DEFAULT '',
            claim_index INTEGER NOT NULL,
            section TEXT NOT NULL DEFAULT 'genel',
            claim_type TEXT NOT NULL DEFAULT 'vakia',
            claim_text TEXT NOT NULL,
            warnings_json TEXT NOT NULL DEFAULT '[]',
            stance TEXT NOT NULL DEFAULT 'yanitsiz',
            response_note TEXT NOT NULL DEFAULT '',
            linked_evidence TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            FOREIGN KEY (folder_id) REFERENCES case_folders(id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_case_claims_folder ON case_claims(folder_id);

        CREATE TABLE IF NOT EXISTS hearing_outcomes (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            folder_id INTEGER NOT NULL,
            hearing_date TEXT NOT NULL,
            tefhim_flag INTEGER NOT NULL DEFAULT 0,
            next_hearing_date TEXT,
            summary_note TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            FOREIGN KEY (folder_id) REFERENCES case_folders(id) ON DELETE CASCADE
        );
        ",
    )
    .context("Duruşma / iddia tabloları oluşturulamadı")?;
    Ok(())
}

impl MetadataDb {
    pub fn replace_case_claims(
        &self,
        folder_id: i64,
        source_doc_name: &str,
        claims: &[ParsedClaim],
    ) -> Result<()> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM case_claims WHERE folder_id = ?1", params![folder_id])?;
        for c in claims {
            let warn_json = serde_json::to_string(&c.warnings).unwrap_or_else(|_| "[]".to_string());
            tx.execute(
                "INSERT INTO case_claims
                 (folder_id, source_doc_name, claim_index, section, claim_type, claim_text, warnings_json, stance)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'yanitsiz')",
                params![
                    folder_id,
                    source_doc_name,
                    c.index as i64,
                    c.section,
                    c.claim_type,
                    c.text,
                    warn_json,
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn list_case_claims(&self, folder_id: i64) -> Result<Vec<CaseClaimRow>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, folder_id, source_doc_name, claim_index, section, claim_type, claim_text,
                    warnings_json, stance, response_note, linked_evidence, created_at
             FROM case_claims WHERE folder_id = ?1 ORDER BY claim_index ASC",
        )?;
        let rows = stmt.query_map(params![folder_id], |r| {
            let warn_json: String = r.get(7)?;
            Ok(CaseClaimRow {
                id: r.get(0)?,
                folder_id: r.get(1)?,
                source_doc_name: r.get(2)?,
                claim_index: r.get::<_, i64>(3)?.max(0) as usize,
                section: r.get(4)?,
                claim_type: r.get(5)?,
                claim_text: r.get(6)?,
                warnings: serde_json::from_str(&warn_json).unwrap_or_default(),
                stance: r.get(8)?,
                response_note: r.get(9)?,
                linked_evidence: r.get(10)?,
                created_at: r.get(11)?,
            })
        })?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .context("Karşı iddialar okunamadı")
    }

    pub fn update_case_claim(
        &self,
        claim_id: i64,
        stance: &str,
        response_note: &str,
        linked_evidence: &str,
    ) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let n = conn.execute(
            "UPDATE case_claims SET stance = ?2, response_note = ?3, linked_evidence = ?4 WHERE id = ?1",
            params![claim_id, stance.trim(), response_note.trim(), linked_evidence.trim()],
        )?;
        Ok(n > 0)
    }

    pub fn insert_hearing_outcome(
        &self,
        folder_id: i64,
        hearing_date: &str,
        tefhim_flag: bool,
        next_hearing_date: Option<&str>,
        summary_note: &str,
    ) -> Result<i64> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO hearing_outcomes (folder_id, hearing_date, tefhim_flag, next_hearing_date, summary_note)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![folder_id, hearing_date, i32::from(tefhim_flag), next_hearing_date, summary_note],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn list_hearing_outcomes(&self, folder_id: i64) -> Result<Vec<HearingOutcomeRow>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, folder_id, hearing_date, tefhim_flag, next_hearing_date, summary_note, created_at
             FROM hearing_outcomes WHERE folder_id = ?1 ORDER BY id DESC",
        )?;
        let rows = stmt.query_map(params![folder_id], |r| {
            Ok(HearingOutcomeRow {
                id: r.get(0)?,
                folder_id: r.get(1)?,
                hearing_date: r.get(2)?,
                tefhim_flag: r.get::<_, i32>(3)? != 0,
                next_hearing_date: r.get(4)?,
                summary_note: r.get(5)?,
                created_at: r.get(6)?,
            })
        })?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .context("Duruşma notları okunamadı")
    }
}
