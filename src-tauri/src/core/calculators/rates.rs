use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const DEFAULT_RATES_JSON: &str = include_str!("rates_default.json");
const RATES_FILENAME: &str = "legal_rates.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LegalRates {
    pub schema_version: u32,
    pub updated_at: String,
    pub source_note: String,
    pub official_holidays: Vec<HolidayEntry>,
    pub severance_caps: Vec<SeveranceCap>,
    pub fees_and_aaut: FeesAndAaut,
    pub interest_rates: InterestTables,
    #[serde(default = "default_enforcement_rates")]
    pub enforcement: EnforcementRates,
    #[serde(default = "default_mediation_rates")]
    pub mediation: MediationRates,
    #[serde(default = "default_cpi_rates")]
    pub cpi_rates: Vec<CpiPeriod>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnforcementRates {
    pub application_fee_tl: f64,
    pub advance_fee_rate: f64,
    pub collection_fee_before_seizure_rate: f64,
    pub collection_fee_after_seizure_rate: f64,
    pub collection_fee_after_sale_rate: f64,
    pub min_attorney_fee_tl: f64,
    pub power_of_attorney_copy_fee_tl: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediationRates {
    pub min_agreement_fee_tl: f64,
    pub hourly_two_party_tl: f64,
    pub hourly_multi_party_tl: f64,
    pub brackets: Vec<AautBracket>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CpiPeriod {
    pub period: String,
    pub rate_percent: f64,
}

pub fn default_enforcement_rates() -> EnforcementRates {
    EnforcementRates {
        application_fee_tl: 615.40,
        advance_fee_rate: 0.005,
        collection_fee_before_seizure_rate: 0.0455,
        collection_fee_after_seizure_rate: 0.0910,
        collection_fee_after_sale_rate: 0.1138,
        min_attorney_fee_tl: 6000.0,
        power_of_attorney_copy_fee_tl: 115.0,
    }
}

pub fn default_mediation_rates() -> MediationRates {
    MediationRates {
        min_agreement_fee_tl: 9000.0,
        hourly_two_party_tl: 1600.0,
        hourly_multi_party_tl: 1800.0,
        brackets: vec![
            AautBracket { amount_tl: Some(300_000.0), rate: 0.06 },
            AautBracket { amount_tl: Some(480_000.0), rate: 0.05 },
            AautBracket { amount_tl: Some(780_000.0), rate: 0.04 },
            AautBracket { amount_tl: Some(1_560_000.0), rate: 0.03 },
            AautBracket { amount_tl: Some(4_680_000.0), rate: 0.02 },
            AautBracket { amount_tl: Some(6_240_000.0), rate: 0.015 },
            AautBracket { amount_tl: Some(12_480_000.0), rate: 0.01 },
            AautBracket { amount_tl: None, rate: 0.005 },
        ],
    }
}

pub fn default_cpi_rates() -> Vec<CpiPeriod> {
    vec![
        CpiPeriod { period: "2025-10".into(), rate_percent: 38.26 },
        CpiPeriod { period: "2025-11".into(), rate_percent: 37.15 },
        CpiPeriod { period: "2025-12".into(), rate_percent: 36.12 },
        CpiPeriod { period: "2026-01".into(), rate_percent: 35.40 },
        CpiPeriod { period: "2026-03".into(), rate_percent: 33.80 },
        CpiPeriod { period: "2026-06".into(), rate_percent: 31.50 },
        CpiPeriod { period: "2026-09".into(), rate_percent: 29.80 },
        CpiPeriod { period: "2026-12".into(), rate_percent: 28.50 },
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HolidayEntry {
    pub date: String,
    pub name: String,
    #[serde(default)]
    pub half_day: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeveranceCap {
    pub from: String,
    pub to: String,
    pub cap_tl: f64,
    pub stamp_tax_rate: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeesAndAaut {
    pub application_fee_tl: f64,
    pub relative_fee_rate: f64,
    pub advance_fee_fraction: f64,
    pub fixed_decision_fee_tl: f64,
    pub aaut_min_asliye_tl: f64,
    pub aaut_min_sulh_tl: f64,
    pub aaut_min_icra_tl: f64,
    pub aaut_brackets: Vec<AautBracket>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AautBracket {
    pub amount_tl: Option<f64>,
    pub rate: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterestRatePeriod {
    pub from: String,
    pub annual_rate_percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterestTables {
    pub legal: Vec<InterestRatePeriod>,
    pub commercial_advance: Vec<InterestRatePeriod>,
    pub max_deposit: Vec<InterestRatePeriod>,
}

pub fn default_rates() -> LegalRates {
    serde_json::from_str(DEFAULT_RATES_JSON).expect("Gömülü rates_default.json geçerli olmalı")
}

pub fn rates_file_path(data_dir: &Path) -> PathBuf {
    data_dir.join(RATES_FILENAME)
}

pub fn load_rates(data_dir: &Path) -> LegalRates {
    let path = rates_file_path(data_dir);
    if let Ok(raw) = std::fs::read_to_string(&path) {
        if let Ok(parsed) = serde_json::from_str::<LegalRates>(&raw) {
            if validate_rates(&parsed).is_ok() {
                return parsed;
            }
        }
    }
    default_rates()
}

pub fn validate_rates(rates: &LegalRates) -> Result<(), String> {
    if rates.schema_version != 1 {
        return Err(format!(
            "Desteklenmeyen tarife şema sürümü: {} (beklenen: 1).",
            rates.schema_version
        ));
    }
    if rates.severance_caps.is_empty() {
        return Err("En az bir kıdem tavan dönemi tanımlı olmalıdır.".to_string());
    }
    if rates.fees_and_aaut.aaut_brackets.is_empty() {
        return Err("En az bir AAÜT dilimi tanımlı olmalıdır.".to_string());
    }
    for cap in &rates.severance_caps {
        if !cap.cap_tl.is_finite() || cap.cap_tl <= 0.0 {
            return Err("Kıdem tavan tutarı pozitif sayı olmalıdır.".to_string());
        }
        if !cap.stamp_tax_rate.is_finite() || cap.stamp_tax_rate < 0.0 || cap.stamp_tax_rate > 0.2 {
            return Err("Damga vergisi oranı 0 ile 0.2 arasında olmalıdır.".to_string());
        }
    }
    for bracket in &rates.fees_and_aaut.aaut_brackets {
        if !bracket.rate.is_finite() || bracket.rate < 0.0 || bracket.rate > 1.0 {
            return Err("AAÜT oranı 0 ile 1 arasında olmalıdır.".to_string());
        }
        if let Some(amt) = bracket.amount_tl {
            if !amt.is_finite() || amt <= 0.0 {
                return Err("AAÜT dilim tutarı pozitif olmalıdır.".to_string());
            }
        }
    }
    if rates.interest_rates.legal.is_empty()
        || rates.interest_rates.commercial_advance.is_empty()
        || rates.interest_rates.max_deposit.is_empty()
    {
        return Err("Tüm faiz tabloları en az bir dönem içermelidir.".to_string());
    }
    Ok(())
}

pub fn save_rates(data_dir: &Path, rates: &LegalRates) -> Result<(), String> {
    validate_rates(rates)?;
    std::fs::create_dir_all(data_dir)
        .map_err(|e| format!("Veri dizini oluşturulamadı: {}", e))?;
    let json = serde_json::to_string_pretty(rates)
        .map_err(|e| format!("Tarife JSON olarak serileştirilemedi: {}", e))?;
    let path = rates_file_path(data_dir);
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(|e| format!("Tarife dosyası yazılamadı: {}", e))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("Tarife dosyası güncellenemedi: {}", e))?;
    Ok(())
}

pub fn reset_rates(data_dir: &Path) -> Result<LegalRates, String> {
    let path = rates_file_path(data_dir);
    if path.exists() {
        std::fs::remove_file(&path)
            .map_err(|e| format!("Özel tarife dosyası silinemedi: {}", e))?;
    }
    Ok(default_rates())
}
