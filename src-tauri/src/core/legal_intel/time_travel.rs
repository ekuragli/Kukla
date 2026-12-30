use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::core::rag::hybrid::tr_lowercase;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatuteEraMapping {
    pub modern_code: String,
    pub applicable_code: String,
    pub effective_date: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeTravelAdvice {
    pub incident_date: String,
    pub mappings: Vec<StatuteEraMapping>,
    pub extra_query_terms: Vec<String>,
    pub augmented_query: String,
    pub warnings: Vec<String>,
}

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).expect("valid statutory date")
}

/// Olay tarihine göre yürürlükteki kanun ve eski-yeni madde eşleşmelerini üretir.
pub fn analyze_time_travel(query: &str, incident_date: NaiveDate) -> TimeTravelAdvice {
    let low = tr_lowercase(query);
    let mut mappings = Vec::new();
    let mut extra_terms = Vec::new();
    let mut warnings = Vec::new();

    if incident_date < date(2012, 7, 1)
        && (low.contains("tbk") || low.contains("6098") || low.contains("kira") || low.contains("tazminat") || low.contains("haksız fiil") || low.contains("zamanaşımı"))
    {
        mappings.push(StatuteEraMapping {
            modern_code: "TBK (6098)".to_string(),
            applicable_code: "BK (818) / 6570 s. K.".to_string(),
            effective_date: "2012-07-01".to_string(),
            note: "Olay tarihi 01.07.2012 öncesi olduğundan mülga 818 s. BK (ve kira için 6570 s. Kanun) uygulanabilir.".to_string(),
        });
        extra_terms.push("818 BK".to_string());
        if low.contains("49") {
            extra_terms.push("BK 41".to_string());
        }
        if low.contains("146") {
            extra_terms.push("BK 125".to_string());
        }
        if low.contains("19") {
            extra_terms.push("BK 18".to_string());
        }
        if low.contains("112") {
            extra_terms.push("BK 96".to_string());
        }
        if low.contains("kira") || low.contains("344") || low.contains("350") || low.contains("352") {
            extra_terms.push("6570".to_string());
        }
    }

    if incident_date < date(2011, 10, 1) && (low.contains("hmk") || low.contains("6100") || low.contains("usul")) {
        mappings.push(StatuteEraMapping {
            modern_code: "HMK (6100)".to_string(),
            applicable_code: "HUMK (1086)".to_string(),
            effective_date: "2011-10-01".to_string(),
            note: "01.10.2011 öncesi usul işlemlerinde mülga 1086 s. HUMK dikkate alınmalıdır.".to_string(),
        });
        extra_terms.push("1086 HUMK".to_string());
    }

    if incident_date < date(2012, 7, 1) && (low.contains("ttk") || low.contains("6102") || low.contains("ticari")) {
        mappings.push(StatuteEraMapping {
            modern_code: "TTK (6102)".to_string(),
            applicable_code: "eTTK (6762)".to_string(),
            effective_date: "2012-07-01".to_string(),
            note: "01.07.2012 öncesi ticari uyuşmazlıklarda mülga 6762 s. TTK incelenmelidir.".to_string(),
        });
        extra_terms.push("6762".to_string());
    }

    if incident_date < date(2002, 1, 1) && (low.contains("tmk") || low.contains("4721") || low.contains("miras") || low.contains("boşanma")) {
        mappings.push(StatuteEraMapping {
            modern_code: "TMK (4721)".to_string(),
            applicable_code: "eMK (743)".to_string(),
            effective_date: "2002-01-01".to_string(),
            note: "01.01.2002 öncesi aile/miras işlemlerinde mülga 743 s. Medeni Kanun uygulanır.".to_string(),
        });
        extra_terms.push("743".to_string());
    }

    if incident_date < date(2003, 6, 10) && (low.contains("işk") || low.contains("4857") || low.contains("işçi")) {
        mappings.push(StatuteEraMapping {
            modern_code: "İşK (4857)".to_string(),
            applicable_code: "1475 s. İşK".to_string(),
            effective_date: "2003-06-10".to_string(),
            note: "10.06.2003 öncesi iş uyuşmazlıklarında 1475 s. Kanun uygulanır.".to_string(),
        });
        extra_terms.push("1475".to_string());
    }
    if low.contains("kıdem") || low.contains("kidem") || (low.contains("14") && (low.contains("iş") || low.contains("4857"))) {
        warnings.push("1475 s. İşK m. 14 kıdem tazminatı yönünden halen yürürlüktedir.".to_string());
    }

    if incident_date < date(2005, 6, 1) && (low.contains("tck") || low.contains("cmk") || low.contains("5237") || low.contains("5271")) {
        mappings.push(StatuteEraMapping {
            modern_code: "TCK (5237) / CMK (5271)".to_string(),
            applicable_code: "765 s. eTCK / 1412 s. CMUK".to_string(),
            effective_date: "2005-06-01".to_string(),
            note: "01.06.2005 öncesi fiillerde lehe kanun karşılaştırması (765 s. eTCK / 1412 s. CMUK) yapılır.".to_string(),
        });
        extra_terms.push("765".to_string());
    }

    if incident_date < date(2014, 5, 28) && (low.contains("tkhk") || low.contains("6502") || low.contains("tüketici")) {
        mappings.push(StatuteEraMapping {
            modern_code: "TKHK (6502)".to_string(),
            applicable_code: "eTKHK (4077)".to_string(),
            effective_date: "2014-05-28".to_string(),
            note: "28.05.2014 öncesi tüketici işlemlerinde 4077 s. Kanun uygulanır.".to_string(),
        });
        extra_terms.push("4077".to_string());
    }

    if incident_date < date(2017, 1, 10) && (low.contains("smk") || low.contains("6769") || low.contains("marka") || low.contains("patent")) {
        mappings.push(StatuteEraMapping {
            modern_code: "SMK (6769)".to_string(),
            applicable_code: "556/551 s. KHK".to_string(),
            effective_date: "2017-01-10".to_string(),
            note: "10.01.2017 öncesi sınai mülkiyet uyuşmazlıklarında ilgili KHK hükümleri uygulanır.".to_string(),
        });
        extra_terms.push("556 KHK".to_string());
    }

    if incident_date >= date(2022, 6, 11)
        && incident_date <= date(2024, 7, 1)
        && (low.contains("kira") || low.contains("344") || low.contains("uyarlama"))
    {
        warnings.push(
            "Seçilen tarih konut kiralarında %25 geçici artış tavanı dönemindedir (11.06.2022–01.07.2024, TBK Geçici m. 1/2).".to_string(),
        );
    }

    let augmented_query = if extra_terms.is_empty() {
        query.trim().to_string()
    } else {
        format!("{} {}", query.trim(), extra_terms.join(" "))
    };

    TimeTravelAdvice {
        incident_date: incident_date.format("%Y-%m-%d").to_string(),
        mappings,
        extra_query_terms: extra_terms,
        augmented_query,
        warnings,
    }
}
