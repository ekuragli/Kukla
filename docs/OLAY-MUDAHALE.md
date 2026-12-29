# Olay Müdahale Planı (Incident Response) — Kukla

**Tarih:** 2026-12-27
**Sürüm:** `v0.2.1`

---

## 1. Kapsam ve Sorumlular

Kukla, yerel çalışan Tauri 2 (Rust) + Svelte 5 masaüstü uygulamasıdır. Merkezi bir kullanıcı veritabanı veya çok-kiracılı sunucu işletmez; hassas veriler kullanıcının cihazında `%APPDATA%\Kukla\` altında tutulur.

| Rol | Sorumlu | Görev |
|---|---|---|
| Olay Sorumlusu | Proje Sahibi (Erhan) | Triyaj, sürüm/anahtar iptali, bildirim kararı |
| Teknik Müdahale | Geliştirici / Bakımcı | Yama, güvenlik taraması, imzalı sürüm ve rollback |

---

## 2. 6 Adımlı Olay Müdahale Döngüsü

1. **Tespit:** `audit.enc` içindeki `login_fail` / `account_locked_300s`, `unsealed_plaintext_detected_after_crash` uyarıları, `cargo audit` / `npm audit` / `gitleaks` veya kullanıcı bildirimi.
2. **Triyaj:** Olayın sınıfını (cihaz/parola, API anahtarı, çökme/artık veri, bağımlılık/tedarik zinciri) ve etkilenen veri kapsamını belirle (müvekkil verisi var mı?).
3. **Kontrol (Containment):** Oturumu kilitle (`auth_lock`), şüpheli API anahtarlarını kaldır, gerekirse etkilenen sürümü geri çek.
4. **Ortadan Kaldırma (Eradication):** Parola ve anahtar rotasyonu (`rekey_session` + `audit.enc` rekey), geçici artıkların temizliği (`cleanup_ephemeral_artifacts`), kod yaması.
5. **Kurtarma (Recovery):** Yeni imzalı sürümü yayınla veya önceki imzalı sürüme rollback yap; `npm run check`, `npm run test:rust` ve `npm run check:rust` ile tam doğrulama.
6. **Ders Çıkarma (Post-Mortem):** Kök neden, kapanış kanıtı ve kalıcı regresyon testini `TODO.md` altına işle.

---

## 3. Olay Senaryoları (Playbook'lar)

### 3.1 Master Parola veya Cihaz Erişimi Şüphesi
1. Uygulamayı kilitle (`Ctrl+L` veya kapatma) — `seal_session_data` verileri mühürler.
2. Güçlü yeni bir parola (≥12 karakter, büyük/küçük/rakam/özel) belirle; `auth_set_password` → `rekey_session` hem `kukla.db.enc` / `vectors.bin.enc` hem `audit.enc` dosyalarını yeni anahtarla yeniden şifreler.
3. Eski anahtarla şifreli dosyaların artık açılamadığını doğrula (bkz. `tests/security_pentest.rs::incident_response_drill_crash_forensics_and_emergency_rekey`).

### 3.2 Bulut LLM / Tavily API Anahtarı Sızıntısı
1. **Ayarlar → YZ Altyapısı / Web Arama** üzerinden anahtarı temizle (`set_cloud_key(None)` / `set_web_search_key(None)`).
2. İlgili sağlayıcı panelinden (OpenRouter, Groq, Gemini, Tavily) eski anahtarı derhal iptal et ve yeni anahtar üret.
3. Yeni anahtarı şifreli `ai_secrets` deposuna kaydet; eski anahtarı hiçbir `.env` veya git geçmişinde bırakma (`gitleaks detect --source .`).

### 3.3 Beklenmedik Çökme Sonrası Düz Metin Tespiti
1. Açılışta `unsealed_plaintext_detected_after_crash` uyarısı görülürse uygulama `cleanup_ephemeral_artifacts` ile `tmp/` ve artık `*.enc.tmp` dosyalarını otomatik temizler.
2. Oturumu açıp veri bütünlüğünü kontrol et, ardından uygulamayı normal kapatarak veya `auth_lock` ile verileri yeniden mühürle.
3. Adli inceleme gerekiyorsa silmeden önce `%APPDATA%\Kukla\audit.enc` dosyasının kopyasını güvenli bir alana yedekle.

### 3.4 İmzalı Sürüm Geri Alma (Rollback)
1. Sorunlu GitHub Release'i draft/arşive al veya `latest.json` dosyasını bir önceki doğrulanmış imzalı sürüme döndür.
2. Önceki imzalı `Kukla_*_x64-setup.exe` kurulum paketini yeniden yükle.
3. `.github/workflows/ci.yml` üzerinden düzeltme doğrulandıktan sonra yeni imzalı sürüm yayınla.

---

## 4. KVKK / Yasal Bildirim (72 Saat Kuralı)

Kişisel verilerin yetkisiz kişilerin eline geçtiği tespit edilirse:
1. Veri sorumlusu (hukuk bürosu / kullanıcı) olayı **öğrendiği andan itibaren 72 saat içinde** KVKK Kurumu'na ve etkilenen ilgili kişilere bildirim değerlendirmesi yapar (KVKK m. 12/5).
2. Bildirimde olayın zamanı, etkilenen veri kategorisi, tahmini etki, alınan teknik tedbirler (şifreleme/anahtar rotasyonu) ve iletişim sorumlusu yer alır.
3. Kukla denetim kayıtları (`audit.enc`) KVKK veri minimizasyonu gereği ham sorgu metni ve dosya adı içermez (`chars=<n>,hash=<fnv1a>`, `ext=<ext>,hash=<fnv1a>`).
