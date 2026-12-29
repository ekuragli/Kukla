use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;

use anyhow::{Context, Result};
use argon2::password_hash::rand_core::{OsRng, RngCore};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use super::EncryptionService;

const MAGIC: &[u8; 8] = b"KUKLABK1";
const VERSION: u8 = 1;
const SALT_LEN: usize = 16;
const HEADER_LEN: usize = MAGIC.len() + 1 + SALT_LEN;
const MAX_BACKUP_UNCOMPRESSED_BYTES: u64 = 128 * 1024 * 1024;
const MAX_BACKUP_ENTRIES: usize = 2_048;

const BACKUP_ITEMS: &[&str] = &[
    "kukla.db.enc",
    "vectors.bin.enc",
    "audit.enc",
    "auth.json",
    "legal_rates.json",
    "statutes.json",
];

/// Uygulama veri dizinini Argon2id + ChaCha20-Poly1305 ile şifreli `.kukla-backup` dosyasına yazar.
pub fn create_encrypted_backup(
    data_dir: &Path,
    output_path: &Path,
    password: &str,
) -> Result<usize> {
    if password.chars().count() < 8 {
        anyhow::bail!("Yedek parolası en az 8 karakter olmalıdır.");
    }

    let mut zip_bytes = Vec::new();
    let mut file_count = 0usize;
    {
        let cursor = std::io::Cursor::new(&mut zip_bytes);
        let mut writer = ZipWriter::new(cursor);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        for name in BACKUP_ITEMS {
            let path = data_dir.join(name);
            if !path.is_file() {
                continue;
            }
            let bytes = fs::read(&path)
                .with_context(|| format!("Yedeklenecek dosya okunamadı: {}", name))?;
            writer.start_file(*name, opts)?;
            writer.write_all(&bytes)?;
            file_count += 1;
        }

        if file_count == 0 {
            anyhow::bail!("Yedeklenecek veri dosyası bulunamadı.");
        }
        writer.finish()?;
    }

    let mut salt = [0u8; SALT_LEN];
    OsRng.fill_bytes(&mut salt);
    let key = EncryptionService::derive_db_key(password, &salt)?;
    let encrypted = EncryptionService::encrypt_bytes(&key, &zip_bytes)?;

    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent).context("Yedek klasörü oluşturulamadı")?;
    }

    let mut out = Vec::with_capacity(HEADER_LEN + encrypted.len());
    out.extend_from_slice(MAGIC);
    out.push(VERSION);
    out.extend_from_slice(&salt);
    out.extend_from_slice(&encrypted);

    let tmp_path = std::path::PathBuf::from(format!("{}.tmp", output_path.display()));
    fs::write(&tmp_path, &out).context("Geçici yedek dosyası yazılamadı")?;
    if let Err(e) = fs::rename(&tmp_path, output_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(e).context("Yedek dosyası kaydedilemedi");
    }

    Ok(file_count)
}

/// Şifreli `.kukla-backup` arşivini hedef klasöre dokunmadan bellekte çözüp doğrular.
pub fn extract_encrypted_backup(
    backup_path: &Path,
    password: &str,
) -> Result<Vec<(String, Vec<u8>)>> {
    let meta = fs::metadata(backup_path).context("Yedek dosyası bilgisi okunamadı")?;
    if meta.len() > MAX_BACKUP_UNCOMPRESSED_BYTES {
        anyhow::bail!("Yedek dosyası izin verilen boyut sınırını aşıyor.");
    }
    let data = fs::read(backup_path).context("Yedek dosyası okunamadı")?;
    if data.len() <= HEADER_LEN + 12 {
        anyhow::bail!("Geçersiz yedek dosyası: boyut çok küçük.");
    }
    if &data[..MAGIC.len()] != MAGIC {
        anyhow::bail!("Geçersiz yedek dosyası: Kukla yedek imzası bulunamadı.");
    }
    if data[MAGIC.len()] != VERSION {
        anyhow::bail!("Desteklenmeyen yedek sürümü.");
    }

    let salt_start = MAGIC.len() + 1;
    let salt = &data[salt_start..salt_start + SALT_LEN];
    let payload = &data[HEADER_LEN..];

    let key = EncryptionService::derive_db_key(password, salt)?;
    let zip_bytes = EncryptionService::decrypt_bytes(&key, payload)
        .map_err(|_| anyhow::anyhow!("Yedek parolası hatalı veya dosya bozuk."))?;

    let mut archive =
        ZipArchive::new(std::io::Cursor::new(&zip_bytes)).context("Yedek arşivi açılamadı")?;
    if archive.len() > MAX_BACKUP_ENTRIES {
        anyhow::bail!("Yedek arşivinde beklenmeyen sayıda dosya var.");
    }

    let mut total_bytes: u64 = 0;
    let mut entries = Vec::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let Some(name) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            anyhow::bail!("Yedek arşivinde güvensiz dosya yolu tespit edildi.");
        };
        let file_name = name
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        if !BACKUP_ITEMS.contains(&file_name) {
            continue;
        }

        let mut buf = Vec::new();
        let remaining = MAX_BACKUP_UNCOMPRESSED_BYTES.saturating_sub(total_bytes);
        let mut limited = (&mut entry).take(remaining + 1);
        limited.read_to_end(&mut buf)?;
        total_bytes = total_bytes.saturating_add(buf.len() as u64);
        if total_bytes > MAX_BACKUP_UNCOMPRESSED_BYTES {
            anyhow::bail!("Yedek arşivi izin verilen boyut sınırını aşıyor.");
        }

        entries.push((file_name.to_string(), buf));
    }

    if entries.is_empty() {
        anyhow::bail!("Yedek arşivinde geri yüklenecek geçerli dosya bulunamadı.");
    }

    Ok(entries)
}

/// Doğrulanmış yedek girdilerini hedef klasöre geçici dosya üzerinden yazar.
pub fn write_extracted_backup(entries: &[(String, Vec<u8>)], target_dir: &Path) -> Result<usize> {
    fs::create_dir_all(target_dir).context("Hedef veri dizini oluşturulamadı")?;

    for (file_name, buf) in entries {
        let dest = target_dir.join(file_name);
        let tmp = target_dir.join(format!("{}.restore.tmp", file_name));
        {
            let mut out = File::create(&tmp)
                .with_context(|| format!("Geri yükleme geçici dosyası açılamadı: {}", file_name))?;
            if let Err(e) = out.write_all(buf) {
                drop(out);
                let _ = fs::remove_file(&tmp);
                return Err(e)
                    .with_context(|| format!("Geri yükleme dosyası yazılamadı: {}", file_name));
            }
        }
        if let Err(e) = fs::rename(&tmp, &dest) {
            let _ = fs::remove_file(&tmp);
            return Err(e)
                .with_context(|| format!("Geri yükleme dosyası kaydedilemedi: {}", file_name));
        }
    }

    Ok(entries.len())
}

/// Şifreli `.kukla-backup` arşivini doğrular ve hedef klasöre geri yükler.
pub fn restore_encrypted_backup(
    backup_path: &Path,
    target_dir: &Path,
    password: &str,
) -> Result<usize> {
    let entries = extract_encrypted_backup(backup_path, password)?;
    write_extracted_backup(&entries, target_dir)
}
