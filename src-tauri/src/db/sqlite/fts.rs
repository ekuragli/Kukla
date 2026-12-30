use std::io::{Read, Write};

use anyhow::{Context, Result};
use chrono::Datelike;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use rusqlite::{params, Connection};

use crate::core::rag::hybrid::tr_lowercase;
use crate::core::search::fts_norm::{
    build_fts_ascii_text, build_fts_f6_text, build_fts_folded_text, build_fts_match_expr,
};
use crate::models::DecisionSource;

use super::MetadataDb;

const MAX_CACHED_DOCUMENTS: i64 = 3_000;

#[derive(Debug, Clone)]
pub struct CachedDocumentInput {
    pub doc_key: String,
    pub source: DecisionSource,
    pub external_id: Option<String>,
    pub canonical_key: Option<String>,
    pub daire: Option<String>,
    pub esas_no: Option<String>,
    pub karar_no: Option<String>,
    pub karar_tarihi: Option<chrono::NaiveDate>,
    pub authority_tier: String,
    pub outcome_tag: String,
    pub outcome_label: String,
    pub outcome_quote: Option<String>,
    pub has_dissent: bool,
    pub statutes: Vec<String>,
    pub full_text: String,
}

#[derive(Debug, Clone)]
pub struct CachedDocumentMeta {
    pub doc_key: String,
    pub source: DecisionSource,
    pub external_id: Option<String>,
    pub canonical_key: Option<String>,
    pub daire: Option<String>,
    pub esas_no: Option<String>,
    pub karar_no: Option<String>,
    pub karar_tarihi: Option<chrono::NaiveDate>,
    pub authority_tier: String,
    pub outcome_tag: String,
    pub outcome_label: String,
    pub outcome_quote: Option<String>,
    pub has_dissent: bool,
    pub statutes: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct FtsSearchHit {
    pub meta: CachedDocumentMeta,
    pub score: f64,
    pub snippet: String,
}

pub(super) fn init_fts_tables(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS decision_documents (
            doc_key TEXT PRIMARY KEY,
            source TEXT NOT NULL,
            external_id TEXT,
            canonical_key TEXT,
            daire TEXT,
            esas_no TEXT,
            karar_no TEXT,
            karar_tarihi TEXT,
            authority_tier TEXT NOT NULL DEFAULT 'daire',
            outcome_tag TEXT NOT NULL DEFAULT 'belirsiz',
            outcome_label TEXT NOT NULL DEFAULT 'Belirsiz',
            outcome_quote TEXT,
            has_dissent INTEGER NOT NULL DEFAULT 0,
            statutes_json TEXT NOT NULL DEFAULT '[]',
            text_zlib BLOB NOT NULL,
            fetched_at TEXT NOT NULL DEFAULT (datetime('now')),
            last_accessed_at TEXT NOT NULL DEFAULT (datetime('now'))
        );

        CREATE INDEX IF NOT EXISTS idx_decision_documents_canonical ON decision_documents(canonical_key);
        CREATE INDEX IF NOT EXISTS idx_decision_documents_accessed ON decision_documents(last_accessed_at);

        CREATE VIRTUAL TABLE IF NOT EXISTS decision_fts USING fts5(
            doc_key UNINDEXED,
            citation_statutes,
            text_folded,
            text_f6,
            text_ascii,
            tokenize='unicode61 remove_diacritics 0'
        );
        ",
    )
    .context("FTS5 tabloları oluşturulamadı")?;
    Ok(())
}

pub fn compress_text(text: &str) -> Result<Vec<u8>> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(text.as_bytes()).context("Metin sıkıştırılamadı")?;
    encoder.finish().context("Sıkıştırma tamamlanamadı")
}

pub fn decompress_text(bytes: &[u8]) -> Result<String> {
    let mut decoder = ZlibDecoder::new(bytes);
    let mut out = String::new();
    decoder.read_to_string(&mut out).context("Sıkıştırılmış metin açılamadı")?;
    Ok(out)
}

fn build_citation_statutes(input: &CachedDocumentInput) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(d) = &input.daire {
        parts.push(d.clone());
    }
    if let Some(e) = &input.esas_no {
        parts.push(e.replace('/', " "));
    }
    if let Some(k) = &input.karar_no {
        parts.push(k.replace('/', " "));
    }
    for s in &input.statutes {
        parts.push(s.clone());
    }
    build_fts_folded_text(&parts.join(" "))
}

impl MetadataDb {
    pub fn upsert_cached_document(&self, input: &CachedDocumentInput) -> Result<()> {
        let compressed = compress_text(&input.full_text)?;
        let tarih_str = input.karar_tarihi.map(|d| d.format("%Y-%m-%d").to_string());
        let statutes_json = serde_json::to_string(&input.statutes).unwrap_or_else(|_| "[]".to_string());
        let citation_statutes = build_citation_statutes(input);
        let text_folded = build_fts_folded_text(&input.full_text);
        let text_f6 = build_fts_f6_text(&input.full_text);
        let text_ascii = build_fts_ascii_text(&input.full_text);

        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction().context("FTS işlemi başlatılamadı")?;
        tx.execute(
            "INSERT OR REPLACE INTO decision_documents
             (doc_key, source, external_id, canonical_key, daire, esas_no, karar_no, karar_tarihi,
              authority_tier, outcome_tag, outcome_label, outcome_quote, has_dissent, statutes_json,
              text_zlib, fetched_at, last_accessed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, datetime('now'), datetime('now'))",
            params![
                input.doc_key,
                input.source.as_str(),
                input.external_id,
                input.canonical_key,
                input.daire,
                input.esas_no,
                input.karar_no,
                tarih_str,
                input.authority_tier,
                input.outcome_tag,
                input.outcome_label,
                input.outcome_quote,
                i32::from(input.has_dissent),
                statutes_json,
                compressed,
            ],
        )?;
        tx.execute("DELETE FROM decision_fts WHERE doc_key = ?1", params![input.doc_key])?;
        tx.execute(
            "INSERT INTO decision_fts (doc_key, citation_statutes, text_folded, text_f6, text_ascii)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![input.doc_key, citation_statutes, text_folded, text_f6, text_ascii],
        )?;
        enforce_cache_cap(&tx)?;
        tx.commit().context("FTS işlemi kaydedilemedi")?;
        Ok(())
    }

    pub fn get_cached_document(&self, doc_key: &str) -> Result<Option<(CachedDocumentMeta, String)>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT doc_key, source, external_id, canonical_key, daire, esas_no, karar_no, karar_tarihi,
                    authority_tier, outcome_tag, outcome_label, outcome_quote, has_dissent, statutes_json, text_zlib
             FROM decision_documents WHERE doc_key = ?1",
        )?;
        let mut rows = stmt.query_map(params![doc_key], |row| {
            let meta = map_meta_row(row)?;
            let blob: Vec<u8> = row.get(14)?;
            Ok((meta, blob))
        })?;
        match rows.next() {
            Some(Ok((meta, blob))) => {
                drop(rows);
                drop(stmt);
                let _ = conn.execute(
                    "UPDATE decision_documents SET last_accessed_at = datetime('now') WHERE doc_key = ?1",
                    params![doc_key],
                );
                let text = decompress_text(&blob)?;
                Ok(Some((meta, text)))
            }
            Some(Err(e)) => Err(e).context("Önbellek kararı okunamadı"),
            None => Ok(None),
        }
    }

    pub fn get_cached_meta(
        &self,
        doc_key: Option<&str>,
        canonical_key: Option<&str>,
    ) -> Result<Option<CachedDocumentMeta>> {
        let conn = self.conn.lock().unwrap();
        if let Some(key) = doc_key {
            let mut stmt = conn.prepare(
                "SELECT doc_key, source, external_id, canonical_key, daire, esas_no, karar_no, karar_tarihi,
                        authority_tier, outcome_tag, outcome_label, outcome_quote, has_dissent, statutes_json
                 FROM decision_documents WHERE doc_key = ?1 LIMIT 1",
            )?;
            let mut rows = stmt.query_map(params![key], map_meta_row)?;
            if let Some(Ok(meta)) = rows.next() {
                return Ok(Some(meta));
            }
        }
        if let Some(ckey) = canonical_key {
            let mut stmt = conn.prepare(
                "SELECT doc_key, source, external_id, canonical_key, daire, esas_no, karar_no, karar_tarihi,
                        authority_tier, outcome_tag, outcome_label, outcome_quote, has_dissent, statutes_json
                 FROM decision_documents WHERE canonical_key = ?1 ORDER BY last_accessed_at DESC LIMIT 1",
            )?;
            let mut rows = stmt.query_map(params![ckey], map_meta_row)?;
            if let Some(Ok(meta)) = rows.next() {
                return Ok(Some(meta));
            }
        }
        Ok(None)
    }

    pub fn search_fts(
        &self,
        query: &str,
        daire: Option<&str>,
        year_start: Option<i32>,
        year_end: Option<i32>,
        limit: usize,
    ) -> Result<Vec<FtsSearchHit>> {
        let Some(match_expr) = build_fts_match_expr(query) else {
            return Ok(Vec::new());
        };
        let fetch_limit = (limit.max(1) * 3).min(200) as i64;
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT d.doc_key, d.source, d.external_id, d.canonical_key, d.daire, d.esas_no, d.karar_no,
                    d.karar_tarihi, d.authority_tier, d.outcome_tag, d.outcome_label, d.outcome_quote,
                    d.has_dissent, d.statutes_json,
                    bm25(decision_fts, 0.0, 4.0, 2.0, 1.2, 0.8) AS raw_rank,
                    snippet(decision_fts, 2, '[[', ']]', ' … ', 28) AS snip_folded,
                    snippet(decision_fts, 4, '[[', ']]', ' … ', 28) AS snip_ascii
             FROM decision_fts
             JOIN decision_documents d ON d.doc_key = decision_fts.doc_key
             WHERE decision_fts MATCH ?1
             ORDER BY raw_rank ASC
             LIMIT ?2",
        )?;

        let daire_filter = daire.map(tr_lowercase).filter(|s| !s.is_empty());
        let rows = stmt.query_map(params![match_expr, fetch_limit], |row| {
            let meta = map_meta_row(row)?;
            let raw_rank: f64 = row.get(14)?;
            let snip_folded: String = row.get(15)?;
            let snip_ascii: String = row.get(16)?;
            Ok((meta, raw_rank, snip_folded, snip_ascii))
        })?;

        let mut hits = Vec::new();
        for row in rows {
            let (meta, raw_rank, snip_folded, snip_ascii) = row?;
            if !matches_filters(&meta, daire_filter.as_deref(), year_start, year_end) {
                continue;
            }
            let pos = (-raw_rank).max(0.0);
            let score = (pos / (pos + 3.0)).clamp(0.05, 0.99);
            let snippet = if snip_folded.contains("[[") {
                snip_folded
            } else if snip_ascii.contains("[[") {
                snip_ascii
            } else {
                snip_folded
            };
            hits.push(FtsSearchHit { meta, score, snippet });
            if hits.len() >= limit {
                break;
            }
        }
        Ok(hits)
    }

    pub fn clear_online_cached_documents(&self) -> Result<u64> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM decision_fts WHERE doc_key LIKE 'bedesten:%'", [])?;
        let deleted = tx.execute("DELETE FROM decision_documents WHERE doc_key LIKE 'bedesten:%'", [])?;
        tx.commit()?;
        Ok(deleted as u64)
    }
}

fn map_meta_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<CachedDocumentMeta> {
    let source_str: String = row.get(1)?;
    let tarih_str: Option<String> = row.get(7)?;
    let has_dissent: i32 = row.get(12)?;
    let statutes_json: String = row.get(13)?;
    Ok(CachedDocumentMeta {
        doc_key: row.get(0)?,
        source: source_str.parse().unwrap_or(DecisionSource::Yargitay),
        external_id: row.get(2)?,
        canonical_key: row.get(3)?,
        daire: row.get(4)?,
        esas_no: row.get(5)?,
        karar_no: row.get(6)?,
        karar_tarihi: tarih_str.and_then(|s| chrono::NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok()),
        authority_tier: row.get(8)?,
        outcome_tag: row.get(9)?,
        outcome_label: row.get(10)?,
        outcome_quote: row.get(11)?,
        has_dissent: has_dissent != 0,
        statutes: serde_json::from_str(&statutes_json).unwrap_or_default(),
    })
}

fn matches_filters(
    meta: &CachedDocumentMeta,
    daire_filter: Option<&str>,
    year_start: Option<i32>,
    year_end: Option<i32>,
) -> bool {
    if let Some(df) = daire_filter {
        let doc_daire = tr_lowercase(meta.daire.as_deref().unwrap_or(""));
        if !doc_daire.contains(df) && !df.contains(&doc_daire) {
            return false;
        }
    }
    if year_start.is_some() || year_end.is_some() {
        let Some(date) = meta.karar_tarihi else {
            return false;
        };
        let y = date.year();
        if let Some(s) = year_start {
            if y < s { return false; }
        }
        if let Some(e) = year_end {
            if y > e { return false; }
        }
    }
    true
}

fn enforce_cache_cap(tx: &rusqlite::Transaction<'_>) -> Result<()> {
    let count: i64 = tx.query_row("SELECT COUNT(*) FROM decision_documents", [], |r| r.get(0))?;
    if count <= MAX_CACHED_DOCUMENTS {
        return Ok(());
    }
    let to_drop = count - MAX_CACHED_DOCUMENTS;
    let mut stmt = tx.prepare(
        "SELECT doc_key FROM decision_documents WHERE doc_key LIKE 'bedesten:%'
         ORDER BY last_accessed_at ASC LIMIT ?1",
    )?;
    let keys: Vec<String> = stmt
        .query_map(params![to_drop], |r| r.get(0))?
        .filter_map(|r| r.ok())
        .collect();
    drop(stmt);
    for key in keys {
        tx.execute("DELETE FROM decision_fts WHERE doc_key = ?1", params![key])?;
        tx.execute("DELETE FROM decision_documents WHERE doc_key = ?1", params![key])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fts5_compress_roundtrip_and_negation_separation() {
        let db = MetadataDb::connect_memory().expect("mem db");
        let doc_neg = CachedDocumentInput {
            doc_key: "bedesten:101".to_string(),
            source: DecisionSource::Yargitay,
            external_id: Some("101".to_string()),
            canonical_key: Some("9. hukuk dairesi|2023/1|2024/1".to_string()),
            daire: Some("9. Hukuk Dairesi".to_string()),
            esas_no: Some("2023/1".to_string()),
            karar_no: Some("2024/1".to_string()),
            karar_tarihi: chrono::NaiveDate::from_ymd_opt(2024, 5, 10),
            authority_tier: "daire".to_string(),
            outcome_tag: "bozma".to_string(),
            outcome_label: "Bozma".to_string(),
            outcome_quote: Some("Hükmün BOZULMASINA karar verildi.".to_string()),
            has_dissent: false,
            statutes: vec!["TBK 49".to_string()],
            full_text: "İşveren tamamen kusursuz olup aşırı ifa güçlüğü şartları oluşmamıştır. HÜKÜM: BOZULMASINA.".to_string(),
        };
        db.upsert_cached_document(&doc_neg).expect("upsert");

        let (meta, text) = db.get_cached_document("bedesten:101").expect("get").expect("some");
        assert_eq!(meta.outcome_tag, "bozma");
        assert!(text.contains("kusursuz"));

        let hits = db.search_fts("asiri ifa guclugu", None, Some(2024), Some(2024), 10).expect("fts");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].meta.doc_key, "bedesten:101");

        let empty_filter = db.search_fts("aşırı ifa güçlüğü", None, Some(2020), Some(2021), 10).expect("filter");
        assert!(empty_filter.is_empty());

        let neg_hits = db.search_fts("kusursuz", None, None, None, 10).expect("neg");
        assert_eq!(neg_hits.len(), 1);
        let pos_hits = db.search_fts("kusurlu", None, None, None, 10).expect("pos");
        assert!(pos_hits.is_empty());
    }
}
