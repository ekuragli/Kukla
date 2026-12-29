# Tehdit Modeli ve Veri Sınıflandırması — Kukla

**Tarih:** 2026-12-25
**Kapsam:** Kukla v0.2.1 — Tauri 2 (Rust 2021) + Svelte 5 (Vite 8) masaüstü uygulaması

---

## 1. Sistem Kapsamı ve Mimari Özet

Kukla, avukatlar için **yerel öncelikli** bir içtihat arama ve dilekçe taslak asistanıdır. Uygulama konteyner veya dış dinleme portu kullanmaz; tüm kullanıcı verileri yerel diskte (`%APPDATA%\Kukla\`) saklanır.

- **Arayüz:** Svelte 5 (WebView2, CSP etkin, üretimde `devtools: false`).
- **Arka Uç:** Rust / Tauri 2 IPC komutları (`auth_guard::require_auth` korumalı).
- **Depolama:** SQLite (`kukla.db`) + bincode vektör deposu (`vectors.bin`); kilit/kapanış/şifre değişiminde ChaCha20-Poly1305 ile şifrelenir (`kukla.db.enc`, `vectors.bin.enc`).
- **Yerel YZ:** CPU üzerinde `Candle` + `all-MiniLM-L6-v2` (384 boyut) embedding + loopback (`127.0.0.1:4096-4099`) `opencode serve`.
- **İsteğe Bağlı Dış Servisler:** Yargıtay Karar Arama, Adalet Bakanlığı Bedesten API; sohbet oturumunda açık KVKK onayıyla Tavily web arama ve OpenAI uyumlu bulut YZ sağlayıcıları.

---

## 2. Veri Sınıflandırması

| Sınıf | Veri Öğeleri | Depolama Konumu | Koruma |
|---|---|---|---|
| **Çok Gizli** | Kullanıcı ana şifresi | Saklanmaz (bellekte `Zeroizing`) | Argon2id doğrulama & anahtar türetme |
| **Çok Gizli** | `auth.json` (Argon2id hash + 16B salt) | `%APPDATA%\Kukla\auth.json` | Hash + rastgele salt |
| **Çok Gizli** | Şifreli veritabanı ve vektörler | `kukla.db.enc`, `vectors.bin.enc` | ChaCha20-Poly1305 (rastgele 12B nonce, atomik rename) |
| **Çok Gizli** | Tavily & bulut sağlayıcı API anahtarları | `ai_secrets` tablosu (`kukla.db`) | Şifreli DB; arayüze yalnız son 4 karakter (`mask_key`) döner |
| **Çok Gizli** | Updater imzalama özel anahtarı | Geliştirici / CI secret (`src-tauri/keys/kukla.key`) | `.gitignore` dışlaması; repoya commit edilmez |
| **Gizli** | Kişisel arşiv PDF içerikleri ve embedding'ler | `kukla.db`, `vectors.bin` | Varsayılan kapalı; her yüklemede KVKK onayı |
| **Gizli** | Dava özetleri, dilekçe taslakları, sohbet geçmişi | `chat_sessions`, `chat_messages` | Kilitliyken `kukla.db.enc` içinde şifreli |
| **Gizli** | Denetim günlükleri | `%APPDATA%\Kukla\audit.enc` | ChaCha20-Poly1305; açılışta retention temizliği; şifre değişiminde `rekey` |
| **İç** | Uygulama ayarları, arama geçmişi, çevrimiçi önbellek | `app_settings`, `search_history`, `decisions` | Çevrimiçi önbellek 200 kararla sınırlı |
| **Herkese Açık** | Yargıtay / Bedesten karar metinleri, `kukla.key.pub` | Dış API / `tauri.conf.json` | Salt-okunur / imza doğrulama |

---

## 3. Veri Akış Diyagramı (DFD)

```mermaid
flowchart LR
  User["Kullanici (Avukat)"] -->|"Sifre / Sorgu / Dosya"| UI["Svelte 5 UI (WebView2 + CSP)"]
  UI <-->|"Tauri IPC (require_auth)"| Rust["Rust Backend (AppState)"]
  Rust <-->|"Oturum acikken duz, kilitliyken enc"| Vault["Yerel Kasa (%APPDATA%\\Kukla)"]
  Rust <-->|"CPU Embedding"| MiniLM["Candle + all-MiniLM-L6-v2"]
  Rust <-->|"127.0.0.1:4096-4099"| OpenCode["opencode serve (Yerel YZ)"]
  Rust <-->|"HTTPS"| Courts["Yargitay / Bedesten API"]
  Rust -.->|"Yalnizca acik KVKK onayli oturum"| Cloud["Tavily / Bulut LLM (HTTPS)"]
  Rust -->|"Imza dogrulamali HTTPS"| Updater["GitHub Releases (latest.json)"]
```

---

## 4. Saldırı Yüzeyi

1. **Tauri IPC katmanı:** `lib.rs` `invoke_handler` altındaki tüm komutlar.
2. **Yerel dosya sistemi:** PDF/DOCX/TXT/UDF okuma (`upload_pdf`, `personal_archive`, `convert`), rapor/dilekçe/dönüştürme çıktısı yazma.
3. **Loopback HTTP:** `opencode serve` istemcisi (`127.0.0.1:4096-4099`).
4. **Dış HTTPS istemcileri:** Yargıtay, Bedesten, Tavily, OpenRouter/Groq/Gemini/özel OpenAI uyumlu uç nokta, HuggingFace model indirme, Tauri Updater.
5. **Belge ayrıştırıcıları:** `pdf-extract`, `zip`, `quick-xml`, `docx-rs`, `printpdf`.

---

## 5. STRIDE Tehdit Modeli

| Kategori | Tehdit | Mevcut Önlem | Kalan Risk / İzleme |
|---|---|---|---|
| **S**poofing | Yetkisiz kullanıcının yerel uygulamaya erişimi | Argon2id şifre, 12+ karakter/karmaşıklık kuralı, 5 hatada 5 dk kalıcı kilitlenme (`lockout_until.json`), 15 dk otomatik kilit | Disk erişimi olan lokal saldırgan `lockout_until.json` silebilir (offline brute-force Argon2id ile yavaşlatılır) |
| **T**ampering | Şifreli veri/güncelleme paketinin bozulması | ChaCha20-Poly1305 AEAD + atomik `.tmp` rename; Tauri Updater `minisign` imza doğrulaması | Oturum açıkken düz metin SQLite/vektör dosyası OS kullanıcısına açıktır (isteğe bağlı gelecek iş: SQLCipher) |
| **R**epudiation | Kritik işlemlerin izlenememesi | `AuditLogger` tüm giriş, kilit, arama, özet, dilekçe, dışa aktarma, dönüştürme ve ayar değişikliklerini `audit.enc`'e kaydeder | Oturum öncesi tamponlanan olaylar açılışta anahtarla şifrelenerek yazılır |
| **I**nformation Disclosure | API anahtarlarının / müvekkil verisinin sızması | API anahtarları arayüze dönmez (`mask_key`); DevTools kapalı (`devtools: false`); CSP etkin; bulut/Tavily yalnız oturum bazlı açık onayla aktif | `opencode` veya bulut yanıtlarında prompt enjeksiyonu riskine karşı araç yetkileri reddedilir (`reject_pending_permissions`) |
| **D**enial of Service | Büyük/kötü niyetli dosya veya sonsuz AI beklemesi | PDF >100 sayfa uyarısı; çevrimiçi önbellek 200 karar kotası; HTTP timeout + kullanıcı iptali (`abort_ai_request`); mesaj/prompt karakter sınırları | Çok büyük ZIP/PDF ayrıştırmada bellek/CPU sınırı iyileştirilebilir |
| **E**levation of Privilege | Path traversal, sistem dizinine yazma, kimliksiz komut çağrısı | Tüm hassas komutlarda `require_auth`; `validate_input_path` + `validate_output_path` (`..`, `\0`, uzantı, `canonicalize`, bileşen bazlı sistem dizini bloku) | `custom` bulut `base_url` için SSRF/IPv6/şema doğrulaması etkin (`core/cloud_llm/ssrf.rs`) |

---

## 6. KVKK ve Veri Çıkış Politikası

- **Varsayılan mod (Yerel):** Yüklenen belgeler, dava özetleri ve sohbet soruları cihazdan çıkmaz; yalnızca `127.0.0.1` üzerindeki `opencode serve` ve yerel embedding modeli kullanılır.
- **İnternet modu:** Kullanıcı açık onay vermedikçe (`kukla_web_consent_v1` + oturum bazlı `allow_external = true`) Tavily ve bulut LLM sağlayıcıları çağrılmaz.
- **Kişisel arşiv:** Varsayılan kapalı (`personal_archive_enabled: false`); silme işlemi hem SQLite kaydını hem vektör parçalarını kaldırır.
