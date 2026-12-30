# Kukla — Mimari ve Geliştirici Rehberi

## Mimari Genel Bakış

```text
Svelte 5 (UI)  ←→  Tauri 2 (IPC)  ←→  Rust backend
                                         ├── Bedesten & Yargıtay API istemcileri
                                         ├── opencode serve v2.7 (yerel YZ)
                                         ├── OpenAI uyumlu bulut YZ istemcisi (SSRF korumalı)
                                         ├── Candle + all-MiniLM-L6-v2 (yerel embedding, 384 boyut)
                                         ├── SQLite + vector store
                                         └── Argon2id + ChaCha20-Poly1305 şifreleme
```

## YZ Altyapısı (`opencode` ve Bulut Sağlayıcılar)

YZ özellikleri harici bir ücretli servis gerektirmeden yerel **opencode** üzerinden çalışır:

- Uygulama ilk YZ isteğinde (veya açılışta arka planda) sunucuyu kontrol eder; ulaşılamıyorsa gizli bir alt süreç olarak kendisi başlatır ve uygulama kapanınca durdurur.
- Kendi terminalinizden başlattığınız çalışan bir sunucunuz varsa ona dokunulmaz.
- Windows'ta `opencode.exe` / `opencode.cmd` otomatik çözümlenir; `opencode v2.7` için süreç bazlı `OPENCODE_SERVER_PASSWORD` (Basic Auth), `/api/info` sağlık kontrolü ve `/api/model/default` desteği yerleşiktir.
- Farklı port için `KUKLA_OPENCODE_URL=http://127.0.0.1:5000` ortam değişkeni kullanılabilir (varsayılan olarak `4096–4099` denenir).
- Modeli **Ayarlar → YZ Altyapısı** bölümünden seçebilirsiniz; seçilmezse sunucunun varsayılan modeli kullanılır.
- `opencode` kurulu değilse çevrimiçi/yerel arama ve araçlar çalışmaya devam eder; alternatif olarak **Ayarlar → YZ Altyapısı** altından OpenRouter (`:free`), Groq, Google Gemini veya özel OpenAI uyumlu HTTPS uç noktası tanımlanabilir.
- Bulut sağlayıcı yapılandırıldığında özet, dilekçe, risk inceleme ve karar karşılaştırma bu sağlayıcıyla çalışır; sohbette ise yalnızca **İnternet modu** açıkken kullanılır.

## Yerel Embedding Modeli

Semantik arama ve indeksleme yerel CPU üzerinde çalışır: **all-MiniLM-L6-v2** (384 boyut, Candle). İlk kullanımda **Ayarlar → YZ Altyapısı → "Embedding Modelini İndir"** ile ~87 MB indirilir:

```text
%LOCALAPPDATA%\kukla\models\all-MiniLM-L6-v2\   # config.json, tokenizer.json, model.safetensors
```

Eski 1024 boyutlu vektörler otomatik olarak atılır; böyle bir durumda kararları yeniden indekslemeniz gerekir.

## Veri Konumu (Windows)

Varsayılan dizin: `%APPDATA%\Kukla\`

| Dosya | Açıklama |
|---|---|
| `auth.json` | Şifre hash + şifreleme tuzu |
| `kukla.db.enc` | Kilitliyken şifreli veritabanı (oturum içi sohbet, dava dosyaları ve şifreli API anahtarlarını içerir) |
| `kukla.db` | Oturum açıkken **SQLCipher** (sayfa bazlı AES-256) biçiminde; çökme olsa bile diskte düz metin kalmaz |
| `kukla.db.pre-sqlcipher.enc` | Eski düz SQLite'tan SQLCipher'a tek seferlik göçten önce alınan şifreli yedek |
| `vectors.bin.enc` | Şifreli vektör deposu (kilitliyken) |
| `audit.enc` | Şifreli denetim kayıtları (PII minimize edilmiş) |

Sohbet verileri (`chat_sessions`, `chat_messages`), dava dosyaları ve API anahtarları (`ai_secrets`) aynı şifreli veritabanında saklanır. API anahtarları arayüze hiçbir zaman tam olarak döndürülmez (yalnızca tanımlı durumu + maskeli son karakterler gösterilir).

## Test ve Kalite

```bash
npm run test:rust      # Rust testleri (154 test)
npm run check:rust     # Clippy lint
npm run check          # Svelte şablon kontrolleri (svelte-check)
npm run build          # Frontend derleme

# Canlı ağ testleri (sunucu/API gerektirir, kapalıysa zarifçe atlanır):
cargo test --tests --manifest-path src-tauri/Cargo.toml -- --ignored
```

Windows'ta paralel derleme sırasında bellek/disk belleği dosyası hatası (`os error 1455`) görülürse `-j 2` kullanın:

```powershell
cargo test --tests -j 2 --manifest-path src-tauri/Cargo.toml
```

CI: GitHub Actions (`.github/workflows/ci.yml`) — `svelte-check`, `build`, `cargo test`, `clippy`, `cargo audit`. Yerel commit öncesi kapı: `.githooks/pre-commit` (`gitleaks`).

## Bilinen Sınırlamalar

- PDF dışa aktarım Windows sistem fontu (Arial/Segoe) kullanır; font bulunamazsa ASCII karakterlerle sınırlı olabilir.
- LanceDB yerine bellek içi vektör deposu + bincode kalıcılığı kullanılır.
- Yerel OCR özelliği Windows WinRT OCR motoru ve Türkçe dil paketi gerektirir.
- Çok büyük kararlarda (~500 sayfa+) indeksleme uzun sürebilir.
