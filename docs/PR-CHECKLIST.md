# PR Kontrol Listesi

## Kod kalitesi
- [ ] Dosya ve fonksiyon boyutları sade ve okunabilir
- [ ] Build ve test çıktıları yeşil (`npm run check`, `npm run build`, `npm run check:rust`, `npm run test:rust`)
- [ ] Gereksiz soyutlama veya ölü kod yok

## Güvenlik
- [ ] Hassas IPC komutlarında oturum doğrulaması (`require_auth`) mevcut
- [ ] Gizli veri / anahtar taraması (`gitleaks`) temiz

## Operasyon
- [ ] Hatalar anlamlı Türkçe mesajlarla ele alınıyor, gereksiz debug çıktısı yok
- [ ] İlgili dokümantasyon (`README.md`, `TODO.md`, `docs/`) güncel
