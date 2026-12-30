use serde::{Deserialize, Serialize};

use crate::core::rag::hybrid::tr_lowercase;
use crate::models::DecisionSource;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthorityTier {
    Ibk,
    GenelKurul,
    Daire,
    Bam,
    Yerel,
}

impl AuthorityTier {
    pub fn as_str(&self) -> &'static str {
        match self {
            AuthorityTier::Ibk => "ibk",
            AuthorityTier::GenelKurul => "genel_kurul",
            AuthorityTier::Daire => "daire",
            AuthorityTier::Bam => "bam",
            AuthorityTier::Yerel => "yerel",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            AuthorityTier::Ibk => "İBK",
            AuthorityTier::GenelKurul => "HGK/CGK/Kurul",
            AuthorityTier::Daire => "Daire",
            AuthorityTier::Bam => "BAM",
            AuthorityTier::Yerel => "Yerel",
        }
    }

    pub fn priority_rank(&self) -> u8 {
        match self {
            AuthorityTier::Ibk => 4,
            AuthorityTier::GenelKurul => 3,
            AuthorityTier::Daire => 2,
            AuthorityTier::Bam => 1,
            AuthorityTier::Yerel => 0,
        }
    }
}

pub fn classify_authority(daire: Option<&str>, source: &DecisionSource) -> AuthorityTier {
    let lower = tr_lowercase(daire.unwrap_or(""));
    if contains_any(
        &lower,
        &[
            "içtihadı birleştirme",
            "ictihadi birlestirme",
            "yibk",
            "ibk",
            "büyük genel kurul",
        ],
    ) {
        return AuthorityTier::Ibk;
    }
    if contains_any(
        &lower,
        &[
            "hukuk genel kurul",
            "hgk",
            "ceza genel kurul",
            "cgk",
            "idari dava daireleri",
            "iddk",
            "vergi dava daireleri",
            "vddk",
            "başkanlar kurul",
        ],
    ) {
        return AuthorityTier::GenelKurul;
    }
    if contains_any(&lower, &["bölge adliye", "bolge adliye", "bam", "bölge idare", "bim"]) {
        return AuthorityTier::Bam;
    }
    if contains_any(
        &lower,
        &[
            "asliye",
            "sulh",
            "iş mahkemesi",
            "aile mahkemesi",
            "tüketici mahkemesi",
            "icra hukuk",
            "ağır ceza",
            "yerel",
        ],
    ) {
        return AuthorityTier::Yerel;
    }
    match source {
        DecisionSource::Bam => AuthorityTier::Bam,
        _ => AuthorityTier::Daire,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerdictAnalysis {
    pub outcome_tag: String,
    pub outcome_label: String,
    pub evidence_quote: Option<String>,
    pub has_dissent: bool,
    pub has_concurring_reason: bool,
}

impl VerdictAnalysis {
    pub fn uncertain(has_dissent: bool, has_concurring_reason: bool) -> Self {
        Self {
            outcome_tag: "belirsiz".to_string(),
            outcome_label: "Belirsiz".to_string(),
            evidence_quote: None,
            has_dissent,
            has_concurring_reason,
        }
    }
}

const VERDICT_MARKERS: &[&str] = &[
    "hüküm:",
    "hüküm :",
    "sonuç:",
    "sonuç :",
    "vii. karar",
    "vi. karar",
    "v. karar",
    "iv. karar",
    "iii. karar",
    "karar:",
    "yukarıda açıklanan nedenlerle",
    "açıklanan nedenlerle",
    "açıklanan gerekçelerle",
];

const DISSENT_MARKERS: &[&str] = &["karşı oy", "muhalefet şerhi", "karşı görüş", "ayrık oy"];
const CONCURRING_MARKERS: &[&str] = &["değişik gerekçe", "farklı gerekçe"];
const CLOSING_MARKERS: &[&str] = &[
    "oy birliği",
    "oybirliği",
    "oy çokluğu",
    "oyçokluğu",
    "karar verildi",
];

/// Karar sonucunu YALNIZCA hüküm/sonuç bölümünden çıkarır.
///
/// Gerekçe/özet içinde geçen önceki bozma atıflarından yanlış etiket üretmez;
/// güvenilir bir hüküm bölümü yoksa `"belirsiz"` ve `evidence_quote: None` döner.
pub fn extract_verdict(full_text: &str, authority: AuthorityTier) -> VerdictAnalysis {
    if full_text.trim().is_empty() {
        return VerdictAnalysis::uncertain(false, false);
    }

    let chars: Vec<(usize, char)> = full_text.char_indices().collect();
    let tail_start_char = (chars.len() * 45) / 100;
    let tail_start_byte = chars.get(tail_start_char).map(|(b, _)| *b).unwrap_or(0);
    let tail_raw = &full_text[tail_start_byte..];
    let tail_lower = tr_lowercase(tail_raw);

    let has_dissent = contains_any(&tail_lower, DISSENT_MARKERS);
    let has_concurring = contains_any(&tail_lower, CONCURRING_MARKERS);

    let Some(window_raw) = isolate_verdict_window(full_text, tail_raw) else {
        return VerdictAnalysis::uncertain(has_dissent, has_concurring);
    };

    let window_lower = tr_lowercase(&window_raw);
    if let Some((tag, label, needle)) = classify_window(&window_lower, authority) {
        let quote = extract_evidence_quote(&window_raw, needle);
        VerdictAnalysis {
            outcome_tag: tag.to_string(),
            outcome_label: label.to_string(),
            evidence_quote: Some(quote),
            has_dissent,
            has_concurring_reason: has_concurring,
        }
    } else {
        VerdictAnalysis::uncertain(has_dissent, has_concurring)
    }
}

fn isolate_verdict_window(full_text: &str, tail_raw: &str) -> Option<String> {
    let tail_lower = tr_lowercase(tail_raw);
    let mut best_marker_pos: Option<usize> = None;
    for marker in VERDICT_MARKERS {
        if let Some(pos) = tail_lower.rfind(marker) {
            best_marker_pos = Some(best_marker_pos.map_or(pos, |cur| cur.max(pos)));
        }
    }

    let raw_slice = if let Some(char_pos_lower) = best_marker_pos {
        let byte_start = map_lower_byte_offset(tail_raw, char_pos_lower);
        &tail_raw[byte_start..]
    } else {
        let total_chars = full_text.chars().count();
        let fallback_start_char = total_chars.saturating_sub(1200);
        let fallback_byte = full_text
            .char_indices()
            .nth(fallback_start_char)
            .map(|(b, _)| b)
            .unwrap_or(0);
        let last_chunk = &full_text[fallback_byte..];
        let last_lower = tr_lowercase(last_chunk);
        if !contains_any(&last_lower, CLOSING_MARKERS) {
            return None;
        }
        last_chunk
    };

    let slice_lower = tr_lowercase(raw_slice);
    let mut cut_at: Option<usize> = None;
    for marker in DISSENT_MARKERS.iter().chain(CONCURRING_MARKERS.iter()) {
        if let Some(pos) = slice_lower.find(marker) {
            if pos > 20 {
                cut_at = Some(cut_at.map_or(pos, |cur| cur.min(pos)));
            }
        }
    }

    let trimmed = if let Some(pos) = cut_at {
        let byte_end = map_lower_byte_offset(raw_slice, pos);
        &raw_slice[..byte_end]
    } else {
        raw_slice
    };

    Some(trimmed.to_string())
}

fn classify_window(
    window_lower: &str,
    authority: AuthorityTier,
) -> Option<(&'static str, &'static str, &'static str)> {
    if authority == AuthorityTier::Bam {
        let has_kaldir = window_lower.contains("kaldırılmasına")
            || window_lower.contains("kaldırılarak")
            || window_lower.contains("kaldirilmasina")
            || window_lower.contains("kaldirilarak");
        if has_kaldir {
            if contains_any(
                window_lower,
                &["yeniden", "kabulüne", "reddi", "hüküm"],
            ) {
                return Some((
                    "bam_kaldirma_yeniden",
                    "BAM Kaldırma (Yeniden Hüküm)",
                    "kaldır",
                ));
            }
            if contains_any(
                window_lower,
                &["gönderilmesine", "iadesine", "yeniden yargılama"],
            ) {
                return Some((
                    "bam_kaldirma_gonderme",
                    "BAM Kaldırma (Gönderme)",
                    "kaldır",
                ));
            }
        }
        if window_lower.contains("esastan reddine") || window_lower.contains("esastan reddi") {
            return Some(("bam_esastan_ret", "BAM Esastan Ret", "esastan redd"));
        }
        if window_lower.contains("usulden reddine") {
            return Some(("usulden_ret", "Usulden Ret", "usulden reddine"));
        }
    }

    if window_lower.contains("düzelterek onanmasına")
        || window_lower.contains("düzeltilerek onanmasına")
    {
        return Some(("duzelterek_onama", "Düzelterek Onama", "onanmasına"));
    }
    let has_bozma = window_lower.contains("bozulmasına");
    let has_onama = window_lower.contains("onanmasına");
    if window_lower.contains("kısmen bozulmasına") || (has_bozma && has_onama) {
        return Some(("kismen_bozma", "Kısmen Bozma", "bozulmasına"));
    }
    if has_bozma {
        return Some(("bozma", "Bozma", "bozulmasına"));
    }
    if has_onama {
        return Some(("onama", "Onama", "onanmasına"));
    }
    if contains_any(
        window_lower,
        &[
            "usulden reddine",
            "temyiz dilekçesinin reddine",
            "görevsizlik",
        ],
    ) {
        return Some(("usulden_ret", "Usulden Ret", "reddine"));
    }
    None
}

fn extract_evidence_quote(window_raw: &str, needle_lower: &str) -> String {
    let lower = tr_lowercase(window_raw);
    let pos_lower = lower.find(needle_lower).unwrap_or(0);
    let center = map_lower_byte_offset(window_raw, pos_lower);
    let chars: Vec<(usize, char)> = window_raw.char_indices().collect();
    let center_idx = chars
        .iter()
        .position(|(b, _)| *b >= center)
        .unwrap_or(0);
    let start_idx = center_idx.saturating_sub(80);
    let end_idx = (center_idx + 120).min(chars.len());
    let start_byte = chars.get(start_idx).map(|(b, _)| *b).unwrap_or(0);
    let end_byte = chars
        .get(end_idx)
        .map(|(b, _)| *b)
        .unwrap_or(window_raw.len());
    let raw = window_raw[start_byte..end_byte]
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    truncate_chars(&raw, 220)
}

fn map_lower_byte_offset(original: &str, lower_byte_offset: usize) -> usize {
    let mut lower_bytes = 0usize;
    for (orig_byte, ch) in original.char_indices() {
        if lower_bytes >= lower_byte_offset {
            return orig_byte;
        }
        lower_bytes += tr_lowercase(&ch.to_string()).len();
    }
    original.len()
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut iter = text.chars();
    let collected: String = iter.by_ref().take(max_chars).collect();
    if iter.next().is_some() {
        format!("{collected}…")
    } else {
        collected
    }
}

fn contains_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|n| haystack.contains(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_prior_reversal_in_body_when_verdict_is_onama() {
        let text = "İlk derece mahkemesi kararı daha önce Yargıtay 9. Hukuk Dairesince bozulmuştur. \
                    Bozma üzerine yapılan yargılama sonucunda yeni hüküm kurulmuştur. \
                    HÜKÜM: Yukarıda açıklanan nedenlerle temyiz itirazlarının reddi ile usul ve yasaya uygun \
                    bulunan hükmün ONANMASINA oy birliği ile karar verildi.";
        let res = extract_verdict(text, AuthorityTier::Daire);
        assert_eq!(res.outcome_tag, "onama");
        assert!(res.evidence_quote.is_some());
        assert!(!res.has_dissent);
    }

    #[test]
    fn returns_uncertain_for_truncated_body_without_verdict_section() {
        let text = "Taraflar arasındaki uyuşmazlık kira bedelinin uyarlanmasına ilişkindir. \
                    İlk kararın daha önce bozulmasına karar verilmişti ve dosya tekrar incelenmektedir. \
                    Dosya kapsamına göre bilirkişi raporu yetersiz olup yeniden hesaplama yapılması gerekmektedir.";
        let res = extract_verdict(text, AuthorityTier::Daire);
        assert_eq!(res.outcome_tag, "belirsiz");
        assert!(res.evidence_quote.is_none());
    }

    #[test]
    fn distinguishes_kismen_duzelterek_and_bam_outcomes() {
        let kismen = "SONUÇ: Hükmün faiz yönünden BOZULMASINA, diğer yönlerden ONANMASINA karar verildi.";
        assert_eq!(extract_verdict(kismen, AuthorityTier::Daire).outcome_tag, "kismen_bozma");

        let duzelt = "SONUÇ: Hükmün düzeltilerek ONANMASINA oy birliği ile karar verildi.";
        assert_eq!(extract_verdict(duzelt, AuthorityTier::Daire).outcome_tag, "duzelterek_onama");

        let bam_ret = "HÜKÜM: İstinaf başvurusunun ESASTAN REDDİNE oy birliğiyle karar verildi.";
        assert_eq!(extract_verdict(bam_ret, AuthorityTier::Bam).outcome_tag, "bam_esastan_ret");

        let bam_kaldir = "HÜKÜM: İlk derece kararının KALDIRILMASINA ve yeniden hüküm kurulmasına karar verildi.";
        assert_eq!(extract_verdict(bam_kaldir, AuthorityTier::Bam).outcome_tag, "bam_kaldirma_yeniden");
    }

    #[test]
    fn distinguishes_karsi_oy_from_degisik_gerekce() {
        let dissent = "SONUÇ: Hükmün BOZULMASINA oy çokluğu ile karar verildi.\nKARŞI OY: Çoğunluk görüşüne katılmıyorum.";
        let r1 = extract_verdict(dissent, AuthorityTier::GenelKurul);
        assert_eq!(r1.outcome_tag, "bozma");
        assert!(r1.has_dissent);

        let concur = "SONUÇ: Hükmün ONANMASINA oy birliği ile karar verildi.\nDEĞİŞİK GEREKÇE: Sonuca katılıyorum.";
        let r2 = extract_verdict(concur, AuthorityTier::Daire);
        assert_eq!(r2.outcome_tag, "onama");
        assert!(!r2.has_dissent);
        assert!(r2.has_concurring_reason);
    }
}
