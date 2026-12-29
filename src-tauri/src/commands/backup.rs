use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::State;
use zeroize::Zeroizing;

use crate::commands::auth_guard::require_auth;
use crate::core::encryption::backup;
use crate::core::encryption::credentials::AuthCredentials;
use crate::core::encryption::EncryptionService;
use crate::db::sqlite::MetadataDb;
use crate::db::vector_store::VectorDb;
use crate::models::AuditEventType;
use crate::utils::path_validation::{validate_input_path, validate_output_path};
use crate::AppState;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupSummary {
    pub path: String,
    pub file_count: usize,
}

fn snapshot_encrypted_file(
    plain_path: &std::path::Path,
    enc_path: &std::path::Path,
    key: &[u8; 32],
    label: &str,
) -> Result<(), String> {
    if !plain_path.is_file() {
        return Ok(());
    }
    let bytes = std::fs::read(plain_path)
        .map_err(|e| format!("{} okunamadı: {}", label, e))?;
    let encrypted = EncryptionService::encrypt_bytes(key, &bytes)
        .map_err(|e| format!("{} şifrelenemedi: {}", label, e))?;
    let tmp_path = PathBuf::from(format!("{}.tmp", enc_path.display()));
    std::fs::write(&tmp_path, encrypted)
        .map_err(|e| format!("{} geçici dosyası yazılamadı: {}", label, e))?;
    if let Err(e) = std::fs::rename(&tmp_path, enc_path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(format!("{} yazılamadı: {}", label, e));
    }
    Ok(())
}

#[tauri::command]
pub fn create_encrypted_backup_cmd(
    state: State<'_, AppState>,
    output_path: String,
    password: String,
) -> Result<BackupSummary, String> {
    require_auth(&state)?;
    let dest = validate_output_path(&output_path, "kukla-backup")?;

    if let Ok(db) = state.db.read() {
        let _ = db.checkpoint();
    }
    if let Ok(vector_db) = state.vector_db.read() {
        let _ = vector_db.save();
    }

    if let Some(key) = state.db_key.lock().unwrap().as_ref() {
        snapshot_encrypted_file(
            &state.data_dir.join("kukla.db"),
            &state.data_dir.join("kukla.db.enc"),
            key,
            "Veritabanı",
        )?;
        snapshot_encrypted_file(
            &state.data_dir.join("vectors.bin"),
            &state.data_dir.join("vectors.bin.enc"),
            key,
            "Vektör indeksi",
        )?;
    }

    let count = backup::create_encrypted_backup(&state.data_dir, &dest, &password)
        .map_err(|e| e.to_string())?;
    state.audit.log(
        AuditEventType::Export,
        Some(&format!("encrypted_backup_created:files={}", count)),
    );
    Ok(BackupSummary {
        path: dest.to_string_lossy().to_string(),
        file_count: count,
    })
}

#[tauri::command]
pub fn restore_encrypted_backup_cmd(
    state: State<'_, AppState>,
    backup_path: String,
    password: String,
) -> Result<BackupSummary, String> {
    require_auth(&state)?;
    let src = validate_input_path(&backup_path, &["kukla-backup"])?;

    // Önce yedeği bellek içinde çöz ve doğrula; hatalı parola/bozuk dosyada mevcut verilere dokunma.
    let extracted =
        backup::extract_encrypted_backup(&src, &password).map_err(|e| e.to_string())?;

    // Dosya tutamaçlarını bırak (Windows kilidi).
    let in_memory_db = MetadataDb::connect_memory()
        .map_err(|e| format!("Bellek içi veritabanı hazırlanamadı: {}", e))?;
    let in_memory_vector = VectorDb::new_in_memory();
    {
        let mut guard = state.db.write().map_err(|_| "Veritabanı kilitli.".to_string())?;
        let previous = std::mem::replace(&mut *guard, in_memory_db);
        drop(previous);
    }
    {
        let mut guard = state
            .vector_db
            .write()
            .map_err(|_| "Vektör deposu kilitli.".to_string())?;
        let previous = std::mem::replace(&mut *guard, in_memory_vector);
        drop(previous);
    }

    for stale in ["kukla.db", "kukla.db-wal", "kukla.db-shm", "vectors.bin"] {
        let p = state.data_dir.join(stale);
        if p.exists() {
            let _ = std::fs::remove_file(p);
        }
    }

    let count = backup::write_extracted_backup(&extracted, &state.data_dir)
        .map_err(|e| e.to_string())?;

    // Kapanış kancası eski verileri geri yüklenen yedeğin üzerine yazamasın.
    *state.is_authenticated.lock().unwrap() = false;
    *state.db_key.lock().unwrap() = None;
    let reloaded_hash = AuthCredentials::load(&state.data_dir)
        .ok()
        .flatten()
        .map(|creds| Zeroizing::new(creds.password_hash));
    *state.password_hash.lock().unwrap() = reloaded_hash;

    state.audit.log(
        AuditEventType::SettingsChange,
        Some(&format!("encrypted_backup_restored:files={}", count)),
    );
    Ok(BackupSummary {
        path: src.to_string_lossy().to_string(),
        file_count: count,
    })
}
