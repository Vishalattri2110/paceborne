// SPDX-License-Identifier: Apache-2.0
//! Which addresses that a person types may get data: https anywhere, http only on this device and in
//! the home network, because everybody on the way can read it.

use std::net::IpAddr;

/// `address` is a full one, such as `https://example.com/v1` or `http://127.0.0.1:8080`.
pub fn is_safe(address: &str) -> bool {
    let odd = |c: char| c.is_whitespace() || c.is_control() || matches!(c, '\\' | '@' | '?' | '#');
    if address.contains(odd) {
        return false;
    }
    let (home_only, rest) = match (address.strip_prefix("https://"), address.strip_prefix("http://")) {
        (Some(rest), _) => (false, rest),
        (_, Some(rest)) => (true, rest),
        _ => return false,
    };
    let Some(host) = host(rest.split('/').next().unwrap_or("")) else { return false };
    !home_only || is_near(&host)
}

/// The name or number before the port.
fn host(text: &str) -> Option<String> {
    let (host, port) = match text.strip_prefix('[') {
        Some(v6) => v6.split_once(']')?,
        None => text.find(':').map_or((text, ""), |at| text.split_at(at)),
    };
    let port_fits = port.is_empty() || port.strip_prefix(':').is_some_and(|p| p.parse::<u16>().is_ok());
    let letters = |c: char| c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | ':');
    (port_fits && !host.is_empty() && host.chars().all(letters)).then(|| host.to_lowercase())
}

/// This device or the home network.
fn is_near(host: &str) -> bool {
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => ip.is_loopback() || ip.is_private() || ip.is_link_local(),
        Ok(IpAddr::V6(ip)) => ip.is_loopback() || matches!(ip.segments()[0] & 0xffc0, 0xfe80 | 0xfc00..=0xfdff),
        Err(_) => {
            host == "localhost"
                || [".localhost", ".local", ".lan", ".home", ".home.arpa", ".internal"]
                    .iter()
                    .any(|e| host.ends_with(e))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn https_anywhere_and_http_only_at_home() {
        for fine in [
            "https://example.com",
            "https://example.com:8443/v1",
            "http://localhost:11434/v1",
            "http://127.0.0.1",
            "http://192.168.1.20:8080",
            "http://10.0.0.4/v1",
            "http://[::1]:8080",
            "http://[fd12::3]",
            "http://desk.local:1234",
        ] {
            assert!(is_safe(fine), "{fine}");
        }
        for wrong in [
            "",
            "example.com",
            "http://example.com",
            "http://localhost.example.com",
            "http://127.0.0.1@example.com",
            "http://8.8.8.8",
            "http://[2001:db8::1]",
            "ftp://localhost",
            "https://",
            "https://exa mple.com",
            "https://example.com:port",
            "https://example.com/?key=1",
        ] {
            assert!(!is_safe(wrong), "{wrong}");
        }
    }
}
