use std::sync::RwLock;
use std::time::Instant;
use zeroize::Zeroizing;

use crate::commands::auth_guard;
use crate::core::encryption::credentials::AuthCredentials;
use crate::core::encryption::{vault, EncryptionService};
use crate::models::AuditEventType;
use crate::AppState;

#[tauri::command]
pub async fn auth_unlock(
    state: tauri::State<'_, AppState>,
    password: String,
) -> Result<bool, String> {
    {
        let mut lockout = state.lockout_until.lock().unwrap();
        if lockout.is_none() {
            *lockout = auth_guard::load_persisted_lockout(&state);
        }
        if let Some(until) = *lockout {
            let remaining = until.saturating_duration_since(Instant::now());
            if remaining > std::time::Duration::ZERO {
                let secs = remaining.as_secs();
                return Err(format!(
                    "Çok fazla başarısız deneme. Lütfen {} saniye bekleyin.",
                    secs
                ));
            }
        }
    }

    let pwd = Zeroizing::new(password);
    let stored_clone = {
        let hash = state.password_hash.lock().unwrap();
        hash.as_ref().cloned()
    };
    match stored_clone.as_ref() {
        Some(stored) => {
            let valid = EncryptionService::verify_password(&pwd, stored)
                .map_err(|e| format!("Şifre doğrulama hatası: {}", e))?;
            if valid {
                let creds = AuthCredentials::load(&state.data_dir)
                    .map_err(|e| format!("Kimlik bilgileri okunamadı: {}", e))?
                    .ok_or_else(|| "Kimlik bilgileri bulunamadı.".to_string())?;

                state.activate_session(&pwd, &creds)?;

                *state.login_attempts.lock().unwrap() = 0;
                *state.lockout_until.lock().unwrap() = None;
                auth_guard::clear_persisted_lockout(&state);
                *state.is_authenticated.lock().unwrap() = true;
                auth_guard::reset_activity(&state);
                state.audit.log_login_success();
                Ok(true)
            } else {
                let mut attempts = state.login_attempts.lock().unwrap();
                *attempts += 1;
                state.audit.log_login_fail(*attempts);
                if *attempts >= 5 {
                    let until = Instant::now() + std::time::Duration::from_secs(300);
                    *state.lockout_until.lock().unwrap() = Some(until);
                    auth_guard::persist_lockout(&state, until);
                    state
                        .audit
                        .log(AuditEventType::LoginFail, Some("account_locked_300s"));
                    drop(attempts);
                    return Err(
                        "5 başarısız deneme. Hesap 5 dakika süreyle kilitlenmiştir.".to_string(),
                    );
                }
                Ok(false)
            }
        }
        None => {
            auth_guard::validate_password_strength(&pwd)
                .map_err(|e| format!("Zayıf şifre: {}", e))?;

            let hashed = Zeroizing::new(
                EncryptionService::hash_password(&pwd)
                    .map_err(|e| format!("Şifre oluşturma hatası: {}", e))?,
            );
            let creds = AuthCredentials::create_new(&hashed);
            creds
                .save(&state.data_dir)
                .map_err(|e| format!("Kimlik bilgileri kaydedilemedi: {}", e))?;

            state.activate_session(&pwd, &creds)?;

            *state.password_hash.lock().unwrap() = Some(hashed);
            *state.is_authenticated.lock().unwrap() = true;
            auth_guard::reset_activity(&state);
            state.audit.log_login_success();
            Ok(true)
        }
    }
}

#[tauri::command]
pub async fn auth_set_password(
    state: tauri::State<'_, AppState>,
    current_password: String,
    new_password: String,
) -> Result<bool, String> {
    let has_password = state.password_hash.lock().unwrap().is_some();
    if has_password {
        auth_guard::require_auth(&state)?;
    }

    auth_guard::validate_password_strength(&new_password)?;

    let current = Zeroizing::new(current_password);
    let new = Zeroizing::new(new_password);

    let hash = state.password_hash.lock().unwrap();
    if let Some(stored) = hash.as_ref() {
        let valid = EncryptionService::verify_password(&current, stored)
            .map_err(|e| format!("Mevcut şifre doğrulama hatası: {}", e))?;
        if !valid {
            return Err("Mevcut şifre yanlış.".to_string());
        }
    }
    drop(hash);

    let new_hash = Zeroizing::new(
        EncryptionService::hash_password(&new)
            .map_err(|e| format!("Şifre oluşturma hatası: {}", e))?,
    );

    let loaded_creds = AuthCredentials::load(&state.data_dir)
        .map_err(|e| format!("Kimlik bilgileri okunamadı: {}", e))?;
    let mut creds = loaded_creds
        .clone()
        .unwrap_or_else(|| AuthCredentials::create_new(&new_hash));
    creds.password_hash = new_hash.to_string();

    if !*state.is_authenticated.lock().unwrap() {
        // Kilit ekranından şifre değiştirme: hash'i değiştirip diskteki şifreli
        // veriyi yeni anahtarla yeniden şifrelemezsek eski veriler açılamaz.
        if loaded_creds.is_none() {
            creds
                .save(&state.data_dir)
                .map_err(|e| format!("Kimlik bilgileri güncellenemedi: {}", e))?;
            *state.password_hash.lock().unwrap() = Some(new_hash);
            return Ok(true);
        }

        let salt = creds
            .salt_bytes()
            .map_err(|e| format!("Şifreleme tuzu okunamadı: {}", e))?;
        let old_key = vault::derive_storage_key(&current, &salt)
            .map_err(|e| format!("Depolama anahtarı türetilemedi: {}", e))?;
        let new_key = vault::derive_storage_key(&new, &salt)
            .map_err(|e| format!("Depolama anahtarı türetilemedi: {}", e))?;

        let (db, vector_db) =
            crate::core::session::open_data_stores(&state.data_dir, &old_key)?;
        let db = RwLock::new(db);
        let vector_db = RwLock::new(vector_db);
        crate::core::session::seal_data_stores(&db, &vector_db, &state.data_dir, &new_key)?;

        if let Err(e) = creds.save(&state.data_dir) {
            // Kimlik bilgileri kaydedilemezse anahtarı geri al.
            if let Ok((db, vector_db)) =
                crate::core::session::open_data_stores(&state.data_dir, &new_key)
            {
                let db = RwLock::new(db);
                let vector_db = RwLock::new(vector_db);
                let _ = crate::core::session::seal_data_stores(
                    &db,
                    &vector_db,
                    &state.data_dir,
                    &old_key,
                );
            }
            return Err(format!("Kimlik bilgileri güncellenemedi: {}", e));
        }

        *state.password_hash.lock().unwrap() = Some(new_hash);
        return Ok(true);
    }

    // Oturum açıkken şifre değiştiğinde diskteki veriler yeni anahtarla yeniden
    // şifrelenmeli; aksi halde kilit açıldığında eski veriler çözülemez.
    let salt = creds
        .salt_bytes()
        .map_err(|e| format!("Şifreleme tuzu okunamadı: {}", e))?;
    let new_key = vault::derive_storage_key(&new, &salt)
        .map_err(|e| format!("Depolama anahtarı türetilemedi: {}", e))?;

    state.rekey_session(&new_key)?;

    if let Err(e) = creds.save(&state.data_dir) {
        // Kimlik bilgileri kaydedilemezse anahtarı geri al (eski şifreyle açılabilir kalsın).
        if let Ok(rollback_key) = vault::derive_storage_key(&current, &salt) {
            let _ = state.rekey_session(&rollback_key);
        }
        return Err(format!("Kimlik bilgileri güncellenemedi: {}", e));
    }

    *state.password_hash.lock().unwrap() = Some(new_hash);

    Ok(true)
}

#[tauri::command]
pub async fn auth_check(state: tauri::State<'_, AppState>) -> Result<bool, String> {
    let hash = state.password_hash.lock().unwrap();
    Ok(hash.is_some())
}

#[tauri::command]
pub async fn auth_lock(state: tauri::State<'_, AppState>) -> Result<(), String> {
    auth_guard::seal_session_data(&state)?;
    *state.is_authenticated.lock().unwrap() = false;
    state.audit.log(AuditEventType::AppLock, Some("manual_lock"));
    Ok(())
}

#[tauri::command]
pub async fn auth_ping_activity(state: tauri::State<'_, AppState>) -> Result<(), String> {
    auth_guard::touch_activity(&state)
}

#[tauri::command]
pub async fn auth_check_session(state: tauri::State<'_, AppState>) -> Result<bool, String> {
    Ok(auth_guard::check_session(&state).is_ok())
}

#[tauri::command]
pub async fn log_audit_event(
    state: tauri::State<'_, AppState>,
    event_type: String,
    details: Option<String>,
) -> Result<(), String> {
    auth_guard::require_auth(&state)?;

    let event = match event_type.as_str() {
        "app_lock" => AuditEventType::AppLock,
        "settings_change" => AuditEventType::SettingsChange,
        _ => return Err(format!("Unknown audit event: {}", event_type)),
    };
    state.audit.log(event, details.as_deref());
    Ok(())
}

#[tauri::command]
pub async fn get_lockout_remaining(state: tauri::State<'_, AppState>) -> Result<u64, String> {
    let lockout = state.lockout_until.lock().unwrap();
    match *lockout {
        Some(until) => {
            let remaining = until.saturating_duration_since(Instant::now());
            Ok(remaining.as_secs())
        }
        None => Ok(0),
    }
}
