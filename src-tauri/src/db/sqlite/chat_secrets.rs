use anyhow::{Context, Result};
use rusqlite::params;

use crate::models::{AiSecrets, ChatMessage, ChatSession};

use super::{parse_sqlite_datetime, MetadataDb};

impl MetadataDb {
    // ---- Chat ----

    pub fn create_chat_session(&self, title: &str, allow_external: bool) -> Result<i64> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO chat_sessions (title, allow_external) VALUES (?1, ?2)",
            params![title, allow_external as i32],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn list_chat_sessions(&self) -> Result<Vec<ChatSession>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT s.id, s.title, s.opencode_session_id, s.model, s.allow_external,
                    s.created_at, s.updated_at,
                    (SELECT COUNT(*) FROM chat_messages m WHERE m.session_id = s.id)
             FROM chat_sessions s
             ORDER BY s.updated_at DESC, s.id DESC",
        )?;

        let rows = stmt.query_map([], |row| {
            let created: String = row.get(5)?;
            let updated: Option<String> = row.get(6)?;
            Ok(ChatSession {
                id: row.get(0)?,
                title: row.get(1)?,
                opencode_session_id: row.get(2)?,
                model: row.get(3)?,
                allow_external: row.get::<_, i64>(4)? != 0,
                created_at: parse_sqlite_datetime(&created),
                updated_at: updated.as_deref().map(parse_sqlite_datetime),
                message_count: row.get(7)?,
            })
        })?;

        let mut sessions = Vec::new();
        for row in rows {
            sessions.push(row?);
        }
        Ok(sessions)
    }

    pub fn get_chat_session(&self, session_id: i64) -> Result<Option<ChatSession>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, title, opencode_session_id, model, allow_external, created_at, updated_at
             FROM chat_sessions WHERE id = ?1",
        )?;

        let mut rows = stmt.query_map(params![session_id], |row| {
            let created: String = row.get(5)?;
            let updated: Option<String> = row.get(6)?;
            Ok(ChatSession {
                id: row.get(0)?,
                title: row.get(1)?,
                opencode_session_id: row.get(2)?,
                model: row.get(3)?,
                allow_external: row.get::<_, i64>(4)? != 0,
                created_at: parse_sqlite_datetime(&created),
                updated_at: updated.as_deref().map(parse_sqlite_datetime),
                message_count: 0,
            })
        })?;

        match rows.next() {
            Some(Ok(session)) => Ok(Some(session)),
            Some(Err(e)) => Err(e).context("Failed to read chat session"),
            None => Ok(None),
        }
    }

    pub fn append_chat_message(
        &self,
        session_id: i64,
        role: &str,
        content: &str,
        sources_json: Option<&str>,
    ) -> Result<i64> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO chat_messages (session_id, role, content, sources_json) VALUES (?1, ?2, ?3, ?4)",
            params![session_id, role, content, sources_json],
        )?;
        let message_id = conn.last_insert_rowid();
        conn.execute(
            "UPDATE chat_sessions SET updated_at = datetime('now') WHERE id = ?1",
            params![session_id],
        )?;
        Ok(message_id)
    }

    pub fn list_chat_messages(&self, session_id: i64) -> Result<Vec<ChatMessage>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, session_id, role, content, sources_json, created_at
             FROM chat_messages WHERE session_id = ?1 ORDER BY id ASC",
        )?;

        let rows = stmt.query_map(params![session_id], |row| {
            let created: String = row.get(5)?;
            Ok(ChatMessage {
                id: row.get(0)?,
                session_id: row.get(1)?,
                role: row.get(2)?,
                content: row.get(3)?,
                sources_json: row.get(4)?,
                created_at: parse_sqlite_datetime(&created),
            })
        })?;

        let mut messages = Vec::new();
        for row in rows {
            messages.push(row?);
        }
        Ok(messages)
    }

    pub fn delete_chat_session(&self, session_id: i64) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM chat_messages WHERE session_id = ?1",
            params![session_id],
        )?;
        let affected = conn.execute(
            "DELETE FROM chat_sessions WHERE id = ?1",
            params![session_id],
        )?;
        Ok(affected > 0)
    }

    /// Oturumun opencode kimliğini/modelini günceller (çok turlu süreklilik için).
    pub fn set_chat_session_opencode(
        &self,
        session_id: i64,
        model: Option<&str>,
        opencode_session_id: Option<&str>,
    ) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE chat_sessions SET model = ?2, opencode_session_id = ?3, updated_at = datetime('now')
             WHERE id = ?1",
            params![session_id, model, opencode_session_id],
        )?;
        Ok(())
    }

    pub fn set_chat_session_title(&self, session_id: i64, title: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE chat_sessions SET title = ?2 WHERE id = ?1",
            params![session_id, title],
        )?;
        Ok(())
    }

    pub fn set_chat_session_external(&self, session_id: i64, allow_external: bool) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE chat_sessions SET allow_external = ?2, updated_at = datetime('now') WHERE id = ?1",
            params![session_id, allow_external as i32],
        )?;
        Ok(())
    }

    // ---- Gizli YZ anahtarları (API anahtarları; şifreli veritabanında) ----

    pub fn get_ai_secrets(&self) -> Result<AiSecrets> {
        let conn = self.conn.lock().unwrap();
        let result: Result<(Option<String>, Option<String>), _> = conn.query_row(
            "SELECT web_search_api_key, cloud_api_key FROM ai_secrets WHERE id = 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        );

        match result {
            Ok((web_search_api_key, cloud_api_key)) => Ok(AiSecrets {
                web_search_api_key,
                cloud_api_key,
            }),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(AiSecrets::default()),
            Err(e) => Err(e).context("Failed to read ai secrets"),
        }
    }

    /// Web arama anahtarını yazar; `None`/boş değer anahtarı siler.
    pub fn set_web_search_api_key(&self, key: Option<&str>) -> Result<()> {
        let value = key.map(str::trim).filter(|value| !value.is_empty());
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO ai_secrets (id, web_search_api_key) VALUES (1, ?1)
             ON CONFLICT(id) DO UPDATE SET web_search_api_key = ?1, updated_at = datetime('now')",
            params![value],
        )?;
        Ok(())
    }

    /// Bulut sağlayıcı anahtarını yazar; `None`/boş değer anahtarı siler.
    pub fn set_cloud_api_key(&self, key: Option<&str>) -> Result<()> {
        let value = key.map(str::trim).filter(|value| !value.is_empty());
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO ai_secrets (id, cloud_api_key) VALUES (1, ?1)
             ON CONFLICT(id) DO UPDATE SET cloud_api_key = ?1, updated_at = datetime('now')",
            params![value],
        )?;
        Ok(())
    }
}
