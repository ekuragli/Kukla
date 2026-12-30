use anyhow::{Context, Result};
use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::core::practice::conflict_check::PartyRecord;

use super::MetadataDb;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PoaRecord {
    pub id: i64,
    pub folder_id: Option<i64>,
    pub client_name: String,
    pub notary_name: Option<String>,
    pub journal_no: Option<String>,
    pub issue_date: Option<String>,
    pub expiry_date: Option<String>,
    pub flags_json: String,
    pub verified: bool,
    pub created_at: String,
}

impl MetadataDb {
    pub fn upsert_conflict_party(
        &self,
        folder_id: Option<i64>,
        full_name: &str,
        normalized_name: &str,
        role: &str,
        id_hash: Option<&str>,
        source_label: &str,
    ) -> Result<()> {
        if normalized_name.is_empty() {
            return Ok(());
        }
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR IGNORE INTO conflict_parties (folder_id, full_name, normalized_name, role, id_hash, source_label)
             VALUES (?1,?2,?3,?4,?5,?6)",
            params![folder_id, full_name, normalized_name, role, id_hash, source_label],
        )?;
        Ok(())
    }

    pub fn list_conflict_parties(&self) -> Result<Vec<PartyRecord>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, folder_id, full_name, normalized_name, role, id_hash, source_label
             FROM conflict_parties",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(PartyRecord {
                id: r.get(0)?,
                folder_id: r.get(1)?,
                full_name: r.get(2)?,
                normalized_name: r.get(3)?,
                role: r.get(4)?,
                id_hash: r.get(5)?,
                source_label: r.get(6)?,
            })
        })?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .context("Taraf listesi okunamadı")
    }

    pub fn insert_conflict_audit(&self, query_name: &str, hits_count: usize) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO conflict_audit_log (query_name, hits_count) VALUES (?1, ?2)",
            params![query_name, hits_count as i64],
        )?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_poa(
        &self,
        folder_id: Option<i64>,
        client_name: &str,
        notary_name: Option<&str>,
        journal_no: Option<&str>,
        issue_date: Option<&str>,
        expiry_date: Option<&str>,
        flags_json: &str,
    ) -> Result<i64> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO power_of_attorneys (folder_id, client_name, notary_name, journal_no, issue_date, expiry_date, flags_json)
             VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![folder_id, client_name, notary_name, journal_no, issue_date, expiry_date, flags_json],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn list_poas(&self, folder_id: Option<i64>) -> Result<Vec<PoaRecord>> {
        let conn = self.conn.lock().unwrap();
        let sql = if folder_id.is_some() {
            "SELECT id, folder_id, client_name, notary_name, journal_no, issue_date, expiry_date, flags_json, verified, created_at
             FROM power_of_attorneys WHERE folder_id = ?1 ORDER BY id DESC"
        } else {
            "SELECT id, folder_id, client_name, notary_name, journal_no, issue_date, expiry_date, flags_json, verified, created_at
             FROM power_of_attorneys ORDER BY id DESC"
        };
        let mut stmt = conn.prepare(sql)?;
        let map_fn = |r: &rusqlite::Row<'_>| -> rusqlite::Result<PoaRecord> {
            Ok(PoaRecord {
                id: r.get(0)?,
                folder_id: r.get(1)?,
                client_name: r.get(2)?,
                notary_name: r.get(3)?,
                journal_no: r.get(4)?,
                issue_date: r.get(5)?,
                expiry_date: r.get(6)?,
                flags_json: r.get(7)?,
                verified: r.get::<_, i32>(8)? != 0,
                created_at: r.get(9)?,
            })
        };
        let rows = if let Some(fid) = folder_id {
            stmt.query_map(params![fid], map_fn)?
                .collect::<std::result::Result<Vec<_>, _>>()?
        } else {
            stmt.query_map([], map_fn)?
                .collect::<std::result::Result<Vec<_>, _>>()?
        };
        Ok(rows)
    }

    pub fn update_poa_verification(
        &self,
        poa_id: i64,
        flags_json: &str,
        verified: bool,
    ) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let n = conn.execute(
            "UPDATE power_of_attorneys SET flags_json = ?2, verified = ?3 WHERE id = ?1",
            params![poa_id, flags_json, i32::from(verified)],
        )?;
        Ok(n > 0)
    }

    pub fn delete_poa(&self, poa_id: i64) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        Ok(conn.execute("DELETE FROM power_of_attorneys WHERE id = ?1", params![poa_id])? > 0)
    }
}
