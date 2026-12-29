use anyhow::{Context, Result};
use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::params;

use crate::models::{Decision, DecisionSource, NewDecision};

use super::MetadataDb;

impl MetadataDb {
    pub fn insert_decision(&self, decision: &NewDecision) -> Result<i64> {
        let conn = self.conn.lock().unwrap();
        let tarih_str = decision
            .karar_tarihi
            .map(|d| d.format("%Y-%m-%d").to_string());
        let normalized_case_id = decision.case_id.filter(|&id| id > 0);
        conn.execute(
            "INSERT INTO decisions (case_id, source, esas_no, karar_no, karar_tarihi, daire, summary, ratio_decidendi, similarity_score)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                normalized_case_id,
                decision.source.as_str(),
                decision.esas_no,
                decision.karar_no,
                tarih_str,
                decision.daire,
                decision.summary,
                decision.ratio_decidendi,
                decision.similarity_score,
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn get_decisions_by_case(&self, case_id: i64) -> Result<Vec<Decision>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, case_id, source, esas_no, karar_no, karar_tarihi, daire, summary, ratio_decidendi, similarity_score, created_at
             FROM decisions WHERE case_id = ?1 ORDER BY similarity_score DESC",
        )?;

        let rows = stmt.query_map(params![case_id], map_decision_row)?;
        let mut decisions = Vec::new();
        for row in rows {
            decisions.push(row?);
        }
        Ok(decisions)
    }

    pub fn delete_personal_decisions(&self) -> Result<Vec<i64>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT id FROM decisions WHERE source = 'user_uploaded'")?;
        let ids: Vec<i64> = stmt
            .query_map([], |row| row.get(0))?
            .filter_map(|r| r.ok())
            .collect();

        conn.execute("DELETE FROM decisions WHERE source = 'user_uploaded'", [])?;
        drop(stmt);
        let _ = conn.execute_batch("VACUUM;");
        Ok(ids)
    }

    /// Çevrimiçi önbellek için kaydedilmiş kararın (`case_id IS NULL` veya `0`) zaten var olup olmadığını kontrol eder.
    pub fn find_online_decision(
        &self,
        source: &DecisionSource,
        esas_no: Option<&str>,
        karar_no: Option<&str>,
        daire: Option<&str>,
    ) -> Result<Option<i64>> {
        let (Some(esas), Some(karar)) = (
            esas_no.map(str::trim).filter(|s| !s.is_empty()),
            karar_no.map(str::trim).filter(|s| !s.is_empty()),
        ) else {
            return Ok(None);
        };
        let conn = self.conn.lock().unwrap();
        let result: Result<i64, _> = conn.query_row(
            "SELECT id FROM decisions
             WHERE (case_id IS NULL OR case_id = 0) AND source = ?1 AND esas_no = ?2 AND karar_no = ?3
               AND (?4 IS NULL OR daire = ?4)
             ORDER BY id DESC LIMIT 1",
            params![source.as_str(), esas, karar, daire],
            |row| row.get(0),
        );
        match result {
            Ok(id) => Ok(Some(id)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e).context("Failed to query existing online decision"),
        }
    }

    /// Çevrimiçi aramadan önbelleğe alınan kararları (`case_id IS NULL` veya `0` ve `source != 'user_uploaded'`)
    /// temizler ve veritabanı dosyasını sıkıştırır (`VACUUM`).
    pub fn delete_online_cached_decisions(&self) -> Result<u64> {
        let conn = self.conn.lock().unwrap();
        let deleted = conn.execute(
            "DELETE FROM decisions WHERE (case_id IS NULL OR case_id = 0) AND source != 'user_uploaded'",
            [],
        )?;
        let _ = conn.execute_batch("VACUUM;");
        Ok(deleted as u64)
    }

    pub fn get_decision(&self, decision_id: i64) -> Result<Option<Decision>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, case_id, source, esas_no, karar_no, karar_tarihi, daire, summary, ratio_decidendi, similarity_score, created_at
             FROM decisions WHERE id = ?1",
        )?;

        let mut rows = stmt.query_map(params![decision_id], map_decision_row)?;
        match rows.next() {
            Some(Ok(decision)) => Ok(Some(decision)),
            Some(Err(e)) => Err(e).context("Failed to read decision"),
            None => Ok(None),
        }
    }

    pub fn list_decisions_by_source(&self, source: &str) -> Result<Vec<Decision>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, case_id, source, esas_no, karar_no, karar_tarihi, daire, summary, ratio_decidendi, similarity_score, created_at
             FROM decisions WHERE source = ?1 ORDER BY created_at DESC",
        )?;

        let rows = stmt.query_map(params![source], map_decision_row)?;
        let mut decisions = Vec::new();
        for row in rows {
            decisions.push(row?);
        }
        Ok(decisions)
    }

    pub fn delete_decision(&self, decision_id: i64) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let affected = conn.execute("DELETE FROM decisions WHERE id = ?1", params![decision_id])?;
        Ok(affected > 0)
    }
}

fn map_decision_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Decision> {
    let source_str: String = row.get(2)?;
    let tarih_str: Option<String> = row.get(5)?;
    let created: String = row.get(10)?;

    Ok(Decision {
        id: row.get(0)?,
        case_id: row.get(1)?,
        source: source_str.parse().unwrap_or(DecisionSource::Yargitay),
        esas_no: row.get(3)?,
        karar_no: row.get(4)?,
        karar_tarihi: tarih_str.and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok()),
        daire: row.get(6)?,
        summary: row.get(7)?,
        ratio_decidendi: row.get(8)?,
        similarity_score: row.get(9)?,
        created_at: DateTime::parse_from_rfc3339(&created)
            .map(|d| d.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now()),
    })
}
