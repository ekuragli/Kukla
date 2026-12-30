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
- 2026-12-30: v0.3.0 sürümü hazırlandı (Aşama 1–7, Dalga 1–4 ve SQLCipher sayfa bazlı şifreleme).

## Sıradaki

### Sorgu ve Arama Motoru Dönüşüm Planı (Carbon + Neon + Opus Sentezi)

#### Aşama 0 — Canlı Bedesten API Doğrulama Bulguları (2026-12-30)
- [x] `pageNumber` **1-tabanlı** (`pageNumber=1` → `start=0`, `pageNumber=2` → `start=10`).
- [x] `pageSize` en az **50**'ye kadar destekleniyor (`pageSize=20` ve `50` doğrulandı).
- [x] `kararTarihiStart/End` **ISO 8601** zorunlu (`2024-01-01T00:00:00.000Z` → 5.850 sonuç; `01.01.2024` → `ADALET_EMPTY_EXCEPTION`).
- [x] `sortFields: ["KARAR_TARIHI"]` + `sortDirection: "desc"` çalışıyor (en yeni kararlar en üstte).
- [x] Çift tırnak (`"aşırı ifa güçlüğü"`) çalışıyor (1.281 sonuç); `/` karakteri (`2023/1245`) reddediliyor (`ADALET_PARAMETER_VALIDATION_EXCEPTION`).
- [x] `İİK 62` ve `iik 62` birebir aynı sonucu döndürüyor (776.851).
- [x] `ISTINAFCEZA` 0 sonuç döndürüyor; `YARGITAYKARARI`, `DANISTAYKARAR`, `ISTINAFHUKUK`, `YERELHUKUK`, `KYB` geçerli (toplam 231.607).
- [x] ~13 hızlı ardışık istekten sonra `HTTP 429 Too Many Requests` dönüyor (rate-limit gerçek).

#### Aşama 1 — Güven, Doğruluk ve Erişim Temeli
**Blok 1 (Çekirdek Hata Düzeltmeleri & Dürüst Skorlama — Tamamlandı 2026-12-30):**
- [x] Türkçe büyük/küçük harf (`İ→i`, `I→ı`), şapkalı harf (`â/î/û`) ve ikincil ASCII katlaması (`core/rag/hybrid.rs`)
- [x] PDF `build_suggested_query` için KVKK/PII temizliği ve dilekçe başlık ayıklama (`core/pdf/mod.rs`)
- [x] Bedesten ISO 8601 tarih, `pageSize=20`, `KARAR_TARIHI` sıralama, dengeli tırnak koruma, `<style>`/entity HTML temizliği (`core/bedesten/client.rs`)
- [x] Sahte `%` skorunun kaldırılması; `online_rank` ve `total_online` eklenmesi; `canonical_key` dedupe + yerel `snippet` taşıma
- [x] Yerel vektör aramasında `daire`/`year` filtrelerinin ve `rerank_hits`'in bağlanması; belge başına en iyi chunk (çoklu chunk istilası önlemi)
- [x] Sayfa 2+ yerel tekrarını kaldırma; `MIN_QUERY_CHARS` 10 → 3; `search_history` kaydını aktif etme
- [x] "Mahkeme: Tümü" = `YARGITAYKARARI` + `DANISTAYKARAR` + `ISTINAFHUKUK` + `YERELHUKUK` + `KYB`; Ceza/İBK/Danıştay daireleri ve sıralama filtresi
- [x] İstemci filtrelerinde (`esas_no`, `karar_no`, `score_min/max`) gereksiz Bedesten isteğini kesme
- [x] `ComparisonDrawer`: boş metinle LLM çağrısını engelleme, eksik Bedesten metnini önce çekme

**Blok 2 (Erişim, FTS5 ve Güvenli Önizleme — Tamamlandı 2026-12-30):**
- [x] 3-niyetli yapısal sorgu (`Künye`, `Madde`, `Olay Anlatımı`) + düzenlenebilir sorgu chip'leri (`core/search/query_analyzer.rs`, `legal_tables.rs`, `QueryChipsBar.svelte`)
- [x] Beyaz liste tabanlı PII kapısı + giden sorgu önizlemesi (TCKN/IBAN/tel/e-posta/plaka + taraf başlık + özel ad süzgeci; 0 sızıntı)
- [x] 2–3 sorgu varyantıyla aday havuzu genişletme + kalıcı zlib karar metin önbelleği (`decision_documents`, LRU 3.000) + kontrollü ilk 10 kart arka plan metin doğrulama (`Semaphore(2)`, 220 ms ara, 429'da 60 sn devre kesici, `search://card-hydrated`)
- [x] İki sütunlu SQLite FTS5 (`citation_statutes`, `text_folded`, `text_f6` olumsuzluk eki istisnası `_neg`, `text_ascii`) + BM25 & `[[...]]` vurgulu özet (`db/sqlite/fts.rs`)
- [x] Yalnız hüküm bölümünden alıntılı `BOZMA`/`ONAMA`/BAM sonucu (`belirsiz` seçeneğiyle, `KARŞI OY` / `DEĞİŞİK GEREKÇE` ayrımı) + ayrı `İBK`/`HGK`/`Kurul` katmanı (`core/search/verdict.rs`, `ResultCard.svelte`)
- [x] 40 sorguluk altın benchmark (`eval/golden_queries.json`, `tests/search_benchmark.rs`): `Recall@20=1.000`, `nDCG@10=0.988`, `MRR=0.983`, `critical_misses=0`, `pii_leaks=0`, `filter_leaks=0`, `verdict_fp=0`, `negation_leaks=0`

#### Aşama 2 — Ölçülü Semantik Yükseltme & Depolama Sağlamlığı
- [x] `intfloat/multilingual-e5-small` varsayılan embedding profili (token-bazlı 380–420 cümle sınırı korumalı parçalama + künye ön eki, `query:`/`passage:` asimetrik ön ekler, `KKLV2` `model_id` başlıklı atomik `vectors.bin`)
- [x] Opsiyonel Türk Hukuku Pro profili (`newmindai/Mursit-Base-TR-Retrieval` ModernBERT, 768 boyut, `Ayarlar > YZ Altyapısı` seçici)
- [x] Çökme-dayanıklı atomik depolama ve `PRAGMA quick_check` kurtarma koruması (daha yeni geçerli `kukla.db` eski `.enc` ile ezilmez; `storage_resilience.rs`)
- [x] `bundled-sqlcipher` sayfa bazlı şifreleme göçü (2026-12-30): `rusqlite` → `bundled-sqlcipher-vendored-openssl`; `db/sqlite/cipher.rs` (`sqlcipher_export` + doğrulama + şifreli `.pre-sqlcipher.enc` yedek), `tests/sqlcipher_migration.rs`. Windows derleme önkoşulu: NASM + Strawberry Perl (CI adımı eklendi). Not: dış `kukla.db.enc` AES katmanı şimdilik korunuyor (çift katman); ileride kaldırılabilir.

#### Aşama 3 — Fark Yaratan Hukuk Özellikleri (Tamamlandı 2026-12-30)
- [x] Atıf Denetçisi & yerel atıf grafı ("Türk Shepard's"): `core/legal_intel/citations.rs`, `db/sqlite/legal_intel.rs`, `DecisionIntelCard.svelte`
- [x] Ayırt Edici Olgu Matrisi (doğrulanmış alıntılı olgu farkı + deterministik hüküm & bozma sebebi): `commands/compare_decisions.rs`, `ComparisonDrawer.svelte`
- [x] Bozma Sebebi Atlası (8 kategori + metin alıntısı): `core/legal_intel/reversal_atlas.rs`
- [x] Yargı Yolu / BAM kesinlik farkındalığı (`kesin`, `HMK 362`, `temyiz_acik`) ve faset istatistiği (`SearchIntelBar.svelte`)
- [x] Olay tarihine göre zaman yolculuğu (TBK/BK, HMK/HUMK, TTK/eTTK, TMK/eMK, İşK/1475 m.14, TCK/eTCK, TKHK/4077, SMK/556 KHK, %25 kira tavanı): `core/legal_intel/time_travel.rs`
- [x] İçtihat Alarmı (`precedent_alerts` SQLite + Bedesten yeni karar farkı) ve AYM Bilgi Bankası atıf/arama entegrasyonu (`core/legal_intel/aym.rs`, `commands/legal_intel.rs`)

#### Aşama 4 — Dalga 1: Evrak Masası, Süre Nöbetçisi & Sabah Brifingi, Büro `.udf` Hafızası, `Av.K. 38` & `HMK 74` (Tamamlandı 2026-12-30)
- [x] Evrak Masası & Şifreli Dava Belge Kasası (`blobs/<sha256>.enc`, `folder_id` izole FTS5, KVKK m.6 hassasiyet sınıfı, büro `.udf` arşivi salt-okunur tarama + maskeli iskelet çıkarıcı): `core/practice/doc_vault.rs`, `db/sqlite/practice.rs`, `commands/practice_vault.rs`, `CaseDocumentsTab.svelte`
- [x] Süre Nöbetçisi (`UETS` 5. gün kuralı, adli tatil istisnaları `HMK 103/104` & `CMK 331/4`, arife 12:00 uyarısı, zapt ara karar ayrıştırıcı) & **Sabah Brifingi** ekranı (`önerildi → onaylandı`): `core/practice/{deadline_rules,order_parser}.rs`, `MorningBriefingPanel.svelte`
- [x] Menfaat Çatışması (`Av.K. 38`, SHA-256 VKN/TCKN + normalize unvan bulanık eşleşme) & Vekaletname Özel Yetki Kasası (`HMK 74`, birebir alıntılı 11 yetki + dilekçe kapısı): `core/practice/{conflict_check,poa_parser}.rs`, `db/sqlite/practice_parties.rs`, `tests/wave1_practice.rs`

#### Aşama 5 — Dalga 2: Karşı Dilekçe, Çelişki Matrisi & Duruşma Föyü (Tamamlandı 2026-12-30)
- [x] Karşı Dilekçe Parçalayıcı (`HMK 114/116/141/194`, 0 cevapsız iddia dışa aktarım kapısı) & Sahte İçtihat Avcısı (yerel önbellek + Bedesten künye doğrulama): `core/litigation/rebuttal.rs`, `db/sqlite/litigation.rs`, `commands/litigation.rs`
- [x] Tanık/İfade Çelişki Matrisi (`HMK 152`, `CMK 212–213`, tarih/tutar/olumsuzluk çelişkileri) & `F9` Çevrimdışı Duruşma Föyü (düşük-PII baş harf modu + 2 dk duruşma sonrası form): `core/litigation/{contradictions,hearing_brief}.rs`, `CaseLitigationTab.svelte`, `tests/wave2_litigation.rs`

#### Aşama 6 — Dalga 3: Bilirkişi Denetimi, Kanun Yolu & UYAP Son Mil (Tamamlandı 2026-12-30)
- [x] Bilirkişi Raporu Çapraz Denetim (`HMK 281`, deterministik yeniden hesap, `HMK 266`) & Islah / `HMK 107` Bedel Artırım: `core/filing/expert_audit.rs`, `commands/filing.rs`
- [x] Kanun Yolu Kalkanı (`HMK 355` otopsi, yıllık parasal sınır, `İİK 36` Tehir-i İcra, AYM 30 gün) & UYAP Sevk Paketi (`Pre-Flight Gate`, zengin `.udf`, yerel `Ek-1..N` PDF fihristi/paketleme) + Arabuluculuk Son Tutanağı Denetçisi (`HUAK 18/A` + `HMK 107/109` simülatörü): `core/filing/{appeal_autopsy,preflight,mediation_sim}.rs`, `core/udf_write.rs`, `CaseFilingTab.svelte`, `tests/wave3_filing.rs`

#### Aşama 7 — Dalga 4: Kurumsal Sözleşme & İcra Portföyü (Tamamlandı 2026-12-30)
- [x] Sözleşme Müzakere Playbook'u, Türk emredici hukuk kalkanı & gerçek Word `Track Changes` (`.docx` `<w:del>/<w:ins>/<w:comment>`) Redline: `core/commercial/{playbook,docx_redline}.rs`, `commands/commercial.rs`
- [x] İcra Takip Yaşam Döngüsü (`İİK 67/68/78/89/106/356` durum makinesi) & kuruş-hassas `TBK m. 100` hareketli kapak kokpiti: `core/commercial/enforcement_lifecycle.rs`, `db/sqlite/commercial.rs`, `CasePortfolioTab.svelte`, `tests/wave4_commercial.rs`

#### Diğer
- `tauri-plugin-opener` `zbus 6.x` desteği yayınladığında `RUSTSEC-2026-0724` istisnasının kaldırılması.

## Bağlantılar

- [README.md](README.md) — proje özeti ve hızlı başlangıç
- [docs/MIMARI.md](docs/MIMARI.md) — mimari, `opencode` / bulut sağlayıcılar, testler
- [docs/RELEASE.md](docs/RELEASE.md) — sürüm yayınlama ve Tauri Updater
- [docs/TEHDIT-MODELI.md](docs/TEHDIT-MODELI.md) — tehdit modeli
- [docs/OLAY-MUDAHALE.md](docs/OLAY-MUDAHALE.md) — olay müdahale planı
