use crate::core::rag::hybrid::tr_lowercase;

pub const STATUTE_TABLE: &[(&str, &str)] = &[
    ("tbk", "6098"), ("bk", "818"), ("tmk", "4721"), ("mk", "743"),
    ("hmk", "6100"), ("humk", "1086"), ("tck", "5237"), ("cmk", "5271"),
    ("iik", "2004"), ("isk", "4857"), ("1475", "1475"), ("ttk", "6102"),
    ("tkhk", "6502"), ("kmk", "634"), ("iyuk", "2577"), ("vuk", "213"),
    ("aatuhk", "6183"), ("ssgssk", "5510"), ("sgk", "5510"), ("kvkk", "6698"),
    ("smk", "6769"), ("fsek", "5846"), ("ktk", "2918"), ("avk", "1136"),
    ("dmk", "657"), ("anayasa", "2709"), ("mohuk", "5718"), ("6570", "6570"),
    ("3095", "3095"), ("5651", "5651"), ("6284", "6284"), ("5326", "5326"),
    ("4054", "4054"), ("5411", "5411"), ("6361", "6361"),
];

pub const LEGAL_SYNONYMS: &[(&str, &str)] = &[
    ("kira uyarlama", "\"aşırı ifa güçlüğü\" kira"),
    ("aşırı ifa güçlüğü", "TBK 138 uyarlama"),
    ("mobbing", "\"psikolojik taciz\" işçi"),
    ("ecrimisil", "\"haksız işgal tazminatı\""),
    ("muris muvazaası", "\"mirastan mal kaçırma\" tapu iptal"),
    ("kıdem tazminatı", "1475 14 kıdem tazminatı"),
    ("işe iade", "\"geçersiz fesih\" 4857"),
    ("itirazın iptali", "İİK 67 \"icra inkar tazminatı\""),
    ("tahliye", "\"ihtiyaç nedeniyle tahliye\""),
    ("yoksulluk nafakası", "TMK 175 nafaka"),
    ("boşanma", "TMK 166 boşanma"),
    ("manevi tazminat", "TBK 58 \"manevi tazminat\""),
    ("sebepsiz zenginleşme", "TBK 77 \"sebepsiz zenginleşme\""),
    ("ayıplı mal", "6502 \"ayıplı mal\" tazminat"),
    ("fazla mesai", "4857 \"fazla çalışma\""),
    ("haksız fiil", "TBK 49 \"haksız fiil\""),
    ("sözleşmenin feshi", "TBK 112 fesih tazminat"),
    ("ihtiyaç tahliyesi", "TBK 350 tahliye"),
];

pub const PARTY_HEADERS: &[&str] = &[
    "davacı", "davalı", "müvekkil", "vekili", "şüpheli", "sanık", "mağdur", "katılan",
    "müşteki", "tckn", "adres", "tc", "t.c.", "telefon", "eposta", "e-posta", "iban",
];

pub const LEGAL_WHITELIST: &[&str] = &[
    "yargıtay", "danıştay", "hukuk", "ceza", "genel", "kurulu", "kurul", "dairesi", "daire",
    "mahkemesi", "mahkeme", "istinaf", "bölge", "adliye", "anayasa", "borçlar", "medeni",
    "ticaret", "icra", "iflas", "iş", "kanunu", "kanun", "tüketici", "kat", "mülkiyeti",
    "kira", "tazminat", "tazminatı", "nafaka", "velayet", "tapu", "miras", "kıdem", "ihbar",
    "fazla", "mesai", "alacak", "itiraz", "iptal", "tahliye", "uyarlama", "bozma", "onama",
    "fesih", "sözleşme", "kusur", "işçi", "işveren", "asliye", "sulh", "idare", "vergi",
    "türk", "cumhuriyet", "bam", "hgk", "cgk", "ibk", "yibk", "iddk", "vddk", "tbk", "bk",
    "tmk", "hmk", "tck", "cmk", "iik", "isk", "ttk", "tkhk", "kmk", "iyuk", "vuk", "kvkk",
    "sgk", "ktk", "dmk", "smk", "fsek", "avk", "mohuk", "aşırı", "ifa", "güçlüğü", "esastan",
    "usulden", "ret", "kabul", "kısmen", "kararı", "esas", "karar", "sayılı", "madde", "maddesi",
    "hükmü", "gerekçe", "hüküm", "sonuç", "taraflar", "davada", "dava", "talebi", "talep",
    "müvekkil", "davacı", "davalı", "şüpheli", "sanık", "alacaklı", "borçlu", "kiracı",
    "kiralayan", "muris", "mirasçı", "tanık", "bilirkişi", "vekil",
];

pub const CHIP_STOPWORDS: &[&str] = &[
    "ve", "veya", "ile", "bir", "için", "gibi", "daha", "olan", "olarak", "kadar", "ilgili",
    "hakkında", "göre", "üzerine", "tarafından", "ancak", "fakat", "nedeniyle", "sebebiyle",
    "dolayı", "hakkinda", "tarafindan", "sonra", "önce", "karşı", "talebi", "talep", "edildi",
    "etmiştir", "olmuştur", "ilişkin", "yaparak", "üzerinden", "dair", "bu", "şu", "olanlar",
];

pub fn statute_law_no(code_lower: &str) -> Option<&'static str> {
    let norm = match code_lower {
        "i̇i̇k" | "iik" | "ıık" => "iik",
        "işk" | "isk" | "işkanunu" => "isk",
        "i̇yuk" | "iyuk" => "iyuk",
        "möhuk" | "mohuk" => "mohuk",
        other => other,
    };
    STATUTE_TABLE.iter().find(|(k, _)| *k == norm).map(|(_, v)| *v)
}

pub fn canonical_statute_code(raw: &str) -> String {
    match tr_lowercase(raw).as_str() {
        "iik" | "ıık" => "İİK".to_string(),
        "isk" | "işk" | "işkanunu" => "İşK".to_string(),
        "iyuk" => "İYUK".to_string(),
        "mohuk" | "möhuk" => "MÖHUK".to_string(),
        "anayasa" => "Anayasa".to_string(),
        other if other.chars().all(|c| c.is_ascii_digit()) => other.to_string(),
        other => other.to_uppercase(),
    }
}

pub fn legacy_statute_equivalent(code: &str, article: Option<&str>) -> Option<String> {
    let art = article?;
    match (code, art) {
        ("TBK", "49") => Some("BK 41".to_string()),
        ("BK", "41") => Some("TBK 49".to_string()),
        ("TBK", "146") => Some("BK 125".to_string()),
        ("BK", "125") => Some("TBK 146".to_string()),
        ("TBK", "19") => Some("BK 18".to_string()),
        ("BK", "18") => Some("TBK 19".to_string()),
        ("TBK", "112") => Some("BK 96".to_string()),
        ("BK", "96") => Some("TBK 112".to_string()),
        ("TBK", "344" | "350" | "352") => Some("6570".to_string()),
        ("İşK", "14") | ("1475", "14") => Some("1475 14".to_string()),
        _ => None,
    }
}
