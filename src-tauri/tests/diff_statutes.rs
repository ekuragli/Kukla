use std::fs;
use std::path::{Path, PathBuf};

use kukla_lib::core::diff::{compare_texts, DiffOp};
use kukla_lib::core::statutes::{
    default_statutes, find_statute_references, load_statutes, reset_statutes, save_statutes,
    StatuteEntry,
};

struct TestDir(PathBuf);

impl TestDir {
    fn new(prefix: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("{}_{}", prefix, uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).expect("create temp dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn lcs_diff_detects_added_removed_and_unchanged_lines() {
    let left = "Madde 1: Kira bedeli 10.000 TL'dir.\nMadde 2: Ödeme günü ayın 5'idir.\nMadde 3: Süre 1 yıldır.";
    let right = "Madde 1: Kira bedeli 15.000 TL'dir.\nMadde 2: Ödeme günü ayın 5'idir.\nMadde 3: Süre 1 yıldır.\nMadde 4: Depozito 2 aylıktır.";

    let summary = compare_texts(left, right);
    assert_eq!(summary.unchanged, 2);
    assert_eq!(summary.removed, 1);
    assert_eq!(summary.added, 2);
    assert!(!summary.truncated);
    assert!(summary.lines.iter().any(|l| l.op == DiffOp::Added && l.text.contains("Madde 4")));
    assert!(summary.lines.iter().any(|l| l.op == DiffOp::Removed && l.text.contains("10.000")));
}

#[test]
fn extracts_turkish_statute_references_and_persists_custom_db() {
    let db = default_statutes();
    let sample = "Davacı, TBK m. 138 uyarınca uyarlama ve İşK md. 25 kapsamında haklı fesih ile HMK madde 119 şartlarını ileri sürmüştür.";
    let hits = find_statute_references(sample, &db);
    assert_eq!(hits.len(), 3);
    assert!(hits.iter().any(|h| h.code == "TBK" && h.article == "138"));
    assert!(hits.iter().any(|h| h.code == "İşK" && h.article == "25"));
    assert!(hits.iter().any(|h| h.code == "HMK" && h.article == "119"));

    let dir = TestDir::new("kukla_statutes");
    let mut custom = db.clone();
    custom.version = "2026.9".to_string();
    custom.articles.push(StatuteEntry {
        code: "TBK".into(),
        article: "999".into(),
        title: "Özel Test Maddesi".into(),
        summary: "Test amaçlı özel madde.".into(),
        url: "https://www.mevzuat.gov.tr/".into(),
    });
    save_statutes(dir.path(), &custom).expect("save custom statutes");
    let loaded = load_statutes(dir.path());
    assert_eq!(loaded.version, "2026.9");
    assert!(loaded.articles.iter().any(|a| a.article == "999"));

    let reset = reset_statutes(dir.path()).expect("reset statutes");
    assert_eq!(reset.version, db.version);
}

#[test]
fn extracts_compact_statute_citations_without_duplicates() {
    let db = default_statutes();
    let sample = "TBK m.138, TBK m. 138, HMK md.119 ve İşK m.25/II kapsamında incelenmiştir.";
    let hits = find_statute_references(sample, &db);
    assert_eq!(hits.len(), 3);
    assert!(hits.iter().any(|h| h.code == "TBK" && h.article == "138"));
    assert!(hits.iter().any(|h| h.code == "HMK" && h.article == "119"));
    assert!(hits.iter().any(|h| h.code == "İşK" && h.article == "25"));
}
