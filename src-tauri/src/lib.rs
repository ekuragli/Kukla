pub mod commands;
pub mod core;
pub mod db;
pub mod models;
pub mod utils;

use std::path::PathBuf;
use std::sync::RwLock;
use std::time::Instant;
use tauri::Manager;
use zeroize::Zeroizing;

use core::audit::AuditLogger;
use core::bedesten::client::BedestenClient;
use core::encryption::credentials::AuthCredentials;
use core::yargitay::client::YargitayClient;

use db::sqlite::MetadataDb;
use db::vector_store::VectorDb;

pub const APP_NAME: &str = "Kukla";

pub struct AppState {
    pub data_dir: PathBuf,
    pub db: RwLock<MetadataDb>,
    pub vector_db: RwLock<VectorDb>,
    pub embedding: core::embedding::EmbeddingHandle,
    pub db_key: std::sync::Mutex<Option<Zeroizing<[u8; 32]>>>,
    pub audit: std::sync::Arc<AuditLogger>,
    pub bedesten_client: std::sync::Arc<BedestenClient>,
    pub yargitay_client: std::sync::Arc<YargitayClient>,
    pub hydration: std::sync::Arc<commands::unified_search::hydration::HydrationManager>,
    pub app_handle: std::sync::Mutex<Option<tauri::AppHandle>>,
    pub password_hash: std::sync::Mutex<Option<Zeroizing<String>>>,
    pub is_authenticated: std::sync::Mutex<bool>,
    pub last_activity: std::sync::Mutex<Instant>,
    pub login_attempts: std::sync::Mutex<u32>,
    pub lockout_until: std::sync::Mutex<Option<Instant>>,
}

impl AppState {
    pub(crate) fn activate_session(
        &self,
        password: &str,
        creds: &AuthCredentials,
    ) -> Result<(), String> {
        let salt = creds
            .salt_bytes()
            .map_err(|e| format!("Şifreleme tuzu okunamadı: {}", e))?;
        let key = core::encryption::vault::derive_storage_key(password, &salt)
            .map_err(|e| format!("Depolama anahtarı türetilemedi: {}", e))?;

        let (db, vector_db) = core::session::open_data_stores(&self.data_dir, &key)?;

        self.audit.set_encryption_key(key);
        let retention_days = db.get_settings().map(|s| s.log_retention_days).unwrap_or(90);
        self.audit.cleanup_old_logs(retention_days);
        *self.db_key.lock().unwrap() = Some(Zeroizing::new(key));
        *self.db.write().map_err(|_| "Veritabanı kilitli.".to_string())? = db;
        *self
            .vector_db
            .write()
            .map_err(|_| "Vector store kilitli.".to_string())? = vector_db;

        Ok(())
    }

    /// Veri dosyalarını verilen anahtarla şifreler ve dosya tutamaçlarını kapatır.
    pub fn seal_with_key(&self, key: &[u8; 32]) -> Result<(), String> {
        core::session::seal_data_stores(&self.db, &self.vector_db, &self.data_dir, key)
    }

    /// Şifre değişiminde verileri yeni anahtarla yeniden şifreler ve oturumu sürdürür.
    ///
    /// Şifre değiştirilip yalnızca bellek içi anahtar güncellenirse, diskteki
    /// şifreli kopyalar eski anahtarla kalır ve yeni şifreyle açılamaz.
    pub fn rekey_session(&self, new_key: &[u8; 32]) -> Result<(), String> {
        core::session::rekey_data_stores(&self.db, &self.vector_db, &self.data_dir, new_key)?;
        self.audit.rekey(*new_key);
        *self.db_key.lock().unwrap() = Some(Zeroizing::new(*new_key));

        Ok(())
    }
}

fn get_app_data_dir() -> PathBuf {
    let base = dirs_next::data_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join(APP_NAME)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_target(true)
        .with_level(true)
        .with_max_level(tracing::Level::INFO)
        .init();

    let data_dir = get_app_data_dir();
    std::fs::create_dir_all(&data_dir).expect("Failed to create app data directory");

    let _ = core::encryption::credentials::migrate_auth_from_db(&data_dir);

    let log_path = data_dir.join("audit.log");
    let audit = AuditLogger::new(Some(log_path));

    audit.log_app_open();
    audit.cleanup_old_logs(90);

    core::encryption::vault::cleanup_ephemeral_artifacts(&data_dir);
    if AuthCredentials::load(&data_dir).ok().flatten().is_some()
        && core::encryption::vault::has_unsealed_plaintext(&data_dir)
    {
        tracing::warn!(
            "Önceki oturumdan mühürlenmemiş düz metin veri dosyası tespit edildi (olası beklenmedik kapanış)."
        );
        audit.log(
            models::AuditEventType::AppOpen,
            Some("unsealed_plaintext_detected_after_crash"),
        );
    }

    let db = MetadataDb::connect_memory().expect("Failed to initialize in-memory database");
    let vector_db = VectorDb::new_in_memory();

    let state = AppState {
        data_dir,
        db: RwLock::new(db),
        vector_db: RwLock::new(vector_db),
        embedding: core::embedding::EmbeddingHandle::new(),
        db_key: std::sync::Mutex::new(None),
        audit: std::sync::Arc::new(audit),
        bedesten_client: std::sync::Arc::new(BedestenClient::new()),
        yargitay_client: std::sync::Arc::new(YargitayClient::new()),
        hydration: std::sync::Arc::new(commands::unified_search::hydration::HydrationManager::new()),
        app_handle: std::sync::Mutex::new(None),
        password_hash: std::sync::Mutex::new(None),
        is_authenticated: std::sync::Mutex::new(false),
        last_activity: std::sync::Mutex::new(Instant::now()),
        login_attempts: std::sync::Mutex::new(0),
        lockout_until: std::sync::Mutex::new(None),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_opener::init())
        .setup(move |app| {
            #[cfg(desktop)]
            app.handle()
                .plugin(tauri_plugin_updater::Builder::new().build())?;

            let handle = app.handle().clone();
            let state_ref: tauri::State<'_, AppState> = app.state();
            *state_ref.app_handle.lock().unwrap() = Some(handle.clone());

            if let Ok(Some(creds)) = AuthCredentials::load(&state_ref.data_dir) {
                *state_ref.password_hash.lock().unwrap() =
                    Some(Zeroizing::new(creds.password_hash.clone()));
            }

            // Pencere kapatıldığında oturum açıksa verileri şifrele; aksi halde
            // düz metin veritabanı ve vektör deposu diskte kalır.
            if let Some(window) = app.get_webview_window("main") {
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { .. } = event {
                        let state = handle.state::<AppState>();
                        let authenticated = *state.is_authenticated.lock().unwrap();
                        if authenticated {
                            if let Err(e) = commands::auth_guard::seal_session_data(&state) {
                                tracing::error!(
                                    "Kapatma sırasında veriler şifrelenemedi: {}",
                                    e
                                );
                            }
                        }
                        // Yalnızca uygulamanın başlattığı opencode sunucusunu durdur.
                        crate::core::opencode_server::shutdown_server();
                    }
                });
            }

            // YZ sunucusunu arka planda hazırla (ilk sohbet mesajı beklemesin).
            tauri::async_runtime::spawn(async {
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                if let Err(error) = crate::core::opencode_server::ensure_server().await {
                    tracing::debug!("opencode sunucusu ısıtması atlandı: {}", error);
                }
            });

            Ok(())
        })
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::unified_search::search_unified,
            commands::unified_search::analyze_search_query,
            commands::summarize::summarize_decision,
            commands::app_paths::get_app_paths,
            commands::petition::get_petition_templates,
            commands::petition::generate_petition_draft,
            commands::petition::generate_case_petition_draft,
            commands::petition::export_petition_draft,
            commands::cases::list_case_folders,
            commands::cases::create_case_folder,
            commands::cases::update_case_folder,
            commands::cases::delete_case_folder,
            commands::cases::attach_case_decision,
            commands::cases::list_case_decisions,
            commands::cases::update_case_decision_meta,
            commands::cases::delete_case_decision,
            commands::cases::add_case_deadline,
            commands::cases::list_case_deadlines,
            commands::cases::list_upcoming_deadlines,
            commands::cases::set_case_deadline_done,
            commands::cases::delete_case_deadline,
            commands::cases::export_deadlines_ics_cmd,
            commands::office::list_case_expenses_cmd,
            commands::office::add_case_expense_cmd,
            commands::office::delete_case_expense_cmd,
            commands::office::export_case_ledger_cmd,
            commands::office::generate_client_status_report_cmd,
            commands::office::generate_case_timeline_cmd,
            commands::office::list_legal_snippets_cmd,
            commands::office::save_legal_snippet_cmd,
            commands::office::delete_legal_snippet_cmd,
            commands::office::export_legal_snippet_cmd,
            commands::backup::create_encrypted_backup_cmd,
            commands::backup::restore_encrypted_backup_cmd,
            commands::chat::chat_new_session,
            commands::chat::chat_sessions,
            commands::chat::chat_history,
            commands::chat::chat_send,
            commands::chat::chat_delete_session,
            commands::chat::chat_set_external,
            commands::websearch::get_web_search_status,
            commands::websearch::set_web_search_key,
            commands::websearch::web_search,
            commands::cloud::get_cloud_status,
            commands::cloud::set_cloud_config,
            commands::cloud::set_cloud_key,
            commands::decision_index::clear_online_index_command,
            commands::upload_pdf::upload_and_index_pdf,
            commands::export::export_report,
            commands::export::export_section,
            commands::convert::convert_file,
            commands::review::compare_documents,
            commands::review::analyze_document_risks,
            commands::compare_decisions::extract_statutes_cmd,
            commands::compare_decisions::get_statutes_db_cmd,
            commands::compare_decisions::save_statutes_db_cmd,
            commands::compare_decisions::reset_statutes_db_cmd,
            commands::compare_decisions::compare_decisions_cmd,
            commands::legal_intel::analyze_decision_intel_cmd,
            commands::legal_intel::time_travel_advice_cmd,
            commands::legal_intel::get_aym_search_link_cmd,
            commands::legal_intel::create_precedent_alert_cmd,
            commands::legal_intel::list_precedent_alerts_cmd,
            commands::legal_intel::delete_precedent_alert_cmd,
            commands::legal_intel::check_precedent_alert_cmd,
            commands::practice::calc_procedural_deadline_cmd,
            commands::practice::get_morning_briefing_cmd,
            commands::practice::approve_directive_cmd,
            commands::practice::reject_directive_cmd,
            commands::practice::run_conflict_check_cmd,
            commands::practice::add_conflict_party_cmd,
            commands::practice::parse_and_save_poa_cmd,
            commands::practice::list_poas_cmd,
            commands::practice::verify_poa_cmd,
            commands::practice::delete_poa_cmd,
            commands::practice_vault::ingest_case_document_cmd,
            commands::practice_vault::list_case_documents_cmd,
            commands::practice_vault::search_case_documents_cmd,
            commands::practice_vault::delete_case_document_cmd,
            commands::practice_vault::skeletonize_document_cmd,
            commands::practice_vault::scan_firm_archive_folder_cmd,
            commands::practice_vault::search_firm_archive_cmd,
            commands::litigation::parse_opposing_brief_cmd,
            commands::litigation::list_case_claims_cmd,
            commands::litigation::update_case_claim_cmd,
            commands::litigation::export_rebuttal_skeleton_cmd,
            commands::litigation::audit_brief_citations_cmd,
            commands::litigation::detect_case_contradictions_cmd,
            commands::litigation::build_hearing_brief_cmd,
            commands::litigation::submit_post_hearing_form_cmd,
            commands::filing::audit_expert_report_cmd,
            commands::filing::run_appeal_autopsy_cmd,
            commands::filing::run_preflight_audit_cmd,
            commands::filing::build_uyap_dispatch_bundle_cmd,
            commands::filing::audit_mediation_and_simulate_cmd,
            commands::commercial::audit_contract_playbook_cmd,
            commands::commercial::export_redline_docx_cmd,
            commands::commercial::upsert_enforcement_file_cmd,
            commands::commercial::list_enforcement_files_cmd,
            commands::commercial::add_enforcement_payment_cmd,
            commands::commercial::compute_enforcement_cockpit_cmd,
            commands::calculators::get_legal_rates,
            commands::calculators::save_legal_rates,
            commands::calculators::reset_legal_rates,
            commands::calculators::calc_deadline,
            commands::calculators::calc_labor,
            commands::calculators::calc_fees,
            commands::calculators::calc_interest,
            commands::calculators::calc_enforcement,
            commands::calculators::calc_mediation,
            commands::calculators::calc_rent_cpi,
            commands::calculators::export_legal_rates_file,
            commands::calculators::import_legal_rates_file,
            commands::anonymizer::anonymize_text_cmd,
            commands::anonymizer::anonymize_file_cmd,
            commands::anonymizer::export_anonymized_text,
            commands::bedesten_search::search_bedesten,
            commands::bedesten_search::get_bedesten_document,
            commands::yargitay_search::get_yargitay_document,
            commands::open_link::open_decision_in_browser,
            commands::search_history::get_search_history,
            commands::search_history::clear_search_history,
            commands::personal_archive::add_personal_decision,
            commands::personal_archive::add_personal_decisions_bulk,
            commands::personal_archive::list_personal_decisions,
            commands::personal_archive::delete_personal_decision,
            commands::settings::get_settings,
            commands::settings::update_settings,
            commands::opencode::get_ai_status,
            commands::opencode::abort_ai_request,
            commands::opencode::start_opencode_server,
            commands::embedding::prepare_embedding,
            commands::embedding::get_embedding_status,
            commands::embedding::set_embedding_profile,
            commands::auth::auth_unlock,
            commands::auth::auth_set_password,
            commands::auth::auth_check,
            commands::auth::auth_lock,
            commands::auth::auth_ping_activity,
            commands::auth::auth_check_session,
            commands::auth::get_lockout_remaining,
            commands::auth::log_audit_event,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
