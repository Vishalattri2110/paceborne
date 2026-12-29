// SPDX-License-Identifier: Apache-2.0
//! The address of a server as somebody types it.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// A place in the own network, where nobody outside listens and no certificate can be had.
fn is_near(host: &str) -> bool {
    match host.trim_matches(['[', ']']).parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => near4(ip),
        Ok(IpAddr::V6(ip)) => near6(ip),
        Err(_) => {
            host == "localhost" || !host.contains('.') || host.ends_with(".local") || host.ends_with(".home.arpa")
        }
    }
}

fn near4(ip: Ipv4Addr) -> bool {
    ip.is_loopback() || ip.is_private() || ip.is_link_local()
}

fn near6(ip: Ipv6Addr) -> bool {
    match ip.to_ipv4_mapped() {
        Some(ip) => near4(ip),
        None => ip.is_loopback() || ip.segments()[0] & 0xfe00 == 0xfc00 || ip.segments()[0] & 0xffc0 == 0xfe80,
    }
}

/// The address in one form, or why it cannot be one. Outside the own network it has to be encrypted.
pub fn address(text: &str) -> Result<String, &'static str> {
    const NONE: &str = "This is not an address. It looks like run.example.org or 192.168.1.20:8080.";
    let text = text.trim().trim_end_matches('/');
    let (scheme, rest) = match text.split_once("://") {
        Some((scheme, rest)) => (Some(scheme.to_ascii_lowercase()), rest),
        None => (None, text),
    };
    let (authority, path) = rest.split_once('/').map_or((rest, ""), |(a, p)| (a, p));
    let authority = authority.to_ascii_lowercase();
    if authority.is_empty()
        || rest.chars().any(|c| c.is_whitespace() || c.is_control() || "@?#\\\"<>".contains(c))
        || !authority.is_ascii()
    {
        return Err(NONE);
    }
    let (host, port) = match authority.strip_prefix('[') {
        Some(v6) => {
            let (ip, after) = v6.split_once(']').ok_or(NONE)?;
            ip.parse::<Ipv6Addr>().map_err(|_| NONE)?;
            (&authority[..ip.len() + 2], after.strip_prefix(':').or(after.is_empty().then_some("")).ok_or(NONE)?)
        }
        None => authority.split_once(':').unwrap_or((&authority, "")),
    };
    if host.is_empty()
        || !(host.starts_with('[') || host.bytes().all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b)))
        || (authority.ends_with(':') || !port.is_empty()) && port.parse::<u16>().map_or(true, |p| p == 0)
    {
        return Err(NONE);
    }
    let near = is_near(host);
    let scheme = match scheme.as_deref() {
        Some("https") => "https",
        Some("http") if near => "http",
        Some("http") => return Err("Outside your own network the address has to begin with https. Otherwise anybody on the way could read along."),
        None => if near { "http" } else { "https" },
        Some(_) => return Err(NONE),
    };
    let slash = if path.is_empty() { "" } else { "/" };
    Ok(format!("{scheme}://{authority}{slash}{path}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_http_only_in_the_own_network() {
        let is = |text: &str, all: &str| assert_eq!(address(text).as_deref(), Ok(all), "{text}");
        is("run.example.org", "https://run.example.org");
        is(" https://Run.Example.org/paceborne/ ", "https://run.example.org/paceborne");
        is("192.168.1.20:8080", "http://192.168.1.20:8080");
        is("http://nas.local", "http://nas.local");
        is("nas:8080", "http://nas:8080");
        is("[fd00::1]:8080", "http://[fd00::1]:8080");
        is("[2001:db8::1]", "https://[2001:db8::1]");
        is("https://192.168.1.20", "https://192.168.1.20");
        for bad in ["http://run.example.org", "http://8.8.8.8", "http://172.32.0.1", "http://[2001:db8::1]"] {
            assert!(address(bad).is_err_and(|e| e.contains("https")), "{bad}");
        }
    }

    #[test]
    fn nonsense_is_no_address() {
        for bad in [
            "",
            " ",
            "https://",
            "ftp://nas",
            "a b.org",
            "http://localhost@evil.example",
            "x.org?y",
            "nas:99999",
            "nas:",
            "[::1",
            "[::1]x",
            "x.org:80:80",
            "http://127.0.0.1.evil.example",
        ] {
            assert!(address(bad).is_err(), "{bad}");
        }
    }
}
