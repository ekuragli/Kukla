# Kukla — Yayınlama ve Otomatik Güncelleme (Updater) Rehberi

Kukla, Tauri Updater ile imzalı güncellemeleri destekler. Kullanıcılar **Ayarlar → Güncellemeler** bölümünden manuel kontrol yapabilir.

## İmzalama Anahtarları

Anahtarlar `src-tauri/keys/` altında bulunur:

| Dosya | Açıklama |
|---|---|
| `kukla.key` | Özel anahtar — `.gitignore` (`keys/*.key`) ile dışlanır; **asla paylaşmayın veya commit etmeyin** |
| `kukla.key.pub` | Genel anahtar — `src-tauri/tauri.conf.json` içinde `pubkey` olarak kullanılır; repoda bulunması güvenlidir |

Yeni anahtar çifti üretmek için:

```bash
npx tauri signer generate -w src-tauri/keys/kukla.key
```

## Yerel İmzalı Release Derleme

Windows PowerShell:

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY = "src-tauri/keys/kukla.key"
npm run tauri:build
```

Derleme sonrası `src-tauri/target/release/bundle/` altında `.exe` ve `.exe.sig` dosyaları oluşur.

## Manuel Yayınlama

1. GitHub Release oluşturun (ör. tag: `v0.2.2`).
2. `Kukla_*_x64-setup.exe` ve `.sig` dosyasını yükleyin.
3. `updater/latest.json.example` şablonunu kopyalayıp `latest.json` olarak düzenleyin:
   - `version`: yeni sürüm numarası
   - `platforms.windows-x86_64.url`: installer URL'si
   - `platforms.windows-x86_64.signature`: `.sig` dosyasının **içeriği** (dosya yolu değil)
4. `latest.json` dosyasını release'e `latest.json` adıyla ekleyin.

Endpoint `src-tauri/tauri.conf.json` → `plugins.updater.endpoints` içinde yapılandırılır:

```text
https://github.com/ekuragli/Kukla/releases/latest/download/latest.json
```

## GitHub Actions ile Otomatik Release

`v*` tag'i push edildiğinde `.github/workflows/release.yml` çalışır:

1. Test + `clippy` doğrulaması
2. İmzalı Windows build (NSIS `.exe` + `.sig`)
3. `latest.json` oluşturma ve yükleme
4. **Draft** GitHub Release oluşturma

**Gerekli repository secrets:**

| Secret | Açıklama |
|---|---|
| `TAURI_SIGNING_PRIVATE_KEY` | `kukla.key` dosyasının tam içeriği |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Anahtar şifresi (boşsa boş bırakın) |

**Repository ayarı:** Settings → Actions → General → Workflow permissions → **Read and write permissions**.

**Release adımları:**

```bash
# Sürümü güncelle (package.json + src-tauri/Cargo.toml + src-tauri/tauri.conf.json)
git tag v0.2.2
git push origin v0.2.2
```

Workflow tamamlandıktan sonra draft release'i inceleyip **Publish release** ile yayınlayın. Updater yalnızca yayınlanmış release'leri görür.
