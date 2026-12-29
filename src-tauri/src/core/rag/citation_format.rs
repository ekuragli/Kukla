use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HmkCheckItem {
    pub key: String,
    pub label: String,
    pub present: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HmkChecklist {
    pub statute: String,
    pub items: Vec<HmkCheckItem>,
    pub placeholder_count: usize,
}

/// Türk yüksek mahkeme kararları için standart atıf metni üretir.
pub fn format_standard_citation(
    source: &str,
    daire: &str,
    esas_no: &str,
    karar_no: &str,
    karar_tarihi: &str,
) -> String {
    let court = match source.trim().to_ascii_lowercase().as_str() {
        "yargitay" | "yargıtay" | "yargitaykarari" => "Yargıtay",
        "danistay" | "danıştay" | "danistaykarari" => "Danıştay",
        "bam" | "istinafhukuk" | "istinafceza" => "BAM",
        "aym" => "AYM",
        _ => "Mahkeme",
    };

    let mut parts = Vec::new();
    let daire = daire.trim();
    if daire.is_empty() {
        parts.push(court.to_string());
    } else if daire.to_lowercase().contains(&court.to_lowercase()) {
        parts.push(daire.to_string());
    } else {
        parts.push(format!("{court} {daire}"));
    }

    let mut numbers = Vec::new();
    if !esas_no.trim().is_empty() {
        numbers.push(format!("E. {}", esas_no.trim()));
    }
    if !karar_no.trim().is_empty() {
        numbers.push(format!("K. {}", karar_no.trim()));
    }
    if !numbers.is_empty() {
        parts.push(numbers.join(", "));
    }

    if !karar_tarihi.trim().is_empty() {
        parts.push(format!("T. {}", karar_tarihi.trim()));
    }

    parts.join(", ")
}

/// Dilekçe taslağını HMK m. 119 (dava/genel) veya m. 129 (cevap) unsurlarına göre denetler.
pub fn evaluate_hmk_checklist(draft: &str, petition_type: &str) -> HmkChecklist {
    let lower = turkish_lower(draft);
    let is_reply = petition_type == "cevap";
    let statute = if is_reply {
        "HMK m. 129".to_string()
    } else {
        "HMK m. 119".to_string()
    };

    let placeholder_count = count_placeholders(draft);

    let mut items = vec![
        check_item(
            "mahkeme",
            "Mahkemenin adı",
            contains_any(&lower, &["mahkemesi", "mahkemesine", "dairesi"]),
            "Başlıkta görevli ve yetkili mahkeme adı yer almalı.",
        ),
        check_item(
            "taraflar",
            "Tarafların ad, soyad ve adresleri",
            contains_any(&lower, &["davacı", "davalı", "başvuran", "istinaf eden", "temyiz eden"]),
            "Taraf bilgileri ve TCKN/adres alanları tamamlanmalı.",
        ),
        check_item(
            "konu",
            "Konu / Dava konusu",
            contains_any(&lower, &["konu", "talep konusu", "dava değeri"]),
            "Dilekçenin konusu ve gerekiyorsa dava değeri belirtilmeli.",
        ),
        check_item(
            "vakialar",
            "Açıklamalar / Vakıaların özeti",
            contains_any(&lower, &["açıklama", "olay", "vakıa"]),
            "Sıra numarası altında açık vakıa özeti bulunmalı.",
        ),
        check_item(
            "deliller",
            "Deliller",
            contains_any(&lower, &["delil", "belge", "tanık", "bilirkişi", "keşif"]),
            "Her vakıanın hangi delille ispat edileceği yazılmalı.",
        ),
        check_item(
            "hukuki_sebepler",
            "Hukuki sebepler",
            contains_any(&lower, &["hukuki neden", "hukuki sebep", "kanun", "tmk", "tbk", "hmk", "işk", "tck", "iik"]),
            "Dayanılan kanun maddeleri ve içtihatlar belirtilmeli.",
        ),
        check_item(
            "sonuc_istem",
            "Açık talep sonucu",
            contains_any(&lower, &["sonuç ve istem", "netice-i talep", "talep ve sonuç", "arz ve talep"]),
            "Talep sonucu net, infaza elverişli şekilde yazılmalı.",
        ),
        check_item(
            "imza",
            "İmza bölümü",
            contains_any(&lower, &["imza", "av.", "vekili"]),
            "Davacı/davalı veya vekilinin imzası eklenmeli.",
        ),
    ];

    if is_reply {
        items.push(check_item(
            "ilk_itirazlar",
            "İlk itirazlar / savunma",
            contains_any(&lower, &["ilk itiraz", "yetki", "zamanaşımı", "husumet", "ret", "reddini"]),
            "Varsa ilk itirazlar ve zamanaşımı def'i cevap dilekçesinde ileri sürülmeli.",
        ));
    }

    HmkChecklist {
        statute,
        items,
        placeholder_count,
    }
}

fn check_item(key: &str, label: &str, present: bool, detail: &str) -> HmkCheckItem {
    HmkCheckItem {
        key: key.to_string(),
        label: label.to_string(),
        present,
        detail: detail.to_string(),
    }
}

fn contains_any(text: &str, needles: &[&str]) -> bool {
    needles.iter().any(|needle| text.contains(needle))
}

fn count_placeholders(draft: &str) -> usize {
    let upper = draft.to_uppercase();
    upper.matches("[DOLDURULACAK]").count() + upper.matches("[...]").count()
}

fn turkish_lower(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            'İ' => out.push('i'),
            'I' => out.push('ı'),
            other => {
                for lc in other.to_lowercase() {
                    out.push(lc);
                }
            }
        }
    }
    out
}
