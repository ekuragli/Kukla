//! Bulut LLM özel (`custom`) uç noktaları için SSRF ve güvenli çıkış doğrulaması.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// Verilen IP adresinin özel, yerel veya bulut metadata aralığında olup olmadığını denetler.
pub fn is_blocked_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_blocked_ipv4(v4),
        IpAddr::V6(v6) => is_blocked_ipv6(v6),
    }
}

fn is_blocked_ipv4(v4: Ipv4Addr) -> bool {
    let octets = v4.octets();
    let is_cgnat = octets[0] == 100 && (64..=127).contains(&octets[1]);
    let is_benchmark = octets[0] == 198 && (18..=19).contains(&octets[1]);
    let is_docs = (octets[0] == 192 && octets[1] == 0 && octets[2] == 2)
        || (octets[0] == 198 && octets[1] == 51 && octets[2] == 100)
        || (octets[0] == 203 && octets[1] == 0 && octets[2] == 113);
    let is_this_network = octets[0] == 0;

    v4.is_private()
        || v4.is_loopback()
        || v4.is_link_local()
        || v4.is_unspecified()
        || v4.is_broadcast()
        || v4.is_multicast()
        || is_cgnat
        || is_benchmark
        || is_docs
        || is_this_network
}

fn is_blocked_ipv6(v6: Ipv6Addr) -> bool {
    if let Some(mapped) = v6.to_ipv4() {
        return is_blocked_ipv4(mapped);
    }

    let seg0 = v6.segments()[0];
    let is_ula = (seg0 & 0xfe00) == 0xfc00;
    let is_link_local = (seg0 & 0xffc0) == 0xfe80;

    v6.is_loopback() || v6.is_unspecified() || v6.is_multicast() || is_ula || is_link_local
}

fn is_blocked_hostname(host: &str) -> bool {
    host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
        || host == "metadata.google.internal"
}

fn normalize_host(raw_host: &str) -> String {
    raw_host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim_end_matches('.')
        .to_ascii_lowercase()
}

/// Özel bulut uç noktasını sözdizimi, şema ve sabit IP/host kurallarına göre doğrular.
pub fn validate_cloud_base_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Özel bulut uç nokta adresi boş olamaz.".to_string());
    }

    let url = reqwest::Url::parse(trimmed)
        .map_err(|e| format!("Geçersiz bulut uç nokta adresi: {}", e))?;

    if url.scheme() != "https" {
        return Err("Özel bulut uç noktası yalnızca HTTPS olmalıdır.".to_string());
    }

    if !url.username().is_empty() || url.password().is_some() {
        return Err("Bulut uç nokta adresinde kullanıcı bilgisi bulunamaz.".to_string());
    }

    let Some(host_raw) = url.host_str() else {
        return Err("Bulut uç nokta adresinde ana bilgisayar bulunamadı.".to_string());
    };
    let host = normalize_host(host_raw);
    if host.is_empty() {
        return Err("Bulut uç nokta adresinde ana bilgisayar boş olamaz.".to_string());
    }

    if let Ok(ip) = host.parse::<IpAddr>() {
        if is_blocked_ip(ip) {
            return Err("Özel, yerel veya bulut metadata IP adreslerine erişim engellendi.".to_string());
        }
    } else if is_blocked_hostname(&host) {
        return Err("Yerel veya dahili ana bilgisayarlara erişim engellendi.".to_string());
    }

    Ok(trimmed.trim_end_matches('/').to_string())
}

/// DNS çözümlemesi dahil gerçek ağ çıkışı öncesi SSRF denetimi yapar.
pub async fn validate_cloud_url_egress(raw: &str) -> Result<String, String> {
    let normalized = validate_cloud_base_url(raw)?;
    let url = reqwest::Url::parse(&normalized)
        .map_err(|e| format!("Geçersiz bulut uç nokta adresi: {}", e))?;

    let host_raw = url
        .host_str()
        .ok_or_else(|| "Bulut uç nokta adresinde ana bilgisayar bulunamadı.".to_string())?;
    let host = normalize_host(host_raw);
    let port = url.port_or_known_default().unwrap_or(443);

    if host.parse::<IpAddr>().is_ok() {
        return Ok(normalized);
    }

    let addrs = tokio::net::lookup_host((host.as_str(), port))
        .await
        .map_err(|e| format!("Ana bilgisayar çözümlenemedi: {}", e))?;

    let mut resolved_any = false;
    for addr in addrs {
        resolved_any = true;
        if is_blocked_ip(addr.ip()) {
            return Err("Alan adı engellenmiş bir IP adresine çözümlendi.".to_string());
        }
    }

    if !resolved_any {
        return Err("Ana bilgisayar herhangi bir IP adresine çözümlenemedi.".to_string());
    }

    Ok(normalized)
}
