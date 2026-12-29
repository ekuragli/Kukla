use kukla_lib::core::udf::parse_udf;
use kukla_lib::core::udf_write::build_udf_bytes;
use std::fs;
use std::io::Read;

#[test]
fn udf_write_and_parse_roundtrip_preserves_turkish_and_cdata_sequence() {
    let title = "DAVA DİLEKÇESİ — ğüşöçıİĞÜŞÖÇ";
    let body = "Birinci paragraf: kıdem tazminatı.\nİkinci paragraf: özel dizi ]]> burada korunmalı.\nÜçüncü paragraf: sonuç ve talep.";

    let bytes = build_udf_bytes(body, Some(title)).expect("UDF üretilmeli");
    let path = std::env::temp_dir().join(format!("kukla_udf_rt_{}.udf", uuid::Uuid::new_v4()));
    fs::write(&path, &bytes).expect("geçici UDF yazılamadı");

    let parsed = parse_udf(&path).expect("üretilen UDF okunmalı");

    // content.xml içinde gerçek UYAP format_id="1.8" ve CDATA bulunmalı.
    let file = fs::File::open(&path).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut raw_xml = String::new();
    archive
        .by_name("content.xml")
        .unwrap()
        .read_to_string(&mut raw_xml)
        .unwrap();
    let _ = fs::remove_file(&path);

    assert!(raw_xml.contains(r#"format_id="1.8""#));
    assert!(raw_xml.contains("<![CDATA["));
    assert!(raw_xml.contains(r#"bold="true""#));
    assert!(parsed.text.contains(title), "başlık eksik: {}", parsed.text);
    assert!(
        parsed.text.contains("kıdem tazminatı"),
        "Türkçe gövde eksik: {}",
        parsed.text
    );
    assert!(
        parsed.text.contains("]]>"),
        "CDATA bölme/birleştirme bozuk: {}",
        parsed.text
    );
    assert!(parsed.text.contains("sonuç ve talep."));
}
