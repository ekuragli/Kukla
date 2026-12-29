use kukla_lib::commands::open_link::{html_escape, validate_external_http_url};

#[test]
fn html_escape_handles_all_dangerous_chars() {
    let input = "<script>'\"&></script>";
    let out = html_escape(input);
    assert!(!out.contains('<'));
    assert!(!out.contains('>'));
    assert!(out.contains("&lt;"));
    assert!(out.contains("&gt;"));
    assert!(out.contains("&quot;"));
    assert!(out.contains("&#39;"));
    assert!(!out.contains('\''));
    assert!(!out.contains('&') || out.contains("&amp;"));
}

#[test]
fn html_escape_preserves_safe_text() {
    let out = html_escape("Mahkeme Kararı 2022/123");
    assert_eq!(out, "Mahkeme Kararı 2022/123");
}

#[test]
fn validate_external_http_url_allows_only_http_and_https() {
    assert!(validate_external_http_url("https://bedesten.adalet.gov.tr/x").is_ok());
    assert!(validate_external_http_url("http://example.com").is_ok());

    for bad in [
        "javascript:alert(1)",
        "file:///C:/Windows/win.ini",
        "calc.exe",
        "ms-msdt:/id",
        "",
    ] {
        assert!(
            validate_external_http_url(bad).is_err(),
            "should reject {}",
            bad
        );
    }
}
