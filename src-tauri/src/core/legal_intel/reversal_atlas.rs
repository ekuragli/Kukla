use serde::{Deserialize, Serialize};

use crate::core::rag::hybrid::tr_lowercase;
use crate::models::DecisionSource;

use super::citations::extract_char_window;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReversalReasonHit {
    pub code: String,
    pub label: String,
    pub quote: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JurisdictionNotice {
    pub court_track: String,
    pub finality_status: String,
    pub finality_label: String,
    pub notes: Vec<String>,
}

const REASON_RULES: &[(&str, &str, &[&str])] = &[
    (
        "eksik_inceleme",
        "Eksik İnceleme / Araştırma",
        &[
            "eksik inceleme",
            "yetersiz araştırma",
            "araştırma yapılmaksızın",
            "eksik araştırma",
        ],
    ),
    (
        "bilirkisi_hatasi",
        "Bilirkişi Raporu Eksikliği / Hatası",
        &[
            "bilirkişi raporu",
            "ek rapor",
            "yeni bilirkişi",
            "çelişkili rapor",
        ],
    ),
    (
        "ispat_yuku",
        "İspat Yükü Hatası",
        &["ispat yükü", "kanıtlanamadığı", "ispatlanamadığı"],
    ),
    (
        "zamanasimi",
        "Zamanaşımı / Hak Düşürücü Süre",
        &["zamanaşımı", "hak düşürücü süre"],
    ),
    (
        "gorev_yetki",
        "Görev / Yetki / Yargı Yolu",
        &[
            "görevsizlik",
            "yetkisizlik",
            "yargı yolu",
            "iş mahkemesi görevli",
            "idari yargı",
        ],
    ),
    (
        "hukuki_nitelendirme",
        "Hukuki Nitelendirme / Kanuna Aykırılık",
        &[
            "hukuki nitelendirme",
            "yanılgılı değerlendirme",
            "hatalı değerlendirme",
            "kanuna aykırı",
        ],
    ),
    (
        "hesap_faiz",
        "Hesaplama / Faiz / Islah",
        &[
            "faiz başlangıcı",
            "hesap hatası",
            "ıslah",
            "vekalet ücreti",
            "fazla hesap",
        ],
    ),
    (
        "usul_dinlenilme",
        "Hukuki Dinlenilme / Taraf Teşkili",
        &[
            "hukuki dinlenilme",
            "taraf teşkili",
            "savunma hakkı",
            "gerekçesiz",
        ],
    ),
];

/// Karar metninde tespit edilen bozma/hata sebeplerini alıntılarıyla birlikte çıkarır.
pub fn extract_reversal_reasons(full_text: &str) -> Vec<ReversalReasonHit> {
    let lower = tr_lowercase(full_text);
    let mut hits = Vec::new();

    for (code, label, needles) in REASON_RULES {
        let mut found_pos: Option<usize> = None;
        for needle in *needles {
            if let Some(pos) = lower.find(needle) {
                found_pos = Some(pos);
                break;
            }
        }
        if let Some(lower_byte_pos) = found_pos {
            let orig_byte = map_lower_offset(full_text, lower_byte_pos);
            let quote = extract_char_window(full_text, orig_byte, 70, 100);
            hits.push(ReversalReasonHit {
                code: (*code).to_string(),
                label: (*label).to_string(),
                quote,
            });
        }
    }
    hits
}

/// Yargı yolunu (adli/idari/anayasa) ve kararın kesinlik/temyiz durumunu özetler.
pub fn assess_jurisdiction_and_finality(
    full_text: &str,
    daire: Option<&str>,
    source: &DecisionSource,
) -> JurisdictionNotice {
    let daire_low = tr_lowercase(daire.unwrap_or(""));
    let text_low = tr_lowercase(full_text);

    let court_track = if matches!(source, DecisionSource::Danistay)
        || daire_low.contains("danıştay")
        || daire_low.contains("idare")
        || daire_low.contains("iddk")
        || daire_low.contains("vddk")
    {
        "idari"
    } else if daire_low.contains("anayasa") || daire_low.contains("aym") {
        "anayasa"
    } else {
        "adli"
    };

    let mut notes = Vec::new();
    let (finality_status, finality_label) = if text_low.contains("kesin olarak karar verildi")
        || text_low.contains("temyiz yolu kapalı")
        || text_low.contains("kesin olmak üzere")
    {
        notes.push("Karar metninde kesinlik ifadesi yer alıyor; olağan kanun yolu kapalı olabilir.".to_string());
        ("kesin", "Kesin Karar (Temyiz Kapalı)")
    } else if text_low.contains("hmk 362")
        || text_low.contains("362. madde")
        || text_low.contains("miktar itibarıyla kesin")
    {
        notes.push("HMK m. 362 kapsamındaki parasal kesinlik sınırı güncel tutarla kontrol edilmelidir.".to_string());
        ("hmk362_uyari", "HMK m. 362 Kesinlik Sınırı Uyarısı")
    } else if text_low.contains("temyiz yolu açık") || text_low.contains("temyizi kabil") {
        ("temyiz_acik", "Temyiz Yolu Açık")
    } else {
        ("belirsiz", "Kesinlik Durumu Metinde Belirtilmemiş")
    };

    if matches!(source, DecisionSource::Bam) && finality_status == "belirsiz" {
        notes.push("BAM kararlarında güncel HMK m. 362 temyiz kesinlik sınırını kontrol edin.".to_string());
    }

    JurisdictionNotice {
        court_track: court_track.to_string(),
        finality_status: finality_status.to_string(),
        finality_label: finality_label.to_string(),
        notes,
    }
}

fn map_lower_offset(original: &str, lower_byte_pos: usize) -> usize {
    let mut acc = 0usize;
    for (orig_byte, ch) in original.char_indices() {
        if acc >= lower_byte_pos {
            return orig_byte;
        }
        acc += tr_lowercase(&ch.to_string()).len();
    }
    original.len()
}
