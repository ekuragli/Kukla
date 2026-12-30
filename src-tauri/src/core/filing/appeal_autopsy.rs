use serde::{Deserialize, Serialize};

use crate::core::calculators::fees::{calculate_fees, FeesInput};
use crate::core::calculators::labor::round2;
use crate::core::calculators::rates::LegalRates;
use crate::core::rag::hybrid::tr_lowercase;
use crate::core::search::verdict::{extract_verdict, AuthorityTier};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppealAutopsyInput {
    pub judgment_text: String,
    /// `istinaf | temyiz | icra_istinaf | idari_istinaf | idari_temyiz`
    pub stage: String,
    pub court_kind: String,
    pub decision_year: i32,
    pub disputed_amount_tl: f64,
    #[serde(default)]
    pub awarded_aaut_tl: Option<f64>,
    #[serde(default)]
    pub claimed_items: Vec<String>,
    #[serde(default)]
    pub appeal_draft_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Hmk355ItemCheck {
    pub item: String,
    pub addressed_in_draft: bool,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppealAutopsyReport {
    pub threshold_tl: f64,
    pub threshold_status: String,
    pub threshold_note: String,
    pub enforceability_status: String,
    pub tehir_i_icra_checklist: Vec<String>,
    pub hmk_297_checks: Vec<(String, bool)>,
    pub expected_aaut_tl: f64,
    pub aaut_delta_tl: Option<f64>,
    pub hmk_355_checks: Vec<Hmk355ItemCheck>,
    pub missing_hmk_355_count: usize,
    pub verdict_summary: String,
    pub aym_30_day_reminder: Option<String>,
    pub warnings: Vec<String>,
}

const NON_ENFORCEABLE_KEYWORDS: &[&str] = &[
    "tapu iptal",
    "tescil",
    "boşanma",
    "bosanma",
    "velayet",
    "soybağı",
    "soybagi",
    "menfi tespit",
    "tenfiz",
    "tanıma",
];

fn lookup_threshold(stage: &str, year: i32) -> (f64, bool) {
    let clamped = year.clamp(2023, 2027);
    let exact = year == clamped;
    let val = match (stage, clamped) {
        ("istinaf", 2023) => 17_830.0,
        ("istinaf", 2024) => 28_250.0,
        ("istinaf", 2025) => 40_000.0,
        ("istinaf", 2026) => 50_000.0,
        ("istinaf", _) => 62_000.0,
        ("temyiz", 2023) => 238_730.0,
        ("temyiz", 2024) => 378_290.0,
        ("temyiz", 2025) => 544_000.0,
        ("temyiz", 2026) => 680_000.0,
        ("temyiz", _) => 850_000.0,
        ("icra_istinaf", 2023) => 41_710.0,
        ("icra_istinaf", 2024) => 66_090.0,
        ("icra_istinaf", 2025) => 95_000.0,
        ("icra_istinaf", 2026) => 119_000.0,
        ("icra_istinaf", _) => 148_000.0,
        ("idari_istinaf", 2023) => 20_000.0,
        ("idari_istinaf", 2024) => 31_000.0,
        ("idari_istinaf", 2025) => 44_000.0,
        ("idari_istinaf", 2026) => 55_000.0,
        ("idari_istinaf", _) => 69_000.0,
        ("idari_temyiz", 2023) => 581_000.0,
        ("idari_temyiz", 2024) => 920_000.0,
        ("idari_temyiz", 2025) => 1_324_000.0,
        ("idari_temyiz", 2026) => 1_655_000.0,
        ("idari_temyiz", _) => 2_068_000.0,
        _ => 50_000.0,
    };
    (val, exact)
}

/// Hükmü kanun yolu parasal sınırı, HMK m. 355 kapsamı, İİK m. 36 ve AYM 30 gün yönünden otopsi eder.
pub fn run_judgment_autopsy(
    input: &AppealAutopsyInput,
    rates: &LegalRates,
) -> Result<AppealAutopsyReport, String> {
    if !input.disputed_amount_tl.is_finite() || input.disputed_amount_tl < 0.0 {
        return Err("Uyuşmazlık tutarı negatif olamaz.".to_string());
    }
    let mut warnings = Vec::new();
    let (threshold_tl, exact_year) = lookup_threshold(&input.stage, input.decision_year);
    if !exact_year {
        warnings.push("Karar yılı tablo aralığı dışında; Resmî Gazete yıllık tebliğiyle parasal sınırı doğrulayın.".to_string());
    }

    let band = threshold_tl * 0.10;
    let (threshold_status, threshold_note) = if input.disputed_amount_tl < threshold_tl - band {
        ("kesin", format!("Tutar ({:.2} TL), {} yılı parasal sınırının ({:.2} TL) altında — karar KESİN görünmektedir.", input.disputed_amount_tl, input.decision_year, threshold_tl))
    } else if input.disputed_amount_tl <= threshold_tl + band {
        ("sinirda_ihtiyatli", format!("Tutar ({:.2} TL), {} yılı parasal sınırına ({:.2} TL) çok yakın — ihtiyatlı değerlendirin ve yıllık tebliğle doğrulayın.", input.disputed_amount_tl, input.decision_year, threshold_tl))
    } else {
        ("acik", format!("Tutar ({:.2} TL), {} yılı parasal sınırının ({:.2} TL) üzerinde — kanun yolu AÇIK görünmektedir.", input.disputed_amount_tl, input.decision_year, threshold_tl))
    };

    let (enforceability_status, tehir_i_icra_checklist) =
        assess_enforceability(&input.judgment_text, &input.stage);
    if enforceability_status == "derhal_icra_edilebilir" {
        warnings.push("Karar kesinleşmeden icraya konulabilir; icra takibi riskine karşı İİK m. 36 Tehir-i İcra adımlarını değerlendirin.".to_string());
    }

    let hmk_297_checks = check_hmk_297_elements(&input.judgment_text);
    let fees = calculate_fees(
        &FeesInput {
            claim_amount_tl: input.disputed_amount_tl,
            court_kind: input.court_kind.clone(),
            islah_delta_tl: None,
        },
        rates,
    )?;
    let aaut_delta_tl = input
        .awarded_aaut_tl
        .filter(|v| v.is_finite() && *v >= 0.0)
        .map(|awarded| round2(fees.aaut_fee_tl - awarded));

    let hmk_355_checks = check_hmk_355_coverage(&input.claimed_items, &input.appeal_draft_text);
    let missing_hmk_355_count = hmk_355_checks.iter().filter(|c| !c.addressed_in_draft).count();
    if missing_hmk_355_count > 0 {
        warnings.push(format!(
            "HMK m. 355 kırmızı eksik: {} talep kalemi kanun yolu taslağında açıkça itiraz konusu edilmemiş.",
            missing_hmk_355_count
        ));
    }

    let authority = if input.stage.contains("istinaf") {
        AuthorityTier::Yerel
    } else {
        AuthorityTier::Bam
    };
    let verdict = extract_verdict(&input.judgment_text, authority);
    let verdict_summary = verdict.outcome_label.clone();

    let aym_30_day_reminder = if threshold_status == "kesin" || input.stage == "temyiz" || input.stage == "idari_temyiz" {
        Some("AYM Bireysel Başvuru Hatırlatıcısı: Olağan kanun yolları tükendiğinde nihai kararın tebliğinden itibaren 30 gün içinde bireysel başvuru süresi başlar.".to_string())
    } else {
        None
    };

    Ok(AppealAutopsyReport {
        threshold_tl,
        threshold_status: threshold_status.to_string(),
        threshold_note,
        enforceability_status,
        tehir_i_icra_checklist,
        hmk_297_checks,
        expected_aaut_tl: fees.aaut_fee_tl,
        aaut_delta_tl,
        hmk_355_checks,
        missing_hmk_355_count,
        verdict_summary,
        aym_30_day_reminder,
        warnings,
    })
}

pub fn assess_enforceability(judgment_text: &str, stage: &str) -> (String, Vec<String>) {
    let low = tr_lowercase(judgment_text);
    if NON_ENFORCEABLE_KEYWORDS.iter().any(|kw| low.contains(kw)) {
        return (
            "kesinlesmeden_icra_edilemez".to_string(),
            vec!["HMK m. 367/2 / İİK m. 72/5 kapsamında karar kesinleşmeden icra edilemez (eklenti kalemleri ayrıca kontrol edin).".to_string()],
        );
    }
    let checklist = if stage == "idari_istinaf" || stage == "idari_temyiz" {
        vec!["İYUK m. 52 kapsamında Yürütmenin Durdurulması (YD) talebi eklenmelidir.".to_string()]
    } else {
        vec![
            "İİK m. 36: İlamlı takip tebliğ edildikten sonra icra müdürlüğünden mehil vesikası talep edin.".to_string(),
            "Dosya borcuna 3 aylık (90 gün) faiz ve masraf eklenerek nakdi depo veya kesin teminat mektubu hazırlayın.".to_string(),
            "Tehir-i icra talepli kanun yolu dilekçesi derkenarını icra dosyasına sunun.".to_string(),
            "Bölge Adliye / Yargıtay kararından önce mehil süresinin dolmaması için ek süre takibi yapın.".to_string(),
        ]
    };
    ("derhal_icra_edilebilir".to_string(), checklist)
}

fn check_hmk_297_elements(judgment_text: &str) -> Vec<(String, bool)> {
    let low = tr_lowercase(judgment_text);
    vec![
        ("Faiz türü ve başlangıç tarihi".to_string(), low.contains("faiz")),
        ("Yargılama gideri hükmü".to_string(), low.contains("yargılama gider")),
        ("Vekalet ücreti (AAÜT)".to_string(), low.contains("vekalet ücret") || low.contains("vekâlet ücret")),
        ("Kanun yolu ve süresi gösterimi".to_string(), low.contains("istinaf") || low.contains("temyiz") || low.contains("kanun yolu")),
    ]
}

fn check_hmk_355_coverage(items: &[String], draft: &str) -> Vec<Hmk355ItemCheck> {
    let draft_low = tr_lowercase(draft);
    items
        .iter()
        .map(|raw| raw.trim())
        .filter(|s| !s.is_empty())
        .map(|item| {
            let tokens: Vec<String> = tr_lowercase(item)
                .split_whitespace()
                .filter(|t| t.chars().count() >= 4)
                .map(|t| t.to_string())
                .collect();
            let hit = !draft_low.is_empty()
                && !tokens.is_empty()
                && tokens.iter().any(|t| draft_low.contains(t.as_str()));
            Hmk355ItemCheck {
                item: item.to_string(),
                addressed_in_draft: hit,
                note: if hit {
                    "Taslakta itiraz konusu edilmiş görünüyor.".to_string()
                } else {
                    "HMK m. 355: İstinaf dilekçesinde açıkça belirtilmeyen sebepler re'sen incelenmez.".to_string()
                },
            }
        })
        .collect()
}
