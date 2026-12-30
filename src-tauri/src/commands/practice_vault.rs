use std::path::Path;

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::commands::auth_guard::require_auth;
use crate::core::calculators::rates::load_rates;
use crate::core::practice::conflict_check::normalize_party_name;
use crate::core::practice::deadline_rules::{
    calculate_procedural_deadline, DeliveryChannel, ProceduralDeadlineInput, ProcedureTrack,
};
use crate::core::practice::doc_vault::{
    read_document_text, skeletonize_document, store_encrypted_blob, SkeletonResult,
};
use crate::core::practice::order_parser::{
    classify_document_kind, classify_sensitivity, extract_document_header,
    extract_interim_directives,
};
use crate::db::sqlite::{CaseDocRecord, CaseDocSearchHit};
use crate::AppState;

const MAX_SCAN_FILES: usize = 500;
const ARCHIVE_EXTS: &[&str] = &["udf", "docx", "pdf", "txt", "md"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IngestDocResult {
    pub document: CaseDocRecord,
    pub directives_extracted: usize,
    pub parties_indexed: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchiveScanResult {
    pub scanned: usize,
    pub indexed: usize,
    pub skipped: usize,
    pub errors: usize,
}

#[tauri::command]
pub fn ingest_case_document_cmd(
    state: State<'_, AppState>,
    folder_id: i64,
    file_path: String,
    delivery_channel: Option<String>,
    arrival_date: Option<String>,
    procedure_track: Option<String>,
) -> Result<IngestDocResult, String> {
    require_auth(&state)?;
    let doc = read_document_text(&file_path)?;
    let doc_kind = classify_document_kind(&doc.text, &doc.file_name);
    let sensitivity = classify_sensitivity(&doc.text);
    let header = extract_document_header(&doc.text);
    let directives = extract_interim_directives(&doc.text);

    let blob_path = state
        .db_key
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .and_then(|key| store_encrypted_blob(&state.data_dir, &key, &doc.raw_bytes, &doc.sha256_hex).ok());

    let rates = load_rates(&state.data_dir);
    let channel = DeliveryChannel::parse(delivery_channel.as_deref());
    let track = ProcedureTrack::parse(procedure_track.as_deref());
    let base_date = arrival_date
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or(header.doc_date.as_deref());

    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    let doc_id = db
        .insert_case_document(
            folder_id,
            &doc.file_name,
            &doc.orig_ext,
            &doc.sha256_hex,
            doc_kind,
            sensitivity,
            header.court_name.as_deref(),
            header.esas_no.as_deref(),
            header.doc_date.as_deref(),
            doc.ocr_applied,
            doc.has_signature,
            blob_path.as_deref(),
            &doc.text,
        )
        .map_err(|e| format!("Belge kaydedilemedi: {e}"))?;

    let mut parties_indexed = 0usize;
    for (role, name) in &header.parties {
        let norm = normalize_party_name(name);
        if db
            .upsert_conflict_party(Some(folder_id), name, &norm, role, None, &doc.file_name)
            .is_ok()
        {
            parties_indexed += 1;
        }
    }

    let mut directives_extracted = 0usize;
    for d in &directives {
        let effective_channel = if d.tefhim_detected {
            DeliveryChannel::Tefhim
        } else {
            channel
        };
        let computed_due = match (base_date, d.duration_amount, d.duration_unit.as_deref()) {
            (Some(start), Some(amount), Some(unit)) => calculate_procedural_deadline(
                &ProceduralDeadlineInput {
                    trigger_date: start.to_string(),
                    channel: effective_channel,
                    track,
                    amount,
                    unit: unit.to_string(),
                },
                &rates,
            )
            .ok()
            .map(|r| r.final_date),
            _ => d.hearing_date.clone(),
        };
        let note = match &d.required_amount_tl {
            Some(tl) => format!("Tutar: {tl}"),
            None => String::new(),
        };
        if db
            .insert_pending_directive(
                Some(folder_id),
                Some(doc_id),
                &d.clause_no,
                &d.actor,
                d.is_peremptory,
                d.required_amount_tl.as_deref(),
                computed_due.as_deref(),
                &d.verbatim_quote,
                &note,
            )
            .is_ok()
        {
            directives_extracted += 1;
        }
    }

    let saved = db
        .list_case_documents(folder_id)
        .map_err(|e| format!("Belge okunamadı: {e}"))?
        .into_iter()
        .find(|r| r.id == doc_id)
        .ok_or_else(|| "Kaydedilen belge bulunamadı.".to_string())?;

    Ok(IngestDocResult {
        document: saved,
        directives_extracted,
        parties_indexed,
    })
}

#[tauri::command]
pub fn list_case_documents_cmd(
    state: State<'_, AppState>,
    folder_id: i64,
) -> Result<Vec<CaseDocRecord>, String> {
    require_auth(&state)?;
    state
        .db
        .read()
        .map_err(|_| "Veritabanı kilitli.".to_string())?
        .list_case_documents(folder_id)
        .map_err(|e| format!("Evraklar okunamadı: {e}"))
}

#[tauri::command]
pub fn search_case_documents_cmd(
    state: State<'_, AppState>,
    folder_id: i64,
    query: String,
) -> Result<Vec<CaseDocSearchHit>, String> {
    require_auth(&state)?;
    state
        .db
        .read()
        .map_err(|_| "Veritabanı kilitli.".to_string())?
        .search_case_documents_fts(folder_id, &query, 30)
        .map_err(|e| format!("Dosya içi arama hatası: {e}"))
}

#[tauri::command]
pub fn delete_case_document_cmd(state: State<'_, AppState>, doc_id: i64) -> Result<bool, String> {
    require_auth(&state)?;
    state
        .db
        .read()
        .map_err(|_| "Veritabanı kilitli.".to_string())?
        .delete_case_document(doc_id)
        .map_err(|e| format!("Belge silinemedi: {e}"))
}

#[tauri::command]
pub fn skeletonize_document_cmd(
    state: State<'_, AppState>,
    doc_id: i64,
    from_firm_archive: bool,
) -> Result<SkeletonResult, String> {
    require_auth(&state)?;
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    let text = if from_firm_archive {
        db.get_firm_archive_text(doc_id)
    } else {
        db.get_case_document_text(doc_id)
    }
    .map_err(|e| format!("Belge metni okunamadı: {e}"))?
    .ok_or_else(|| "Belge bulunamadı.".to_string())?;
    Ok(skeletonize_document(&text))
}

#[tauri::command]
pub fn scan_firm_archive_folder_cmd(
    state: State<'_, AppState>,
    folder_path: String,
) -> Result<ArchiveScanResult, String> {
    require_auth(&state)?;
    let root = Path::new(folder_path.trim());
    if !root.is_dir() {
        return Err("Geçerli bir klasör seçmelisiniz.".to_string());
    }
    let mut files = Vec::new();
    collect_files(root, &mut files, MAX_SCAN_FILES);

    let mut result = ArchiveScanResult { scanned: files.len(), indexed: 0, skipped: 0, errors: 0 };
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;

    for path in files {
        let Ok(meta) = path.metadata() else { result.errors += 1; continue; };
        let file_size = meta.len() as i64;
        let mtime_secs = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let path_str = path.to_string_lossy().to_string();
        let Ok(doc) = read_document_text(&path_str) else { result.errors += 1; continue; };
        let kind = classify_document_kind(&doc.text, &doc.file_name);
        match db.upsert_firm_archive_doc(&path_str, &doc.file_name, &doc.orig_ext, file_size, mtime_secs, kind, &doc.text) {
            Ok(true) => {
                result.indexed += 1;
                let header = extract_document_header(&doc.text);
                for (role, name) in header.parties {
                    let norm = normalize_party_name(&name);
                    let _ = db.upsert_conflict_party(None, &name, &norm, &role, None, &doc.file_name);
                }
            }
            Ok(false) => result.skipped += 1,
            Err(_) => result.errors += 1,
        }
    }
    Ok(result)
}

#[tauri::command]
pub fn search_firm_archive_cmd(
    state: State<'_, AppState>,
    query: String,
) -> Result<Vec<CaseDocSearchHit>, String> {
    require_auth(&state)?;
    state
        .db
        .read()
        .map_err(|_| "Veritabanı kilitli.".to_string())?
        .search_firm_archive_fts(&query, 30)
        .map_err(|e| format!("Büro arşivi arama hatası: {e}"))
}

fn collect_files(dir: &Path, out: &mut Vec<std::path::PathBuf>, limit: usize) {
    if out.len() >= limit {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if out.len() >= limit {
            break;
        }
        let path = entry.path();
        if path.is_dir() {
            collect_files(&path, out, limit);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| ARCHIVE_EXTS.contains(&e.to_ascii_lowercase().as_str()))
        {
            out.push(path);
        }
    }
}
