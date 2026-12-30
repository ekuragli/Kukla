mod cases;
mod cases_types;
pub mod cipher;
mod chat_secrets;
mod commercial;
mod decisions;
mod fts;
mod legal_intel;
mod litigation;
mod office;
mod practice;
mod practice_parties;

pub use commercial::{EnforcementFileRow, EnforcementPaymentRow};
pub use fts::{CachedDocumentInput, CachedDocumentMeta, FtsSearchHit};
pub use legal_intel::{PrecedentAlert, PrecedentAlertInput};
pub use litigation::{CaseClaimRow, HearingOutcomeRow};
pub use practice::{CaseDocRecord, CaseDocSearchHit, PendingDirective};
pub use practice_parties::PoaRecord;

pub use cases_types::{
    CaseDeadline, CaseDeadlineInput, CaseDecisionInput, CaseDecisionLink, CaseFolder,
    CaseFolderInput,
};
pub use office::{
    CaseExpense, CaseExpenseInput, CaseExpenseSummary, LegalSnippet, LegalSnippetInput,
};

use anyhow::{Context, Result};
use chrono::{DateTime, NaiveDateTime, Utc};
use rusqlite::{params, Connection};
use std::path::Path;
use std::sync::Mutex;

use crate::models::{AppSettings, Case, NewCase, SearchHistory};

pub struct MetadataDb {
    pub(super) conn: Mutex<Connection>,
}

impl MetadataDb {
    pub fn connect(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).context("Veritabanı dizini oluşturulamadı")?;
        }

        let conn = Connection::open(path).context("Failed to open SQLite database")?;

        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")
            .context("Failed to set PRAGMA")?;

        let db = MetadataDb {
            conn: Mutex::new(conn),
        };
        db.initialize_tables()?;
        Ok(db)
    }

    pub fn connect_memory() -> Result<Self> {
        let conn = Connection::open_in_memory().context("Bellek içi veritabanı açılamadı")?;

        conn.execute_batch("PRAGMA foreign_keys=ON;")
            .context("Failed to set PRAGMA")?;

        let db = MetadataDb {
            conn: Mutex::new(conn),
        };
        db.initialize_tables()?;
        Ok(db)
    }

    pub fn checkpoint(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
            .context("WAL checkpoint başarısız")?;
        Ok(())
    }

    pub fn quick_check(&self) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let status: String = conn.query_row("PRAGMA quick_check(1);", [], |r| r.get(0))?;
        Ok(status.eq_ignore_ascii_case("ok"))
    }

    pub fn verify_sqlite_file(path: &Path) -> bool {
        if !path.is_file() {
            return false;
        }
        let Ok(conn) = Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
        ) else {
            return false;
        };
        conn.query_row("PRAGMA quick_check(1);", [], |r| r.get::<_, String>(0))
            .map(|s| s.eq_ignore_ascii_case("ok"))
            .unwrap_or(false)
    }

    pub fn verify_sqlite_file_with_key(path: &Path, key: &[u8; 32]) -> bool {
        cipher::opens_with_key(path, key) || Self::verify_sqlite_file(path)
    }

    fn initialize_tables(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS app_settings (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                settings_json TEXT NOT NULL,
                password_hash TEXT,
                updated_at TEXT DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS cases (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                query_text TEXT NOT NULL,
                created_at TEXT DEFAULT (datetime('now')),
                updated_at TEXT,
                pdf_path TEXT,
                pdf_hash TEXT,
                status TEXT DEFAULT 'active'
            );

            CREATE TABLE IF NOT EXISTS decisions (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                case_id INTEGER,
                source TEXT NOT NULL,
                esas_no TEXT,
                karar_no TEXT,
                karar_tarihi TEXT,
                daire TEXT,
                summary TEXT,
                ratio_decidendi TEXT,
                full_text_path TEXT,
                similarity_score REAL,
                created_at TEXT DEFAULT (datetime('now')),
                FOREIGN KEY (case_id) REFERENCES cases(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS search_history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                case_id INTEGER,
                query_text TEXT NOT NULL,
                result_count INTEGER DEFAULT 0,
                created_at TEXT DEFAULT (datetime('now')),
                FOREIGN KEY (case_id) REFERENCES cases(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS audit_logs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                event_type TEXT NOT NULL,
                event_details TEXT,
                created_at TEXT DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS llm_summaries (
                decision_id INTEGER PRIMARY KEY,
                context_hash TEXT NOT NULL,
                payload TEXT NOT NULL,
                created_at TEXT DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS chat_sessions (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL,
                opencode_session_id TEXT,
                model TEXT,
                allow_external INTEGER NOT NULL DEFAULT 0,
                created_at TEXT DEFAULT (datetime('now')),
                updated_at TEXT DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS chat_messages (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                session_id INTEGER NOT NULL,
                role TEXT NOT NULL,
                content TEXT NOT NULL,
                sources_json TEXT,
                created_at TEXT DEFAULT (datetime('now')),
                FOREIGN KEY (session_id) REFERENCES chat_sessions(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS ai_secrets (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                web_search_api_key TEXT,
                cloud_api_key TEXT,
                updated_at TEXT DEFAULT (datetime('now'))
            );

            CREATE INDEX IF NOT EXISTS idx_cases_status ON cases(status);
            CREATE INDEX IF NOT EXISTS idx_cases_created_at ON cases(created_at);
            CREATE INDEX IF NOT EXISTS idx_decisions_case_id ON decisions(case_id);
            CREATE INDEX IF NOT EXISTS idx_decisions_source ON decisions(source);
            CREATE INDEX IF NOT EXISTS idx_decisions_similarity ON decisions(similarity_score);
            CREATE INDEX IF NOT EXISTS idx_audit_logs_event ON audit_logs(event_type);
            CREATE INDEX IF NOT EXISTS idx_chat_sessions_updated_at ON chat_sessions(updated_at DESC);
            CREATE INDEX IF NOT EXISTS idx_chat_messages_session ON chat_messages(session_id, id);
            ",
        )
        .context("Failed to initialize database tables")?;

        cases::init_case_workspace_tables(&conn)?;
        office::init_office_tables(&conn)?;
        fts::init_fts_tables(&conn)?;
        legal_intel::init_legal_intel_tables(&conn)?;
        practice::init_practice_tables(&conn)?;
        litigation::init_litigation_tables(&conn)?;
        commercial::init_commercial_tables(&conn)?;

        Ok(())
    }

    pub fn get_settings(&self) -> Result<AppSettings> {
        let conn = self.conn.lock().unwrap();
        let result: Result<String, _> = conn.query_row(
            "SELECT settings_json FROM app_settings WHERE id = 1",
            [],
            |row| row.get(0),
        );

        match result {
            Ok(json_str) => {
                let settings: AppSettings = serde_json::from_str(&json_str).unwrap_or_default();
                Ok(settings)
            }
            Err(rusqlite::Error::QueryReturnedNoRows) => {
                let settings = AppSettings::default();
                let json_str = serde_json::to_string(&settings)?;
                conn.execute(
                    "INSERT INTO app_settings (id, settings_json) VALUES (1, ?1)",
                    params![json_str],
                )?;
                Ok(settings)
            }
            Err(e) => Err(e).context("Failed to read settings"),
        }
    }

    pub fn update_settings(&self, settings: &AppSettings) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let json_str = serde_json::to_string(settings)?;
        conn.execute(
            "INSERT INTO app_settings (id, settings_json, updated_at) VALUES (1, ?1, datetime('now'))
             ON CONFLICT(id) DO UPDATE SET settings_json = ?1, updated_at = datetime('now')",
            params![json_str],
        )?;
        Ok(())
    }

    /// Aynı karar + aynı bağlam için önbelleğe alınmış YZ özetini okur.
    pub fn get_llm_summary(&self, decision_id: i64, context_hash: &str) -> Result<Option<String>> {
        let conn = self.conn.lock().unwrap();
        let result: Result<String, _> = conn.query_row(
            "SELECT payload FROM llm_summaries WHERE decision_id = ?1 AND context_hash = ?2",
            params![decision_id, context_hash],
            |row| row.get(0),
        );
        match result {
            Ok(payload) => Ok(Some(payload)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e).context("Failed to read llm summary cache"),
        }
    }

    /// YZ özetini önbelleğe yazar (aynı karar tekrar özetlenirse anında döner).
    pub fn set_llm_summary(&self, decision_id: i64, context_hash: &str, payload: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO llm_summaries (decision_id, context_hash, payload) VALUES (?1, ?2, ?3)
             ON CONFLICT(decision_id) DO UPDATE SET context_hash = ?2, payload = ?3, created_at = datetime('now')",
            params![decision_id, context_hash, payload],
        )?;
        Ok(())
    }

    pub fn set_password_hash(&self, hash: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO app_settings (id, settings_json, password_hash) VALUES (1, ?1, ?2)
             ON CONFLICT(id) DO UPDATE SET password_hash = ?2",
            params![serde_json::to_string(&AppSettings::default())?, hash],
        )?;
        Ok(())
    }

    pub fn get_password_hash(&self) -> Result<Option<String>> {
        let conn = self.conn.lock().unwrap();
        let result: Result<String, _> = conn.query_row(
            "SELECT password_hash FROM app_settings WHERE id = 1",
            [],
            |row| row.get(0),
        );
        match result {
            Ok(hash) => Ok(Some(hash)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e).context("Failed to read password hash"),
        }
    }

    pub fn insert_case(&self, new_case: &NewCase) -> Result<i64> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO cases (query_text, pdf_path, pdf_hash) VALUES (?1, ?2, ?3)",
            params![new_case.query_text, new_case.pdf_path, new_case.pdf_hash],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn get_case(&self, case_id: i64) -> Result<Option<Case>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, query_text, created_at, updated_at, pdf_path, pdf_hash, status FROM cases WHERE id = ?1",
        )?;

        let mut rows = stmt.query_map(params![case_id], |row| {
            let created: String = row.get(2)?;
            let updated: Option<String> = row.get(3)?;
            Ok(Case {
                id: row.get(0)?,
                query_text: row.get(1)?,
                created_at: parse_sqlite_datetime(&created),
                updated_at: updated
                    .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
                    .map(|d| d.with_timezone(&Utc)),
                pdf_path: row.get(4)?,
                pdf_hash: row.get(5)?,
                status: row.get(6)?,
            })
        })?;

        match rows.next() {
            Some(Ok(case)) => Ok(Some(case)),
            Some(Err(e)) => Err(e).context("Failed to read case"),
            None => Ok(None),
        }
    }

    pub fn get_search_history(&self, limit: u32) -> Result<Vec<SearchHistory>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, case_id, query_text, result_count, created_at
             FROM search_history ORDER BY created_at DESC LIMIT ?1",
        )?;

        let rows = stmt.query_map(params![limit], |row| {
            let created: String = row.get(4)?;
            Ok(SearchHistory {
                id: row.get(0)?,
                case_id: row.get(1)?,
                query_text: row.get(2)?,
                result_count: row.get(3)?,
                created_at: parse_sqlite_datetime(&created),
            })
        })?;

        let mut history = Vec::new();
        for row in rows {
            history.push(row?);
        }
        Ok(history)
    }

    pub fn insert_search_history(&self, case_id: Option<i64>, query: &str, result_count: i32) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO search_history (case_id, query_text, result_count) VALUES (?1, ?2, ?3)",
            params![case_id, query, result_count],
        )?;
        Ok(())
    }

    pub fn clear_search_history(&self) -> Result<u64> {
        let conn = self.conn.lock().unwrap();
        let deleted = conn.execute("DELETE FROM search_history", [])?;
        Ok(deleted as u64)
    }

    pub fn insert_audit_log(&self, event_type: &str, details: Option<&str>) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO audit_logs (event_type, event_details) VALUES (?1, ?2)",
            params![event_type, details],
        )?;
        Ok(())
    }

    pub fn delete_case(&self, case_id: i64) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM cases WHERE id = ?1", params![case_id])?;
        Ok(())
    }
}

/// SQLite'in ürettisi hem `YYYY-MM-DD HH:MM:SS` hem RFC3339 biçimini kapsar.
pub(super) fn parse_sqlite_datetime(value: &str) -> DateTime<Utc> {
    if let Ok(parsed) = DateTime::parse_from_rfc3339(value) {
        return parsed.with_timezone(&Utc);
    }
    NaiveDateTime::parse_from_str(value, "%Y-%m-%d %H:%M:%S")
        .map(|naive| DateTime::from_naive_utc_and_offset(naive, Utc))
        .unwrap_or_else(|_| Utc::now())
}
