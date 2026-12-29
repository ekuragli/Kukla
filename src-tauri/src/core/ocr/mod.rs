use std::path::Path;

use anyhow::Result;

/// Sistemde kullanılabilir OCR dil etiketlerini döndürür.
#[cfg(windows)]
pub fn ocr_available_languages() -> Vec<String> {
    use windows::Media::Ocr::OcrEngine;
    let Ok(list) = OcrEngine::AvailableRecognizerLanguages() else {
        return Vec::new();
    };
    let count = list.Size().unwrap_or(0);
    let mut langs = Vec::with_capacity(count as usize);
    for i in 0..count {
        if let Ok(lang) = list.GetAt(i) {
            if let Ok(tag) = lang.LanguageTag() {
                langs.push(tag.to_string_lossy());
            }
        }
    }
    langs
}

#[cfg(not(windows))]
pub fn ocr_available_languages() -> Vec<String> {
    Vec::new()
}

/// Görüntü dosyasından (PNG/JPG/JPEG) Windows OCR ile metin çıkarır.
#[cfg(windows)]
pub fn ocr_image_file(path: &Path) -> Result<String> {
    use windows::core::HSTRING;
    use windows::Graphics::Imaging::BitmapDecoder;
    use windows::Storage::{FileAccessMode, StorageFile};

    if !path.is_file() {
        anyhow::bail!("OCR için dosya bulunamadı: {}", path.display());
    }

    init_com_sta_or_mta();
    let engine = build_ocr_engine()?;
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let file_path = HSTRING::from(abs.to_string_lossy().as_ref());
    let file = StorageFile::GetFileFromPathAsync(&file_path)?
        .join()
        .map_err(|e| anyhow::anyhow!("Görsel dosyası açılamadı: {}", e))?;
    let stream = file
        .OpenAsync(FileAccessMode::Read)?
        .join()
        .map_err(|e| anyhow::anyhow!("Görsel akışı açılamadı: {}", e))?;
    let decoder = BitmapDecoder::CreateAsync(&stream)?
        .join()
        .map_err(|e| anyhow::anyhow!("Görsel çözümlenemedi: {}", e))?;
    let bitmap = decoder
        .GetSoftwareBitmapAsync()?
        .join()
        .map_err(|e| anyhow::anyhow!("Bitmap oluşturulamadı: {}", e))?;
    let result = engine
        .RecognizeAsync(&bitmap)?
        .join()
        .map_err(|e| anyhow::anyhow!("OCR tanıma hatası: {}", e))?;
    Ok(result.Text()?.to_string_lossy())
}

#[cfg(not(windows))]
pub fn ocr_image_file(_path: &Path) -> Result<String> {
    anyhow::bail!("Yerel OCR yalnızca Windows üzerinde desteklenmektedir.")
}

/// Taranmış PDF dosyasının sayfalarını render edip Windows OCR ile metin çıkarır.
#[cfg(windows)]
pub fn ocr_pdf_file(path: &Path, max_pages: u32) -> Result<String> {
    use windows::core::HSTRING;
    use windows::Data::Pdf::PdfDocument;
    use windows::Graphics::Imaging::BitmapDecoder;
    use windows::Storage::Streams::InMemoryRandomAccessStream;
    use windows::Storage::StorageFile;

    if !path.is_file() {
        anyhow::bail!("OCR için PDF bulunamadı: {}", path.display());
    }

    init_com_sta_or_mta();
    let engine = build_ocr_engine()?;
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let file_path = HSTRING::from(abs.to_string_lossy().as_ref());
    let file = StorageFile::GetFileFromPathAsync(&file_path)?
        .join()
        .map_err(|e| anyhow::anyhow!("PDF dosyası açılamadı: {}", e))?;
    let doc = PdfDocument::LoadFromFileAsync(&file)?
        .join()
        .map_err(|e| anyhow::anyhow!("PDF belgesi yüklenemedi: {}", e))?;

    let total_pages = doc.PageCount()?;
    let limit = total_pages.min(max_pages.max(1));
    let mut pages_text = Vec::new();

    for i in 0..limit {
        let page = doc.GetPage(i)?;
        let stream = InMemoryRandomAccessStream::new()?;
        page.RenderToStreamAsync(&stream)?
            .join()
            .map_err(|e| anyhow::anyhow!("Sayfa {} render edilemedi: {}", i + 1, e))?;
        stream.Seek(0)?;
        let decoder = BitmapDecoder::CreateAsync(&stream)?
            .join()
            .map_err(|e| anyhow::anyhow!("Sayfa {} çözümlenemedi: {}", i + 1, e))?;
        let bitmap = decoder
            .GetSoftwareBitmapAsync()?
            .join()
            .map_err(|e| anyhow::anyhow!("Sayfa {} bitmap hatası: {}", i + 1, e))?;
        let result = engine
            .RecognizeAsync(&bitmap)?
            .join()
            .map_err(|e| anyhow::anyhow!("Sayfa {} OCR hatası: {}", i + 1, e))?;
        let text = result.Text()?.to_string_lossy();
        if !text.trim().is_empty() {
            pages_text.push(text);
        }
    }

    Ok(pages_text.join("\n\n"))
}

#[cfg(not(windows))]
pub fn ocr_pdf_file(_path: &Path, _max_pages: u32) -> Result<String> {
    anyhow::bail!("Yerel OCR yalnızca Windows üzerinde desteklenmektedir.")
}

#[cfg(windows)]
fn build_ocr_engine() -> Result<windows::Media::Ocr::OcrEngine> {
    use windows::core::HSTRING;
    use windows::Globalization::Language;
    use windows::Media::Ocr::OcrEngine;

    if let Ok(tr) = Language::CreateLanguage(&HSTRING::from("tr-TR")) {
        if let Ok(engine) = OcrEngine::TryCreateFromLanguage(&tr) {
            return Ok(engine);
        }
    }
    if let Ok(engine) = OcrEngine::TryCreateFromUserProfileLanguages() {
        return Ok(engine);
    }
    let langs = ocr_available_languages();
    anyhow::bail!(
        "Windows OCR motoru başlatılamadı. Türkçe OCR dil paketini (Ayarlar → Saat ve Dil → Dil ve Bölge → Türkçe → Seçenekler → El yazısı/OCR) yükleyin. Mevcut diller: {:?}",
        langs
    )
}

#[cfg(windows)]
fn init_com_sta_or_mta() {
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}
