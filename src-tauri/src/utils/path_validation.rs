use std::path::{Component, Path, PathBuf};

pub const MAX_INPUT_FILE_BYTES: u64 = 50 * 1024 * 1024;

const BLOCKED_SEGMENTS: &[&str] = &[
    "windows",
    "system32",
    "syswow64",
    "program files",
    "programdata",
    "program files (x86)",
];

pub fn validate_pdf_path(path_str: &str) -> Result<PathBuf, String> {
    validate_input_path(path_str, &["pdf"])
}

/// Dosya dönüştürücü vb. için genel doğrulama: `allowed_exts` küçük harf uzantı listesi.
pub fn validate_input_path(path_str: &str, allowed_exts: &[&str]) -> Result<PathBuf, String> {
    if path_str.trim().is_empty() {
        return Err("Dosya yolu boş olamaz.".to_string());
    }

    let path = Path::new(path_str);

    if path_str.contains('\0') {
        return Err("Geçersiz dosya yolu.".to_string());
    }

    for component in path.components() {
        if matches!(component, Component::ParentDir) {
            return Err("Geçersiz dosya yolu: üst dizin referansı kullanılamaz.".to_string());
        }
    }

    if !path.exists() {
        return Err("Dosya bulunamadı.".to_string());
    }

    let canonical = path
        .canonicalize()
        .map_err(|e| format!("Geçersiz dosya yolu: {}", e))?;

    if !canonical.is_file() {
        return Err("Yalnızca dosya seçilebilir.".to_string());
    }

    let meta = canonical
        .metadata()
        .map_err(|e| format!("Dosya bilgisi okunamadı: {}", e))?;
    if meta.len() > MAX_INPUT_FILE_BYTES {
        return Err("Dosya boyutu güvenlik sınırını (50 MB) aşıyor.".to_string());
    }

    let ext = canonical
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if !allowed_exts.contains(&ext.as_str()) {
        return Err(format!(
            "Desteklenmeyen dosya biçimi: .{}. İzinli biçimler: {}.",
            ext,
            allowed_exts.join(", ")
        ));
    }

    if is_blocked_path(&canonical) {
        return Err("Bu konumdan dosya okunamaz.".to_string());
    }

    Ok(canonical)
}

/// Çıktı dosya yolunu doğrular: traversal (`..`), `\0`, yanlış uzantı ve sistem
/// dizinlerine yazma girişimlerini reddeder.
pub fn validate_output_path(path_str: &str, allowed_ext: &str) -> Result<PathBuf, String> {
    let trimmed = path_str.trim();
    if trimmed.is_empty() {
        return Err("Çıktı dosya yolu boş olamaz.".to_string());
    }
    if trimmed.contains('\0') {
        return Err("Geçersiz çıktı dosya yolu.".to_string());
    }

    let raw_path = Path::new(trimmed);
    for component in raw_path.components() {
        if matches!(component, Component::ParentDir) {
            return Err("Geçersiz çıktı dosya yolu: üst dizin referansı kullanılamaz.".to_string());
        }
    }

    let expected_ext = allowed_ext.trim_start_matches('.').to_ascii_lowercase();
    let candidate = match raw_path.extension().and_then(|e| e.to_str()) {
        None => {
            let mut with_ext = raw_path.as_os_str().to_owned();
            with_ext.push(format!(".{}", expected_ext));
            PathBuf::from(with_ext)
        }
        Some(ext) if ext.eq_ignore_ascii_case(&expected_ext) => raw_path.to_path_buf(),
        Some(other) => {
            return Err(format!(
                "Geçersiz çıktı uzantısı: .{}. Beklenen: .{}.",
                other, expected_ext
            ));
        }
    };

    if is_blocked_path(&candidate) {
        return Err("Bu konuma dosya yazılamaz.".to_string());
    }

    // Var olan en yakın üst dizini çözümleyerek symlink/göreceli yol kaçışını engelle.
    let mut ancestor = candidate.parent();
    while let Some(dir) = ancestor {
        if !dir.as_os_str().is_empty() && dir.exists() {
            let canonical_dir = dir
                .canonicalize()
                .map_err(|e| format!("Geçersiz çıktı dizini: {}", e))?;
            if is_blocked_path(&canonical_dir) {
                return Err("Bu konuma dosya yazılamaz.".to_string());
            }
            break;
        }
        ancestor = dir.parent();
    }

    Ok(candidate)
}

fn is_blocked_path(path: &Path) -> bool {
    path.components().any(|component| {
        let Component::Normal(os_str) = component else {
            return false;
        };
        let lower = os_str.to_string_lossy().to_ascii_lowercase();
        BLOCKED_SEGMENTS.iter().any(|segment| lower == *segment)
    })
}

