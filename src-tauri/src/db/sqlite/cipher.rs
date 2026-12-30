//! SQLCipher (sayfa bazlı AES-256) desteği ve düz SQLite → SQLCipher göçü.
//!
//! Anahtar, oturum parolasından türetilen 32 baytlık depolama anahtarıdır
//! (ham anahtar biçimi: `x'<64 hex>'`; SQLCipher KDF'i atlanır).

use anyhow::{bail, Context, Result};
use rusqlite::{Connection, OpenFlags};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::MetadataDb;
use crate::core::encryption::EncryptionService;

const SQLITE_MAGIC: &[u8; 16] = b"SQLite format 3\0";

/// Göç sonucu (günlük ve testler için).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CipherState {
    /// Dosya yoktu; yeni şifreli veritabanı oluşturulacak.
    Fresh,
    /// Dosya zaten SQLCipher biçiminde ve anahtarla açıldı.
    AlreadyEncrypted,
    /// Düz SQLite dosyası SQLCipher biçimine dönüştürüldü.
    Migrated,
}

fn hex_key(key: &[u8; 32]) -> String {
    key.iter().map(|b| format!("{b:02x}")).collect()
}

fn key_pragma(key: &[u8; 32]) -> String {
    format!("PRAGMA key = \"x'{}'\";", hex_key(key))
}

fn sql_quote_path(path: &Path) -> String {
    path.to_string_lossy().replace('\'', "''")
}

fn sidecar(path: &Path, suffix: &str) -> PathBuf {
    PathBuf::from(format!("{}{}", path.display(), suffix))
}

fn remove_with_sidecars(path: &Path) {
    let _ = std::fs::remove_file(path);
    for suffix in ["-wal", "-shm", "-journal"] {
        let _ = std::fs::remove_file(sidecar(path, suffix));
    }
}

/// Dosyanın ilk 16 baytı `SQLite format 3\0` ise düz SQLite'tır.
pub fn has_plain_sqlite_header(path: &Path) -> bool {
    use std::io::Read;
    let Ok(mut file) = std::fs::File::open(path) else {
        return false;
    };
    let mut head = [0u8; 16];
    file.read_exact(&mut head).is_ok() && &head == SQLITE_MAGIC
}

/// Dosya verilen anahtarla SQLCipher olarak açılıp okunabiliyor mu?
pub fn opens_with_key(path: &Path, key: &[u8; 32]) -> bool {
    let Ok(conn) = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    ) else {
        return false;
    };
    if conn.execute_batch(&key_pragma(key)).is_err() {
        return false;
    }
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0))
        .is_ok()
}

fn table_count(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get(0))?)
}

impl MetadataDb {
    /// SQLCipher anahtarıyla açar (dosya yoksa şifreli olarak oluşturur).
    pub fn connect_encrypted(path: &Path, key: &[u8; 32]) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).context("Veritabanı dizini oluşturulamadı")?;
        }
        let conn = Connection::open(path).context("SQLCipher veritabanı açılamadı")?;
        conn.execute_batch(&key_pragma(key))
            .context("SQLCipher anahtarı uygulanamadı")?;
        table_count(&conn).context("Anahtar yanlış veya veritabanı bozuk")?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")
            .context("Failed to set PRAGMA")?;
        let db = MetadataDb {
            conn: Mutex::new(conn),
        };
        db.initialize_tables()?;
        Ok(db)
    }
}

/// Düz SQLite dosyasını yerinde SQLCipher biçimine dönüştürür.
///
/// Sıra: (1) düz dosyadan `sqlcipher_export` ile geçici şifreli kopya, (2) kopyayı
/// anahtarla doğrula (`quick_check` + tablo sayısı), (3) düz içeriğin AES ile
/// şifrelenmiş yedeğini `<ad>.pre-sqlcipher.enc` olarak yaz, (4) düz dosyayı sil
/// ve kopyayı yerine koy. Herhangi bir adım başarısız olursa özgün dosya değişmez.
pub fn migrate_plain_to_encrypted(path: &Path, key: &[u8; 32]) -> Result<()> {
    let tmp = sidecar(path, ".cipher-tmp");
    remove_with_sidecars(&tmp);

    let plain_tables = {
        let conn = Connection::open(path).context("Düz veritabanı açılamadı")?;
        conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);").ok();
        let tables = table_count(&conn)?;
        conn.execute_batch(&format!(
            "ATTACH DATABASE '{}' AS encrypted KEY \"x'{}'\";\
             SELECT sqlcipher_export('encrypted');\
             DETACH DATABASE encrypted;",
            sql_quote_path(&tmp),
            hex_key(key)
        ))
        .context("sqlcipher_export başarısız")?;
        tables
    };

    let verify = (|| -> Result<()> {
        let conn = Connection::open(&tmp)?;
        conn.execute_batch(&key_pragma(key))?;
        let status: String = conn.query_row("PRAGMA quick_check(1);", [], |r| r.get(0))?;
        if !status.eq_ignore_ascii_case("ok") {
            bail!("şifreli kopya quick_check başarısız: {status}");
        }
        let cipher_tables = table_count(&conn)?;
        if cipher_tables != plain_tables {
            bail!("tablo sayısı uyuşmuyor (düz {plain_tables}, şifreli {cipher_tables})");
        }
        Ok(())
    })();
    if let Err(e) = verify {
        remove_with_sidecars(&tmp);
        return Err(e).context("SQLCipher göç doğrulaması başarısız; özgün dosya korundu");
    }

    let backup = sidecar(path, ".pre-sqlcipher.enc");
    if !backup.exists() {
        let plain_bytes = std::fs::read(path).context("Düz dosya yedek için okunamadı")?;
        let encrypted = EncryptionService::encrypt_bytes(key, &plain_bytes)?;
        std::fs::write(&backup, encrypted).context("Şifreli yedek yazılamadı")?;
    }

    remove_with_sidecars(path);
    if let Err(e) = std::fs::rename(&tmp, path) {
        // Geri alma: yedekten düz dosyayı yeniden üret.
        if let Ok(enc) = std::fs::read(&backup) {
            if let Ok(plain) = EncryptionService::decrypt_bytes(key, &enc) {
                let _ = std::fs::write(path, plain);
            }
        }
        return Err(e).context("Şifreli veritabanı yerine konamadı; yedekten geri yüklendi");
    }
    Ok(())
}

/// `kukla.db` dosyasının SQLCipher biçiminde olmasını sağlar (gerekirse göç eder).
pub fn ensure_encrypted(path: &Path, key: &[u8; 32]) -> Result<CipherState> {
    if !path.exists() || std::fs::metadata(path).map(|m| m.len() == 0).unwrap_or(false) {
        return Ok(CipherState::Fresh);
    }
    if !has_plain_sqlite_header(path) {
        if opens_with_key(path, key) {
            return Ok(CipherState::AlreadyEncrypted);
        }
        bail!("Veritabanı SQLCipher anahtarıyla açılamadı (parola yanlış veya dosya bozuk).");
    }
    migrate_plain_to_encrypted(path, key)?;
    Ok(CipherState::Migrated)
}
