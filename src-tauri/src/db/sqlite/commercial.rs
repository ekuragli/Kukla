use anyhow::{Context, Result};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::core::commercial::enforcement_lifecycle::EnforcementFileInput;

use super::MetadataDb;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnforcementFileRow {
    pub id: i64,
    pub folder_id: i64,
    pub input: EnforcementFileInput,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnforcementPaymentRow {
    pub id: i64,
    pub file_id: i64,
    pub payment_date: String,
    pub amount_tl: f64,
    pub note: String,
    pub created_at: String,
}

pub(super) fn init_commercial_tables(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS enforcement_files (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            folder_id INTEGER NOT NULL,
            file_no TEXT NOT NULL,
            debtor_name TEXT NOT NULL,
            tracking_kind TEXT NOT NULL DEFAULT 'ilamsiz',
            stage TEXT NOT NULL DEFAULT 'takip_acildi',
            principal_tl REAL NOT NULL,
            opening_interest_tl REAL NOT NULL DEFAULT 0,
            expenses_and_fees_tl REAL NOT NULL DEFAULT 0,
            annual_interest_percent REAL NOT NULL DEFAULT 24,
            tracking_date TEXT NOT NULL,
            service_date TEXT,
            objection_date TEXT,
            seizure_date TEXT,
            third_party_notice_date TEXT,
            has_salary_garnishment INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now')),
            FOREIGN KEY (folder_id) REFERENCES case_folders(id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_enforcement_files_folder ON enforcement_files(folder_id);

        CREATE TABLE IF NOT EXISTS enforcement_payments (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            file_id INTEGER NOT NULL,
            payment_date TEXT NOT NULL,
            amount_tl REAL NOT NULL,
            note TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            FOREIGN KEY (file_id) REFERENCES enforcement_files(id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_enforcement_payments_file ON enforcement_payments(file_id);
        ",
    )
    .context("İcra takip tabloları oluşturulamadı")?;
    Ok(())
}

impl MetadataDb {
    pub fn upsert_enforcement_file(
        &self,
        folder_id: i64,
        file_id: Option<i64>,
        input: &EnforcementFileInput,
    ) -> Result<i64> {
        let conn = self.conn.lock().unwrap();
        if let Some(id) = file_id {
            conn.execute(
                "UPDATE enforcement_files SET
                    file_no=?1, debtor_name=?2, tracking_kind=?3, stage=?4, principal_tl=?5,
                    opening_interest_tl=?6, expenses_and_fees_tl=?7, annual_interest_percent=?8,
                    tracking_date=?9, service_date=?10, objection_date=?11, seizure_date=?12,
                    third_party_notice_date=?13, has_salary_garnishment=?14, updated_at=datetime('now')
                 WHERE id=?15 AND folder_id=?16",
                params![
                    input.file_no.trim(),
                    input.debtor_name.trim(),
                    input.tracking_kind.trim(),
                    input.stage.trim(),
                    input.principal_tl,
                    input.opening_interest_tl,
                    input.expenses_and_fees_tl,
                    input.annual_interest_percent,
                    input.tracking_date.trim(),
                    input.service_date.as_deref(),
                    input.objection_date.as_deref(),
                    input.seizure_date.as_deref(),
                    input.third_party_notice_date.as_deref(),
                    i32::from(input.has_salary_garnishment),
                    id,
                    folder_id,
                ],
            )?;
            Ok(id)
        } else {
            conn.execute(
                "INSERT INTO enforcement_files (
                    folder_id, file_no, debtor_name, tracking_kind, stage, principal_tl,
                    opening_interest_tl, expenses_and_fees_tl, annual_interest_percent,
                    tracking_date, service_date, objection_date, seizure_date,
                    third_party_notice_date, has_salary_garnishment
                 ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
                params![
                    folder_id,
                    input.file_no.trim(),
                    input.debtor_name.trim(),
                    input.tracking_kind.trim(),
                    input.stage.trim(),
                    input.principal_tl,
                    input.opening_interest_tl,
                    input.expenses_and_fees_tl,
                    input.annual_interest_percent,
                    input.tracking_date.trim(),
                    input.service_date.as_deref(),
                    input.objection_date.as_deref(),
                    input.seizure_date.as_deref(),
                    input.third_party_notice_date.as_deref(),
                    i32::from(input.has_salary_garnishment),
                ],
            )?;
            Ok(conn.last_insert_rowid())
        }
    }

    pub fn list_enforcement_files(&self, folder_id: i64) -> Result<Vec<EnforcementFileRow>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, folder_id, file_no, debtor_name, tracking_kind, stage, principal_tl,
                    opening_interest_tl, expenses_and_fees_tl, annual_interest_percent,
                    tracking_date, service_date, objection_date, seizure_date,
                    third_party_notice_date, has_salary_garnishment, created_at, updated_at
             FROM enforcement_files WHERE folder_id=?1 ORDER BY id DESC",
        )?;
        let rows = stmt.query_map(params![folder_id], map_enforcement_row)?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .context("İcra dosyaları okunamadı")
    }

    pub fn get_enforcement_file(&self, file_id: i64) -> Result<Option<EnforcementFileRow>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, folder_id, file_no, debtor_name, tracking_kind, stage, principal_tl,
                    opening_interest_tl, expenses_and_fees_tl, annual_interest_percent,
                    tracking_date, service_date, objection_date, seizure_date,
                    third_party_notice_date, has_salary_garnishment, created_at, updated_at
             FROM enforcement_files WHERE id=?1",
        )?;
        let mut rows = stmt.query_map(params![file_id], map_enforcement_row)?;
        match rows.next() {
            Some(r) => Ok(Some(r?)),
            None => Ok(None),
        }
    }

    pub fn delete_enforcement_file(&self, file_id: i64) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM enforcement_files WHERE id=?1", params![file_id])?;
        Ok(())
    }

    pub fn add_enforcement_payment(
        &self,
        file_id: i64,
        payment_date: &str,
        amount_tl: f64,
        note: &str,
    ) -> Result<i64> {
        if !amount_tl.is_finite() || amount_tl <= 0.0 {
            anyhow::bail!("Ödeme tutarı pozitif olmalıdır.");
        }
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO enforcement_payments (file_id, payment_date, amount_tl, note) VALUES (?1,?2,?3,?4)",
            params![file_id, payment_date.trim(), amount_tl, note.trim()],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn list_enforcement_payments(&self, file_id: i64) -> Result<Vec<EnforcementPaymentRow>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, file_id, payment_date, amount_tl, note, created_at
             FROM enforcement_payments WHERE file_id=?1 ORDER BY payment_date ASC, id ASC",
        )?;
        let rows = stmt.query_map(params![file_id], |r| {
            Ok(EnforcementPaymentRow {
                id: r.get(0)?,
                file_id: r.get(1)?,
                payment_date: r.get(2)?,
                amount_tl: r.get(3)?,
                note: r.get(4)?,
                created_at: r.get(5)?,
            })
        })?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .context("İcra ödemeleri okunamadı")
    }
}

fn map_enforcement_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<EnforcementFileRow> {
    Ok(EnforcementFileRow {
        id: r.get(0)?,
        folder_id: r.get(1)?,
        input: EnforcementFileInput {
            file_no: r.get(2)?,
            debtor_name: r.get(3)?,
            tracking_kind: r.get(4)?,
            stage: r.get(5)?,
            principal_tl: r.get(6)?,
            opening_interest_tl: r.get(7)?,
            expenses_and_fees_tl: r.get(8)?,
            annual_interest_percent: r.get(9)?,
            tracking_date: r.get(10)?,
            service_date: r.get(11)?,
            objection_date: r.get(12)?,
            seizure_date: r.get(13)?,
            third_party_notice_date: r.get(14)?,
            has_salary_garnishment: r.get::<_, i32>(15)? != 0,
        },
        created_at: r.get(16)?,
        updated_at: r.get(17)?,
    })
}
