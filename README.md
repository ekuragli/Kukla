# Kukla — İçtihat Arama ve Hukuk Çalışma Asistanı

Kukla, avukatlar için yerel çalışan, şifreli ve yapay zeka destekli bir içtihat arama ve hukuk çalışma masaüstü uygulamasıdır (Tauri 2 + Rust + Svelte 5). Dava özetinizi yazarak Yargıtay/Danıştay kararlarını arayabilir, belge inceleyebilir, dilekçe taslağı ve özet üretebilirsiniz.

## Özellikler

- **Hibrit içtihat arama:** Bedesten (çevrimiçi) + yerel semantik arama (`all-MiniLM-L6-v2`, 384 boyut), anahtar kelime re-ranking ile birleştirilir.
- **YZ özet, dilekçe ve sohbet (`Ctrl+J`):** Yerel arşivden RAG destekli çok turlu sohbet, ratio decidendi çıkarımı, çoklu içtihatlı dilekçe + HMK kontrol listesi; arka uç olarak yerel `opencode` veya ücretsiz bulut sağlayıcıları (OpenRouter `:free`, Groq, Gemini, özel OpenAI uyumlu HTTPS uç noktası) seçilebilir.
- **İsteğe bağlı internet araştırması:** Sohbette açık onay ile açıldığında sorular Tavily üzerinden internette de aranır.
- **Dava çalışma alanı:** Dava klasörleri, ekli kararlar (lehe/aleyhe/nötr), süre/duruşma takibi, `.ics` takvim dışa aktarımı, masraf-avans defteri, müvekkil raporu, kronoloji/delil listesi ve şablon kütüphanesi.
- **Hukuk hesaplayıcıları:** Güncellenebilir tarifelerle süre, işçilik (kıdem/ihbar), harç/AAÜT, faiz, icra kapak, arabuluculuk ve kira/TÜFE.
- **Belge inceleme ve gizlilik:** Windows yerel OCR (taranmış PDF/görsel), belge karşılaştırma (diff), sözleşme/bilirkişi risk incelemesi, mevzuat atıf önizleme ve KVKK yerel anonimleştirici.
- **Dönüştürücü ve dışa aktarım:** PDF · DOCX · TXT · UYAP `.udf` ↔ TXT / DOCX / PDF / `.udf`.
- **Şifreli kasa ve yedekleme:** Argon2id + ChaCha20-Poly1305 ile yerel veri şifreleme, otomatik kilit ve taşınabilir `.kukla-backup` yedeği.

## Kurulum ve Çalıştırma

**Gereksinimler:** [Node.js](https://nodejs.org/) 20+ · [Rust](https://rustup.rs/) 1.92+ · (opsiyonel) [opencode](https://opencode.ai/)

```bash
npm install          # Bağımlılıklar
npm run tauri:dev    # Geliştirme modu (Tauri + Vite)
npm run tauri:build  # Masaüstü kurulum paketi (.msi + .exe)
```

> YZ özellikleri için `opencode` kurulu değilse arama, hesaplayıcılar, dönüştürücü ve dava çalışma alanı çalışmaya devam eder; sohbet ve YZ araçları için Ayarlar → YZ Altyapısı altından bulut sağlayıcı da tanımlanabilir.

## Gizlilik ve Güvenlik

- Hassas tüm Tauri IPC komutları oturum doğrulaması gerektirir; 15 dk hareketsizlikte veya pencere kapatıldığında veriler otomatik şifrelenir.
- Kişisel karar arşivi varsayılan kapalıdır (Ayarlar'dan KVKK onayıyla açılır).
- Sohbette "İnternet" modu yalnızca kullanıcı açıkça onayladığında çalışır; yüklenen belgeler hiçbir koşulda otomatik paylaşılmaz.
- API anahtarları şifreli SQLite içinde saklanır ve arayüze hiçbir zaman tam olarak döndürülmez; özel bulut uç noktalarında IPv4/IPv6/DNS SSRF koruması etkindir.
- Üretim derlemesinde DevTools kapalıdır, CSP etkindir; dosya/ZIP bomb sınırları ve PII minimize edilmiş denetim günlüğü uygulanır.

## Dokümantasyon

- [docs/MIMARI.md](docs/MIMARI.md) — mimari, `opencode` / bulut sağlayıcılar, embedding, veri konumu, testler ve sınırlamalar
- [docs/RELEASE.md](docs/RELEASE.md) — Tauri Updater, imzalama anahtarları ve GitHub Actions release rehberi
- [docs/TEHDIT-MODELI.md](docs/TEHDIT-MODELI.md) — tehdit modeli
- [docs/OLAY-MUDAHALE.md](docs/OLAY-MUDAHALE.md) — olay müdahale planı
- [docs/PR-CHECKLIST.md](docs/PR-CHECKLIST.md) — PR / merge kontrol listesi
- [TODO.md](TODO.md) — durum ve sıradaki işler

## Lisans

MIT
