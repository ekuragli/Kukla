use kukla_lib::commands::chat::build_chat_parts;
use kukla_lib::core::cloud_llm::{
    cloud_error_message, drain_sse_events, is_blocked_ip, parse_model_list, parse_stream_delta,
    preset, validate_cloud_base_url, ChatCompletionMessage, CloudClient, PRESETS,
};
use std::net::IpAddr;
use kukla_lib::core::rag::retrieve::RetrievedSource;

#[test]
fn presets_cover_expected_providers() {
    let ids: Vec<&str> = PRESETS.iter().map(|preset| preset.id).collect();
    assert!(ids.contains(&"openrouter"));
    assert!(ids.contains(&"groq"));
    assert!(ids.contains(&"gemini"));
    assert!(ids.contains(&"custom"));

    assert!(preset("openrouter").is_some());
    assert!(preset("nonexistent").is_none());

    let openrouter = preset("openrouter").unwrap();
    assert!(openrouter.base_url.starts_with("https://"));
    assert_eq!(openrouter.quota_url, Some("https://openrouter.ai/api/v1/key"));
    // Özel preset adres ile çalışır.
    assert!(preset("custom").unwrap().base_url.is_empty());
}

#[test]
fn parses_sse_deltas() {
    let delta = parse_stream_delta(
        r#"{"choices":[{"delta":{"role":"assistant","content":"Merhaba"}}]}"#,
    );
    assert_eq!(delta.as_deref(), Some("Merhaba"));

    // Boş içerik ve bitiş işareti parça üretmez.
    assert!(parse_stream_delta(r#"{"choices":[{"delta":{"content":""}}]}"#).is_none());
    assert!(parse_stream_delta("[DONE]").is_none());
    assert!(parse_stream_delta("bozuk-json").is_none());
}

#[test]
fn parses_model_list() {
    let body = r#"{"data":[{"id":"llama-3.3-70b-versatile"},{"id":"gpt-oss-120b"}]}"#;
    let models = parse_model_list(body).unwrap();
    // Listeyi alfabetik sıralar.
    assert_eq!(models, vec!["gpt-oss-120b", "llama-3.3-70b-versatile"]);

    assert!(parse_model_list("bozuk").is_err());
}

#[test]
fn cloud_errors_are_turkish_and_actionable() {
    assert!(cloud_error_message(401, "invalid key").contains("anahtarı"));
    assert!(cloud_error_message(403, "forbidden").contains("anahtarı"));
    assert!(cloud_error_message(429, "rate limited").contains("sınırı"));
    assert!(cloud_error_message(500, "boom").contains("500"));
}

#[test]
fn message_helpers_map_roles() {
    assert_eq!(ChatCompletionMessage::system("s").role, "system");
    assert_eq!(ChatCompletionMessage::user("u").role, "user");
    assert_eq!(ChatCompletionMessage::assistant("a").role, "assistant");
}

#[test]
fn client_trims_trailing_slash_and_exposes_model() {
    let client = CloudClient::new("https://api.example.com/v1/", "key", "model-x");
    assert_eq!(client.model(), "model-x");
}

#[test]
fn parts_feed_both_prompt_and_cloud_messages() {
    // Parçalar yapısı opencode metni ile bulut mesaj dizisi arasında paylaşılır.
    let parts = build_chat_parts(&[], &[], "Merhaba");
    assert!(parts.system.contains("TÜRKÇE"));
    assert_eq!(parts.question, "Merhaba");
    assert!(parts.history.is_empty());

    let sources = vec![RetrievedSource {
        id: "web:https://example.com".to_string(),
        label: "Haber (https://example.com)".to_string(),
        url: Some("https://example.com".to_string()),
        kind: "web",
        score: 0.5,
        text: "web metni".to_string(),
    }];
    let parts = build_chat_parts(&[], &sources, "soru");
    assert!(parts.system.contains("[Kaynak 1]"));
    assert!(parts.system.contains("[internet kaynağı]"));
}

#[test]
fn ssrf_blocks_http_file_localhost_ipv4_private_metadata_and_ipv6() {
    let blocked_urls = [
        "http://api.example.com/v1",
        "file:///etc/passwd",
        "https://user:pass@api.example.com/v1",
        "https://localhost/v1",
        "https://api.localhost./v1",
        "https://service.local/v1",
        "https://metadata.google.internal/computeMetadata/v1",
        "https://service.internal/v1",
        "https://127.0.0.1/v1",
        "https://10.0.0.1/v1",
        "https://172.16.5.4/v1",
        "https://192.168.1.10/v1",
        "https://169.254.169.254/latest/meta-data",
        "https://100.64.0.1/v1",
        "https://198.18.0.1/v1",
        "https://0.0.0.0/v1",
        "https://[::1]/v1",
        "https://[fc00::1]/v1",
        "https://[fd12:3456::1]/v1",
        "https://[fe80::1]/v1",
        "https://[::ffff:127.0.0.1]/v1",
        "https://[::ffff:169.254.169.254]/v1",
        "https://[::127.0.0.1]/v1",
    ];
    for url in blocked_urls {
        assert!(
            validate_cloud_base_url(url).is_err(),
            "engellenmeliydi: {}",
            url
        );
    }

    assert!(is_blocked_ip("192.0.2.1".parse::<IpAddr>().unwrap()));
    assert!(is_blocked_ip("198.51.100.1".parse::<IpAddr>().unwrap()));
    assert!(is_blocked_ip("203.0.113.1".parse::<IpAddr>().unwrap()));
    assert!(is_blocked_ip("255.255.255.255".parse::<IpAddr>().unwrap()));
    assert!(is_blocked_ip("224.0.0.1".parse::<IpAddr>().unwrap()));
}

#[test]
fn ssrf_allows_valid_https_public_url() {
    let normalized = validate_cloud_base_url("  https://api.example.com/v1/  ").unwrap();
    assert_eq!(normalized, "https://api.example.com/v1");
    assert!(validate_cloud_base_url("https://8.8.8.8/v1").is_ok());
    assert!(validate_cloud_base_url("https://[2001:4860:4860::8888]/v1").is_ok());
}

#[test]
fn drain_sse_events_handles_crlf_and_eof_flush() {
    let raw = "data: {\"choices\":[{\"delta\":{\"content\":\"Mer\"}}]}\r\n\r\n\
               data: {\"choices\":[{\"delta\":{\"content\":\"haba\"}}]}";
    let mut buffer = raw.replace("\r\n", "\n");
    let mut full = String::new();
    let mut updates = Vec::new();
    let mut on_delta = |text: &str| updates.push(text.to_string());

    drain_sse_events(&mut buffer, false, &mut full, &mut on_delta);
    assert_eq!(full, "Mer");
    assert!(!buffer.is_empty());

    drain_sse_events(&mut buffer, true, &mut full, &mut on_delta);
    assert_eq!(full, "Merhaba");
    assert!(buffer.is_empty());
    assert_eq!(updates, vec!["Mer", "Merhaba"]);
}
