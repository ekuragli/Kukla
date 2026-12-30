use anyhow::{Context, Result};
use chrono::NaiveDate;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::core::legal_intel::citations::CitationEdge;

use super::MetadataDb;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrecedentAlertInput {
    pub case_folder_id: Option<i64>,
    pub title: String,
    pub query_text: String,
    pub daire: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrecedentAlert {
    pub id: i64,
    pub case_folder_id: Option<i64>,
    pub title: String,
    pub query_text: String,
    pub daire: Option<String>,
    pub last_checked_at: Option<String>,
    pub last_total: i64,
    pub last_seen_ids: Vec<String>,
    pub unread_count: usize,
    pub created_at: String,
}

pub(super) fn init_legal_intel_tables(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS decision_citations (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            source_doc_key TEXT NOT NULL,
            target_canonical_key TEXT NOT NULL,
            target_label TEXT NOT NULL,
            relation TEXT NOT NULL DEFAULT 'atif',
            quote TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            UNIQUE(source_doc_key, target_canonical_key)
        );
        CREATE INDEX IF NOT EXISTS idx_citations_source ON decision_citations(source_doc_key);
        CREATE INDEX IF NOT EXISTS idx_citations_target ON decision_citations(target_canonical_key);

        CREATE TABLE IF NOT EXISTS precedent_alerts (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            case_folder_id INTEGER,
            title TEXT NOT NULL,
            query_text TEXT NOT NULL,
            daire TEXT,
            last_checked_at TEXT,
            last_total INTEGER NOT NULL DEFAULT 0,
            last_seen_ids_json TEXT NOT NULL DEFAULT '[]',
            unread_count INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            FOREIGN KEY (case_folder_id) REFERENCES case_folders(id) ON DELETE SET NULL
        );
        ",
    )
    .context("Hukuk zekâsı tabloları oluşturulamadı")?;
    Ok(())
}

impl MetadataDb {
    pub fn upsert_decision_citations(
        &self,
        source_doc_key: &str,
        edges: &[CitationEdge],
    ) -> Result<()> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM decision_citations WHERE source_doc_key = ?1",
            params![source_doc_key],
        )?;
        for edge in edges {
            tx.execute(
                "INSERT OR REPLACE INTO decision_citations
                 (source_doc_key, target_canonical_key, target_label, relation, quote)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    source_doc_key,
                    edge.target_canonical_key,
                    edge.target_label,
                    edge.relation,
                    edge.quote,
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn get_outgoing_citations(&self, source_doc_key: &str) -> Result<Vec<CitationEdge>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT source_doc_key, target_canonical_key, target_label, relation, quote
             FROM decision_citations WHERE source_doc_key = ?1 ORDER BY id ASC",
        )?;
        let rows = stmt.query_map(params![source_doc_key], map_citation_edge)?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .context("Giden atıflar okunamadı")
    }

    pub fn get_incoming_citations(&self, target_canonical_key: &str) -> Result<Vec<CitationEdge>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT source_doc_key, target_canonical_key, target_label, relation, quote
             FROM decision_citations WHERE target_canonical_key = ?1 ORDER BY id DESC",
        )?;
        let rows = stmt.query_map(params![target_canonical_key], map_citation_edge)?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .context("Gelen atıflar okunamadı")
    }

    pub fn count_newer_high_court_on_statutes(
        &self,
        statutes: &[String],
        karar_tarihi: Option<NaiveDate>,
        exclude_doc_key: &str,
    ) -> Result<usize> {
        let Some(date) = karar_tarihi else {
            return Ok(0);
        };
        if statutes.is_empty() {
            return Ok(0);
        }
        let date_str = date.format("%Y-%m-%d").to_string();
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT statutes_json FROM decision_documents
             WHERE doc_key != ?1
               AND authority_tier IN ('ibk', 'genel_kurul')
               AND karar_tarihi IS NOT NULL
               AND karar_tarihi > ?2",
        )?;
        let rows = stmt.query_map(params![exclude_doc_key, date_str], |row| {
            row.get::<_, String>(0)
        })?;
        let mut count = 0usize;
        for row in rows.flatten() {
            let doc_stats: Vec<String> = serde_json::from_str(&row).unwrap_or_default();
            if statutes.iter().any(|s| doc_stats.iter().any(|ds| ds.eq_ignore_ascii_case(s))) {
                count += 1;
            }
        }
        Ok(count)
    }

    pub fn create_precedent_alert(&self, input: &PrecedentAlertInput) -> Result<i64> {
        let title = input.title.trim();
        let query = input.query_text.trim();
        if title.is_empty() || query.is_empty() {
            anyhow::bail!("Alarm başlığı ve sorgu metni boş olamaz.");
        }
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO precedent_alerts (case_folder_id, title, query_text, daire)
             VALUES (?1, ?2, ?3, ?4)",
            params![input.case_folder_id, title, query, input.daire],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn list_precedent_alerts(&self) -> Result<Vec<PrecedentAlert>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, case_folder_id, title, query_text, daire, last_checked_at,
                    last_total, last_seen_ids_json, unread_count, created_at
             FROM precedent_alerts ORDER BY id DESC",
        )?;
        let rows = stmt.query_map([], map_alert_row)?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .context("İçtihat alarmları okunamadı")
    }

    pub fn get_precedent_alert(&self, id: i64) -> Result<Option<PrecedentAlert>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, case_folder_id, title, query_text, daire, last_checked_at,
                    last_total, last_seen_ids_json, unread_count, created_at
             FROM precedent_alerts WHERE id = ?1",
        )?;
        let mut rows = stmt.query_map(params![id], map_alert_row)?;
        match rows.next() {
            Some(Ok(a)) => Ok(Some(a)),
            Some(Err(e)) => Err(e.into()),
            None => Ok(None),
        }
    }

    pub fn delete_precedent_alert(&self, id: i64) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let affected = conn.execute("DELETE FROM precedent_alerts WHERE id = ?1", params![id])?;
        Ok(affected > 0)
    }

    pub fn update_precedent_alert_check(
        &self,
        id: i64,
        total: i64,
        seen_ids: &[String],
        new_count: usize,
    ) -> Result<()> {
        let json = serde_json::to_string(seen_ids).unwrap_or_else(|_| "[]".to_string());
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE precedent_alerts
             SET last_checked_at = datetime('now'),
                 last_total = ?2,
                 last_seen_ids_json = ?3,
                 unread_count = ?4
             WHERE id = ?1",
            params![id, total, json, new_count as i64],
        )?;
        Ok(())
    }
}

fn map_citation_edge(row: &rusqlite::Row<'_>) -> rusqlite::Result<CitationEdge> {
    Ok(CitationEdge {
        source_doc_key: row.get(0)?,
        target_canonical_key: row.get(1)?,
        target_label: row.get(2)?,
        relation: row.get(3)?,
        quote: row.get(4)?,
    })
}

fn map_alert_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<PrecedentAlert> {
    let seen_json: String = row.get(7)?;
    let unread: i64 = row.get(8)?;
    Ok(PrecedentAlert {
        id: row.get(0)?,
        case_folder_id: row.get(1)?,
        title: row.get(2)?,
        query_text: row.get(3)?,
        daire: row.get(4)?,
        last_checked_at: row.get(5)?,
        last_total: row.get(6)?,
        last_seen_ids: serde_json::from_str(&seen_json).unwrap_or_default(),
        unread_count: unread.max(0) as usize,
        created_at: row.get(9)?,
    })
}
