# TODO — kukla

## Durum

- 2026-12-25: Kritik FK (`case_id: None`), `devtools: false`, Türkçe UTF-8 `extract_section`, eksik `require_auth` (`export_petition_draft`, `abort_ai_request`), `convert` çıktı yolu doğrulaması, ölü `search.rs` temizliği ve `audit.enc` yol/temizlik/`rekey` düzeltmeleri tamamlandı.
- 2026-12-25: Büyük Rust dosyaları ve Svelte bileşenleri bölündü; tüm `clippy` uyarıları temizlendi (**0 uyarı**).
- 2026-12-25: `custom` bulut sağlayıcı `base_url` SSRF/IPv6/metadata sertleştirmesi tamamlandı (`core/cloud_llm/ssrf.rs`, `redirect::Policy::none()`, DNS egress kontrolü).
- 2026-12-25: Geçici HTML/artık `*.enc.tmp` temizliği (`cleanup_ephemeral_artifacts`) ve çökme sonrası düz metin tespiti (`has_unsealed_plaintext`) eklendi.
- 2026-12-25: `.github/workflows/ci.yml` ve gizli veri taraması (`.githooks/pre-commit`) etkinleştirildi.
- 2026-12-25: Bedesten Yargıtay arama yönlendirmesi, noktalama temizliği, rozet düzeltmesi ve Tauri JS/Rust sürüm hizalaması tamamlandı.
- 2026-12-27: Güvenlik sertleştirmeleri tamamlandı:
  - 50 MB girdi dosya sınırı (`path_validation.rs`), 32 MB ZIP bomb ve 4.096 girdi sınırı (`udf.rs`, `docx_read.rs`).
  - Audit log KVKK/PII minimizasyonu (`chars/ext + fnv1a_hex`, `core/audit/mod.rs`) ve `account_locked_300s` denetim uyarısı (`commands/auth.rs`).
  - Çalıştırılabilir güvenlik/DR tatbikat testleri (`src-tauri/tests/security_pentest.rs`).
  - 2026-12-26 tarihli `RUSTSEC-2026-0724` (`zbus 5.16.0`, Linux/BSD-yalnız D-Bus) triyajlandı; `tauri-plugin-opener 2.7.3`'te bile `zbus="5.9"` sabit olduğu ve Windows derlemesinde bulunmadığı için belgeli istisna olarak kaydedildi.
  - [docs/OLAY-MUDAHALE.md](docs/OLAY-MUDAHALE.md) oluşturuldu.
- 2026-12-28: Paket 1–5 tamamlandı: UYAP `.udf` yazıcı, 7 güncellenebilir hesaplayıcı, KVKK yerel anonimleştirici, dava çalışma alanı, çoklu içtihatlı dilekçe + HMK kontrolü, şifreli `.kukla-backup`, Windows OCR, belge diff & risk inceleme, mevzuat önizleme, `.ics` takvim, masraf-avans defteri, müvekkil raporu, kronoloji/delil listesi ve şablon kütüphanesi.
- 2026-12-29: Güvenlik ve güvenilirlik düzeltmeleri:
  - İki aşamalı güvenli yedek geri yükleme (`extract_encrypted_backup` + `write_extracted_backup`), yol/boyut doğrulaması, atomik yedek yazımı ve geri yükleme sonrası otomatik kilit ekranına dönüş.
  - `open_decision_in_browser` için `http://`/`https://` URL şema doğrulaması (`validate_external_http_url`).
  - KVKK anonimleştiricide satır sonu (`\r\n`/`\n`), sekme (`\t`) ve ayraç (`<>`, `()`) bitişiğindeki e-posta/plaka maskeleme düzeltmesi.
  - Genel `.ics` dışa aktarımında `LIMIT 20` kesintisi kaldırıldı (`list_open_deadlines`) ve klasör bazlı dışa aktarımda kapalı süreler filtrelendi.
  - Mevzuat atıf çıkarıcıda kompakt `m.138` / `md.25` biçimleri desteklendi (`extract_compact_article`).
  - Seçici `Cargo.lock` güncellemesi ile tüm `unsound` ve `yanked` uyarıları kapatıldı.
  - `opencode v2.7` Basic Auth / API uyumu, Windows ikili çözümleme, bulut sağlayıcı yönlendirmesi ve SSE CRLF düzeltmesi tamamlandı.
  - `README.md` sadeleştirildi; teknik ve release rehberleri `docs/MIMARI.md` ve `docs/RELEASE.md` altına taşındı.

## Sıradaki

- İsteğe bağlı yeni imzalı sürüm / GitHub Release (`v0.2.2` veya `v0.3.0`).
- `tauri-plugin-opener` `zbus 6.x` desteği yayınladığında `RUSTSEC-2026-0724` istisnasının kaldırılması.
- İsteğe bağlı oturum içi düz metin SQLite riskini sıfırlamak için SQLCipher değerlendirmesi.

## Bağlantılar

- [README.md](README.md) — proje özeti ve hızlı başlangıç
- [docs/MIMARI.md](docs/MIMARI.md) — mimari, `opencode` / bulut sağlayıcılar, testler
- [docs/RELEASE.md](docs/RELEASE.md) — sürüm yayınlama ve Tauri Updater
- [docs/TEHDIT-MODELI.md](docs/TEHDIT-MODELI.md) — tehdit modeli
- [docs/OLAY-MUDAHALE.md](docs/OLAY-MUDAHALE.md) — olay müdahale planı
