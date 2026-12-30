use serde::{Deserialize, Serialize};

use crate::core::commercial::docx_redline::RedlineComment;
use crate::core::legal_intel::citations::extract_char_window;
use crate::core::rag::hybrid::tr_lowercase;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaybookFinding {
    pub code: String,
    pub statute: String,
    pub severity: String,
    pub title: String,
    pub quote: String,
    pub risk_explanation: String,
    pub suggested_fallback: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomPlaybookRule {
    pub keyword: String,
    pub title: String,
    pub fallback_clause: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContractAuditInput {
    pub contract_text: String,
    pub party_role: String,
    #[serde(default)]
    pub is_counterparty_merchant: bool,
    #[serde(default)]
    pub custom_rules: Vec<CustomPlaybookRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContractAuditReport {
    pub findings: Vec<PlaybookFinding>,
    pub critical_count: usize,
    pub risk_score: u8,
    pub suggested_comments: Vec<RedlineComment>,
}

struct RuleDef {
    code: &'static str,
    statute: &'static str,
    severity: &'static str,
    title: &'static str,
    primary: &'static [&'static str],
    secondary: &'static [&'static str],
    risk: &'static str,
    fallback: &'static str,
}

const MANDATORY_RULES: &[RuleDef] = &[
    RuleDef {
        code: "tbk_115_sorumsuzluk",
        statute: "TBK m. 115",
        severity: "kritik",
        title: "Ağır Kusur / Kast İçin Sorumsuzluk Anlaşması",
        primary: &["hiçbir şekilde sorumlu değil", "tüm sorumluluktan muaf", "ağır kusur dahil", "sorumsuzluk"],
        secondary: &[],
        risk: "TBK m. 115/1 uyarınca borçlunun ağır kusurundan sorumlu olmayacağına ilişkin önceden yapılan anlaşma kesin olarak hükümsüzdür.",
        fallback: "Taraflar yalnızca hafif ihmalden doğan dolaylı zararlarla sınırlı sorumluluk üstlenir; ağır kusur ve kast saklıdır.",
    },
    RuleDef {
        code: "tbk_344_346_kira",
        statute: "TBK m. 344 / 346",
        severity: "kritik",
        title: "Kira Bedeli Artış / Cezai Şart / Muacceliyet Kaydı",
        primary: &["kira bedeli", "kira sözleşmesi", "kiralanan"],
        secondary: &["muacceliyet", "cezai şart", "ceza koşulu", "tefe", "tüfe +", "en az %", "%50"],
        risk: "TBK m. 346 uyarınca kira bedeli ve yan gider dışında kiracı aleyhine ceza koşulu ve muacceliyet kaydı geçersizdir; artış oranı 12 aylık TÜFE ortalamasını aşamaz.",
        fallback: "Kira artışı TBK m. 344 uyarınca bir önceki kira yılında TÜFE'deki oniki aylık ortalamalara göre değişim oranını geçmemek üzere uygulanır.",
    },
    RuleDef {
        code: "cbk_85_doviz",
        statute: "85 s. CBK / TPKKH",
        severity: "yuksek",
        title: "Döviz / Dövize Endeksli Bedel Riski",
        primary: &["usd", "eur", "euro", "dolar", "döviz"],
        secondary: &["kira", "hizmet", "eser", "satış", "bedel"],
        risk: "Türkiye'de yerleşikler arasında yapılan belirli sözleşmelerde bedelin döviz veya dövize endeksli belirlenmesi yasaktır; istisnaları kontrol edin.",
        fallback: "Sözleşme bedeli Türk Lirası olarak ödenir; döviz istisnası varsa hukuki dayanağı açıkça yazılır.",
    },
    RuleDef {
        code: "tbk_444_rekabet",
        statute: "TBK m. 444–445",
        severity: "yuksek",
        title: "Rekabet Yasağı Süre / Yer / Konu Sınırı",
        primary: &["rekabet yasağı", "rakip firmada çalışamaz", "rekabet etmeme"],
        secondary: &[],
        risk: "TBK m. 445 gereği rekabet yasağı özel durum ve koşullar dışında iki yılı aşamaz; yer, zaman ve iş türü yönünden makul sınırlandırılmalıdır.",
        fallback: "Rekabet yasağı sözleşmenin sona ermesinden itibaren en fazla 1 yıl, belirlenen şehir ve doğrudan faaliyet alanıyla sınırlı olarak uygulanır.",
    },
    RuleDef {
        code: "tbk_20_25_gik",
        statute: "TBK m. 20–25",
        severity: "yuksek",
        title: "Genel İşlem Koşulları (Tek Taraflı Değişiklik / Fesih)",
        primary: &["tek taraflı değiştirme hakkı", "önceden bildirmeksizin fesih", "itiraz hakkından feragat"],
        secondary: &[],
        risk: "TBK m. 20–25 uyarınca karşı taraf aleyhine tek taraflı değişiklik veya aşırı dengesiz şartlar yazılmamış sayılabilir.",
        fallback: "Esaslı değişiklikler en az 30 gün önceden yazılı bildirim ve karşılıklı mutabakatla yapılır.",
    },
    RuleDef {
        code: "kvkk_5_9_veri",
        statute: "KVKK m. 5–9",
        severity: "yuksek",
        title: "Kişisel Veri Paylaşımı / Yurtdışı Aktarım",
        primary: &["kişisel veri", "yurtdışına aktar", "yurt dışına aktar", "üçüncü kişilerle paylaş"],
        secondary: &[],
        risk: "6698 s. KVKK m. 9 kapsamında yurtdışı aktarım veya üçüncü kişi paylaşımı için açık rıza, yeterlilik kararı veya standart sözleşme gerekir.",
        fallback: "Kişisel veriler 6698 s. KVKK'ya uygun olarak yalnızca sözleşmenin ifasıyla sınırlı işlenir ve yurtdışı aktarım standart sözleşmeye tabi tutulur.",
    },
];

/// Sözleşmeyi Türk emredici hukuk kuralları ve büro playbook kuralları açısından denetler.
pub fn audit_contract_playbook(input: &ContractAuditInput) -> ContractAuditReport {
    let text = &input.contract_text;
    let low = tr_lowercase(text);
    let mut findings = Vec::new();

    for rule in MANDATORY_RULES {
        if let Some(pos) = find_rule_hit(&low, rule.primary, rule.secondary) {
            findings.push(PlaybookFinding {
                code: rule.code.to_string(),
                statute: rule.statute.to_string(),
                severity: rule.severity.to_string(),
                title: rule.title.to_string(),
                quote: extract_char_window(text, map_lower_offset(text, pos), 45, 75),
                risk_explanation: rule.risk.to_string(),
                suggested_fallback: rule.fallback.to_string(),
            });
        }
    }

    push_role_specific_findings(text, &low, input, &mut findings);
    push_custom_findings(text, &low, &input.custom_rules, &mut findings);

    let critical_count = findings.iter().filter(|f| f.severity == "kritik").count();
    let score: u32 = findings
        .iter()
        .map(|f| match f.severity.as_str() {
            "kritik" => 25,
            "yuksek" => 15,
            _ => 8,
        })
        .sum();
    let risk_score = score.min(100) as u8;

    let suggested_comments = findings
        .iter()
        .enumerate()
        .map(|(i, f)| RedlineComment {
            id: i + 1,
            anchor_snippet: f.quote.chars().take(48).collect(),
            author: "Kukla Playbook".to_string(),
            text: format!("[{} - {}] {} Öneri: {}", f.statute, f.severity, f.risk_explanation, f.suggested_fallback),
        })
        .collect();

    ContractAuditReport {
        findings,
        critical_count,
        risk_score,
        suggested_comments,
    }
}

fn push_role_specific_findings(
    text: &str,
    low: &str,
    input: &ContractAuditInput,
    findings: &mut Vec<PlaybookFinding>,
) {
    if let Some(pos) = find_rule_hit(low, &["mahkemeleri yetkilidir", "icra daireleri yetkilidir"], &[]) {
        if !input.is_counterparty_merchant {
            findings.push(PlaybookFinding {
                code: "hmk_17_yetki".to_string(),
                statute: "HMK m. 17".to_string(),
                severity: "kritik".to_string(),
                title: "Tacir Olmayan Tarafla Yetki Sözleşmesi".to_string(),
                quote: extract_char_window(text, map_lower_offset(text, pos), 45, 75),
                risk_explanation: "HMK m. 17 uyarınca yetki sözleşmesi yalnızca tacirler veya kamu tüzel kişileri arasında geçerlidir.".to_string(),
                suggested_fallback: "Yetkili mahkeme HMK m. 6–16 genel ve özel yetki kurallarına göre belirlenir.".to_string(),
            });
        }
    }
    if let Some(pos) = find_rule_hit(low, &["cezai şart", "ceza koşulu"], &[]) {
        if input.is_counterparty_merchant {
            findings.push(PlaybookFinding {
                code: "ttk_18_2_ceza".to_string(),
                statute: "TTK m. 18/2".to_string(),
                severity: "orta".to_string(),
                title: "Tacir Sıfatıyla Cezai Şart İndirimi Kısıtı".to_string(),
                quote: extract_char_window(text, map_lower_offset(text, pos), 45, 75),
                risk_explanation: "Tacir borçlu kural olarak aşırı ceza koşulunun indirilmesini talep edemez.".to_string(),
                suggested_fallback: "Cezai şart üst sınırı toplam sözleşme bedelinin %10'u ile sınırlandırılır.".to_string(),
            });
        }
    }
    let labor_ctx = input.party_role == "isci" || input.party_role == "isveren" || low.contains("işçi") || low.contains("isci");
    if labor_ctx {
        if let Some(pos) = find_rule_hit(low, &["ibra eder", "tüm haklarından feragat", "ibra edilmiştir"], &[]) {
            findings.push(PlaybookFinding {
                code: "tbk_420_ibra".to_string(),
                statute: "TBK m. 420".to_string(),
                severity: "kritik".to_string(),
                title: "İşçi İbranamesi Geçerlilik Şartı Riski".to_string(),
                quote: extract_char_window(text, map_lower_offset(text, pos), 45, 75),
                risk_explanation: "TBK m. 420 uyarınca sözleşme bitiminden en az 1 ay sonra yazılı, kalem kalem belirtilmiş ve banka yoluyla ödenmeyen ibra kesin hükümsüzdür.".to_string(),
                suggested_fallback: "İbra hükmü sözleşmeden çıkarılır; sona erme sonrası yasal koşullara uygun ayrı ibraname düzenlenir.".to_string(),
            });
        }
    }
}

fn push_custom_findings(
    text: &str,
    low: &str,
    rules: &[CustomPlaybookRule],
    findings: &mut Vec<PlaybookFinding>,
) {
    for (i, rule) in rules.iter().enumerate() {
        let kw = tr_lowercase(rule.keyword.trim());
        if kw.is_empty() {
            continue;
        }
        if let Some(pos) = low.find(&kw) {
            findings.push(PlaybookFinding {
                code: format!("custom_{}", i + 1),
                statute: "Büro Playbook".to_string(),
                severity: "orta".to_string(),
                title: rule.title.clone(),
                quote: extract_char_window(text, map_lower_offset(text, pos), 40, 60),
                risk_explanation: "Büro içi müzakere kuralı tetiklendi.".to_string(),
                suggested_fallback: rule.fallback_clause.clone(),
            });
        }
    }
}

fn find_rule_hit(low: &str, primary: &[&str], secondary: &[&str]) -> Option<usize> {
    let p = primary.iter().filter_map(|n| low.find(n)).min()?;
    if secondary.is_empty() {
        return Some(p);
    }
    secondary.iter().any(|s| low.contains(s)).then_some(p)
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
