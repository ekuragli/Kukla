use anyhow::{Context, Result};
use rusqlite::{params, Connection};

use super::cases_types::{
    CaseDeadline, CaseDeadlineInput, CaseDecisionInput, CaseDecisionLink, CaseFolder,
    CaseFolderInput,
};
use super::MetadataDb;

pub(super) fn init_case_workspace_tables(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS case_folders (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL,
            client_name TEXT NOT NULL DEFAULT '',
            court_info TEXT NOT NULL DEFAULT '',
            esas_no TEXT NOT NULL DEFAULT '',
            tags TEXT NOT NULL DEFAULT '',
            notes TEXT NOT NULL DEFAULT '',
            status TEXT NOT NULL DEFAULT 'acik',
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        );

        CREATE TABLE IF NOT EXISTS case_decisions (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            folder_id INTEGER NOT NULL,
            decision_key TEXT NOT NULL,
            source TEXT NOT NULL DEFAULT '',
            daire TEXT NOT NULL DEFAULT '',
            esas_no TEXT NOT NULL DEFAULT '',
            karar_no TEXT NOT NULL DEFAULT '',
            karar_tarihi TEXT NOT NULL DEFAULT '',
            snippet TEXT NOT NULL DEFAULT '',
            full_text TEXT NOT NULL DEFAULT '',
            stance TEXT NOT NULL DEFAULT 'notr' CHECK (stance IN ('lehe', 'aleyhe', 'notr')),
            note TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            UNIQUE(folder_id, decision_key),
            FOREIGN KEY (folder_id) REFERENCES case_folders(id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS case_deadlines (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            folder_id INTEGER NOT NULL,
            title TEXT NOT NULL,
            due_date TEXT NOT NULL,
            kind TEXT NOT NULL DEFAULT 'diger' CHECK (kind IN ('durusma', 'kesin_sure', 'istinaf', 'temyiz', 'diger')),
            note TEXT NOT NULL DEFAULT '',
            done INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            FOREIGN KEY (folder_id) REFERENCES case_folders(id) ON DELETE CASCADE
        );

        CREATE INDEX IF NOT EXISTS idx_case_decisions_folder ON case_decisions(folder_id);
        CREATE INDEX IF NOT EXISTS idx_case_deadlines_due ON case_deadlines(due_date, done);
        ",
    )
    .context("Dava çalışma alanı tabloları oluşturulamadı")?;
    Ok(())
}

fn validate_stance(stance: &str) -> Result<&str> {
    match stance {
        "lehe" | "aleyhe" | "notr" => Ok(stance),
        _ => anyhow::bail!("Geçersiz karar yönü: {}", stance),
    }
}

fn validate_deadline_kind(kind: &str) -> Result<&str> {
    match kind {
        "durusma" | "kesin_sure" | "istinaf" | "temyiz" | "diger" => Ok(kind),
        _ => anyhow::bail!("Geçersiz süre türü: {}", kind),
    }
}

impl MetadataDb {
    pub fn list_case_folders(&self) -> Result<Vec<CaseFolder>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT f.id, f.title, f.client_name, f.court_info, f.esas_no, f.tags, f.notes,
                    f.status, f.created_at, f.updated_at,
                    (SELECT COUNT(*) FROM case_decisions d WHERE d.folder_id = f.id),
                    (SELECT COUNT(*) FROM case_deadlines dl WHERE dl.folder_id = f.id AND dl.done = 0)
             FROM case_folders f
             ORDER BY f.updated_at DESC, f.id DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(CaseFolder {
                id: row.get(0)?,
                title: row.get(1)?,
                client_name: row.get(2)?,
                court_info: row.get(3)?,
                esas_no: row.get(4)?,
                tags: row.get(5)?,
                notes: row.get(6)?,
                status: row.get(7)?,
                created_at: row.get(8)?,
                updated_at: row.get(9)?,
                decision_count: row.get(10)?,
                deadline_count: row.get(11)?,
            })
        })?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .context("Dava dosyaları okunamadı")
    }

    pub fn create_case_folder(&self, input: &CaseFolderInput) -> Result<i64> {
        let title = input.title.trim();
        if title.is_empty() {
            anyhow::bail!("Dosya başlığı boş olamaz.");
        }
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO case_folders (title, client_name, court_info, esas_no, tags, notes, status)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                title,
                input.client_name.trim(),
                input.court_info.trim(),
                input.esas_no.trim(),
                input.tags.trim(),
                input.notes.trim(),
                if input.status.trim().is_empty() { "acik" } else { input.status.trim() },
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn update_case_folder(&self, id: i64, input: &CaseFolderInput) -> Result<()> {
        let title = input.title.trim();
        if title.is_empty() {
            anyhow::bail!("Dosya başlığı boş olamaz.");
        }
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE case_folders
             SET title = ?1, client_name = ?2, court_info = ?3, esas_no = ?4,
                 tags = ?5, notes = ?6, status = ?7, updated_at = datetime('now')
             WHERE id = ?8",
            params![
                title,
                input.client_name.trim(),
                input.court_info.trim(),
                input.esas_no.trim(),
                input.tags.trim(),
                input.notes.trim(),
                if input.status.trim().is_empty() { "acik" } else { input.status.trim() },
                id,
            ],
        )?;
        Ok(())
    }

    pub fn delete_case_folder(&self, id: i64) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM case_folders WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn attach_case_decision(&self, input: &CaseDecisionInput) -> Result<i64> {
        let stance = validate_stance(input.stance.trim())?;
        let key = input.decision_key.trim();
        if key.is_empty() {
            anyhow::bail!("Karar anahtarı boş olamaz.");
        }
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO case_decisions
                (folder_id, decision_key, source, daire, esas_no, karar_no, karar_tarihi, snippet, full_text, stance, note)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT(folder_id, decision_key) DO UPDATE SET
                stance = excluded.stance,
                note = excluded.note,
                full_text = CASE WHEN excluded.full_text <> '' THEN excluded.full_text ELSE case_decisions.full_text END",
            params![
                input.folder_id,
                key,
                input.source.trim(),
                input.daire.trim(),
                input.esas_no.trim(),
                input.karar_no.trim(),
                input.karar_tarihi.trim(),
                input.snippet.trim(),
                input.full_text.trim(),
                stance,
                input.note.trim(),
            ],
        )?;
        conn.execute(
            "UPDATE case_folders SET updated_at = datetime('now') WHERE id = ?1",
            params![input.folder_id],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn list_case_decisions(&self, folder_id: i64) -> Result<Vec<CaseDecisionLink>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, folder_id, decision_key, source, daire, esas_no, karar_no, karar_tarihi,
                    snippet, full_text, stance, note, created_at
             FROM case_decisions
             WHERE folder_id = ?1
             ORDER BY created_at DESC, id DESC",
        )?;
        let rows = stmt.query_map(params![folder_id], |row| {
            Ok(CaseDecisionLink {
                id: row.get(0)?,
                folder_id: row.get(1)?,
                decision_key: row.get(2)?,
                source: row.get(3)?,
                daire: row.get(4)?,
                esas_no: row.get(5)?,
                karar_no: row.get(6)?,
                karar_tarihi: row.get(7)?,
                snippet: row.get(8)?,
                full_text: row.get(9)?,
                stance: row.get(10)?,
                note: row.get(11)?,
                created_at: row.get(12)?,
            })
        })?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .context("Dosyaya ekli kararlar okunamadı")
    }

    pub fn update_case_decision_meta(&self, id: i64, stance: &str, note: &str) -> Result<()> {
        let stance = validate_stance(stance.trim())?;
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE case_decisions SET stance = ?1, note = ?2 WHERE id = ?3",
            params![stance, note.trim(), id],
        )?;
        Ok(())
    }

    pub fn delete_case_decision(&self, id: i64) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM case_decisions WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn add_case_deadline(&self, input: &CaseDeadlineInput) -> Result<i64> {
        let title = input.title.trim();
        let due_date = input.due_date.trim();
        if title.is_empty() || due_date.is_empty() {
            anyhow::bail!("Süre başlığı ve tarihi zorunludur.");
        }
        let kind = validate_deadline_kind(input.kind.trim())?;
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO case_deadlines (folder_id, title, due_date, kind, note)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![input.folder_id, title, due_date, kind, input.note.trim()],
        )?;
        conn.execute(
            "UPDATE case_folders SET updated_at = datetime('now') WHERE id = ?1",
            params![input.folder_id],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn list_case_deadlines(&self, folder_id: i64) -> Result<Vec<CaseDeadline>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT dl.id, dl.folder_id, f.title, dl.title, dl.due_date, dl.kind, dl.note, dl.done, dl.created_at
             FROM case_deadlines dl
             JOIN case_folders f ON f.id = dl.folder_id
             WHERE dl.folder_id = ?1
             ORDER BY dl.done ASC, dl.due_date ASC",
        )?;
        let rows = stmt.query_map(params![folder_id], map_deadline)?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .context("Dosya süreleri okunamadı")
    }

    pub fn list_upcoming_deadlines(&self, within_days: i64) -> Result<Vec<CaseDeadline>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT dl.id, dl.folder_id, f.title, dl.title, dl.due_date, dl.kind, dl.note, dl.done, dl.created_at
             FROM case_deadlines dl
             JOIN case_folders f ON f.id = dl.folder_id
             WHERE dl.done = 0 AND date(dl.due_date) <= date('now', '+' || ?1 || ' days')
             ORDER BY dl.due_date ASC
             LIMIT 20",
        )?;
        let rows = stmt.query_map(params![within_days.max(0)], map_deadline)?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .context("Yaklaşan süreler okunamadı")
    }

    pub fn list_open_deadlines(&self) -> Result<Vec<CaseDeadline>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT dl.id, dl.folder_id, f.title, dl.title, dl.due_date, dl.kind, dl.note, dl.done, dl.created_at
             FROM case_deadlines dl
             JOIN case_folders f ON f.id = dl.folder_id
             WHERE dl.done = 0
             ORDER BY dl.due_date ASC",
        )?;
        let rows = stmt.query_map([], map_deadline)?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .context("Açık süreler okunamadı")
    }

    pub fn set_case_deadline_done(&self, id: i64, done: bool) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE case_deadlines SET done = ?1 WHERE id = ?2",
            params![i32::from(done), id],
        )?;
        Ok(())
    }

    pub fn delete_case_deadline(&self, id: i64) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM case_deadlines WHERE id = ?1", params![id])?;
        Ok(())
    }
}

fn map_deadline(row: &rusqlite::Row<'_>) -> rusqlite::Result<CaseDeadline> {
    let done: i32 = row.get(7)?;
    Ok(CaseDeadline {
        id: row.get(0)?,
        folder_id: row.get(1)?,
        folder_title: row.get(2)?,
        title: row.get(3)?,
        due_date: row.get(4)?,
        kind: row.get(5)?,
        note: row.get(6)?,
        done: done != 0,
        created_at: row.get(8)?,
    })
}
