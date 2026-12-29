# kukla

Tauri 2 (Rust 2021, MSRV 1.92) + Svelte 5 (Vite 8) tabanlı yerel içtihat arama masaüstü uygulaması.

## Modül Haritası

- `src-tauri/src/commands/` — Tauri IPC komut katmanı (`auth`, `chat`, `cloud`, `convert`, `export`, `petition`, `unified_search` vb.)
- `src-tauri/src/core/` — İş mantığı (`audit`, `bedesten`, `cloud_llm` + `ssrf`, `docx_read`, `embedding`, `encryption`, `opencode_client`, `rag`, `udf`, `yargitay`)
- `src-tauri/src/db/` — Şifrelenen SQLite (`sqlite/`) ve in-memory vektör deposu (`vector_store.rs`)
- `src-tauri/src/models/` — Veri ve IPC modelleri (`mod.rs`, `ai.rs`)
- `src-tauri/src/utils/` — Yardımcılar ve yol doğrulama (`path_validation.rs`)
- `src/lib/` — Svelte 5 arayüz bileşenleri (`archive/`, `chat/`, `convert/`, `detail/`, `layout/`, `search/`, `settings/`)

## Doğrulama Komutları

- `npm run check` — `svelte-check`
- `npm run build` — Vite üretim derlemesi
- `npm run test:rust` — Rust testleri
- `npm run check:rust` — `cargo clippy --all-targets -- -W clippy::all`
- `npm run audit:rust` — `cargo audit` (Windows 0 zafiyet; 1 Linux-yalnız belgeli istisna: `RUSTSEC-2026-0724`)
