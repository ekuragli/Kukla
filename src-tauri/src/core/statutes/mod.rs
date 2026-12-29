use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const DEFAULT_STATUTES_JSON: &str = include_str!("statutes_default.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatuteEntry {
    pub code: String,
    pub article: String,
    pub title: String,
    pub summary: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatuteDb {
    pub version: String,
    pub articles: Vec<StatuteEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StatuteHit {
    pub code: String,
    pub article: String,
    pub title: String,
    pub summary: String,
    pub url: String,
}

pub fn default_statutes() -> StatuteDb {
    serde_json::from_str(DEFAULT_STATUTES_JSON).expect("statutes_default.json geçerli JSON olmalı")
}

pub fn statutes_file_path(data_dir: &Path) -> PathBuf {
    data_dir.join("statutes.json")
}

pub fn load_statutes(data_dir: &Path) -> StatuteDb {
    let path = statutes_file_path(data_dir);
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(db) = serde_json::from_str::<StatuteDb>(&raw) {
            if !db.articles.is_empty() {
                return db;
            }
        }
    }
    default_statutes()
}

pub fn save_statutes(data_dir: &Path, db: &StatuteDb) -> Result<(), String> {
    if db.articles.is_empty() {
        return Err("Mevzuat listesi boş olamaz.".to_string());
    }
    fs::create_dir_all(data_dir).map_err(|e| format!("Klasör oluşturulamadı: {}", e))?;
    let json = serde_json::to_string_pretty(db).map_err(|e| format!("JSON hatası: {}", e))?;
    let path = statutes_file_path(data_dir);
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json).map_err(|e| format!("Geçici dosya yazılamadı: {}", e))?;
    if path.exists() {
        let _ = fs::remove_file(&path);
    }
    fs::rename(&tmp, &path).map_err(|e| format!("Mevzuat dosyası kaydedilemedi: {}", e))?;
    Ok(())
}

pub fn reset_statutes(data_dir: &Path) -> Result<StatuteDb, String> {
    let path = statutes_file_path(data_dir);
    if path.exists() {
        fs::remove_file(&path).map_err(|e| format!("Dosya silinemedi: {}", e))?;
    }
    Ok(default_statutes())
}

fn normalize_code(raw: &str) -> Option<&'static str> {
    let clean = raw
        .trim_matches(|c: char| !c.is_alphanumeric())
        .replace('İ', "I")
        .replace('Ş', "S")
        .replace('ş', "s")
        .replace('ı', "i")
        .to_ascii_uppercase();
    match clean.as_str() {
        "TBK" => Some("TBK"),
        "HMK" => Some("HMK"),
        "ISK" | "ISKANUNU" => Some("İşK"),
        "TCK" => Some("TCK"),
        "IIK" => Some("İİK"),
        "TMK" => Some("TMK"),
        _ => None,
    }
}

fn is_article_marker(raw: &str) -> bool {
    let clean = raw.trim_matches(|c: char| !c.is_alphanumeric()).to_ascii_lowercase();
    matches!(clean.as_str(), "m" | "md" | "madde" | "maddesi")
}

fn extract_compact_article(raw: &str) -> Option<String> {
    let trimmed = raw.trim_start_matches(|c: char| !c.is_alphanumeric());
    let lower = trimmed.to_ascii_lowercase();
    for prefix in ["maddesi", "madde", "md", "m"] {
        if let Some(rest) = lower.strip_prefix(prefix) {
            let after_dot = rest.strip_prefix('.').unwrap_or(rest);
            let digits: String = after_dot
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if !digits.is_empty() {
                return Some(digits);
            }
        }
    }
    None
}

/// Metin içinde geçen `TBK m. 138`, `TBK m.138`, `HMK md. 119`, `İşK madde 25` gibi atıfları bulur.
pub fn find_statute_references(text: &str, db: &StatuteDb) -> Vec<StatuteHit> {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let mut seen = HashSet::new();
    let mut hits = Vec::new();

    for i in 0..tokens.len().saturating_sub(1) {
        let Some(code) = normalize_code(tokens[i]) else {
            continue;
        };
        let num = if let Some(compact) = extract_compact_article(tokens[i + 1]) {
            compact
        } else if i + 2 < tokens.len() && is_article_marker(tokens[i + 1]) {
            tokens[i + 2]
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect()
        } else {
            continue;
        };
        if num.is_empty() {
            continue;
        }
        let key = format!("{}-{}", code, num);
        if !seen.insert(key) {
            continue;
        }
        if let Some(entry) = db
            .articles
            .iter()
            .find(|a| a.code == code && a.article == num)
        {
            hits.push(StatuteHit {
                code: entry.code.clone(),
                article: entry.article.clone(),
                title: entry.title.clone(),
                summary: entry.summary.clone(),
                url: entry.url.clone(),
            });
        }
    }

    hits
}
