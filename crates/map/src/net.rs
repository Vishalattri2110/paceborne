// SPDX-License-Identifier: Apache-2.0
//! The only place that talks to the network, behind a small interface so that tests need none.

use crate::source::USER_AGENT;
use std::{sync::Arc, time::Duration};
use ureq::tls::{TlsConfig, TlsProvider};

#[derive(Clone, Copy, Debug, Default)]
pub struct Ask<'a> {
    pub url: &'a str,
    /// What the server said about the copy that is here.
    pub etag: Option<&'a str>,
    pub modified: Option<&'a str>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    /// As it was sent, so perhaps still packed with gzip.
    pub body: Vec<u8>,
    pub etag: Option<String>,
    pub modified: Option<String>,
    /// Seconds that the answer stays fresh.
    pub fresh_s: Option<u64>,
    /// Seconds to wait before the next request.
    pub retry_s: Option<u64>,
}

pub trait Fetch: Send + Sync {
    /// Waits for the answer. Any status is an answer; an error means that there was none.
    fn fetch(&self, ask: &Ask) -> Result<Answer, String>;
}

/// No tile is larger.
const MOST: u64 = 24 << 20;

pub struct Http(ureq::Agent);

impl Default for Http {
    // The provider that also builds for phones with nothing but a C compiler. The other one keeps
    // secrets from the computers of the future, and there are none in a map tile.
    #[allow(deprecated)]
    fn default() -> Http {
        let tls = TlsConfig::builder()
            .provider(TlsProvider::Rustls)
            .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .build();
        let config = ureq::Agent::config_builder()
            .tls_config(tls)
            .user_agent(USER_AGENT)
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_global(Some(Duration::from_secs(40)))
            .max_idle_connections_per_host(crate::source::PARALLEL)
            .build();
        Http(config.new_agent())
    }
}

impl Fetch for Http {
    fn fetch(&self, ask: &Ask) -> Result<Answer, String> {
        let mut request = self.0.get(ask.url).header("Accept-Encoding", "gzip");
        if let Some(etag) = ask.etag {
            request = request.header("If-None-Match", etag);
        }
        if let Some(modified) = ask.modified {
            request = request.header("If-Modified-Since", modified);
        }
        let mut answer = request.call().map_err(|e| e.to_string())?;
        let head = |name: &str| {
            let all: Vec<&str> = answer.headers().get_all(name).iter().filter_map(|v| v.to_str().ok()).collect();
            (!all.is_empty()).then(|| all.join(", "))
        };
        let mut out = Answer {
            status: answer.status().as_u16(),
            etag: head("etag"),
            modified: head("last-modified"),
            fresh_s: fresh(head("cache-control").as_deref(), head("expires").as_deref(), head("date").as_deref()),
            retry_s: head("retry-after").and_then(|v| v.trim().parse().ok()),
            body: Vec::new(),
        };
        if out.status == 200 {
            out.body = answer.body_mut().with_config().limit(MOST).read_to_vec().map_err(|e| e.to_string())?;
        }
        Ok(out)
    }
}

/// How long an answer may be used without asking again (RFC 9111).
fn fresh(control: Option<&str>, expires: Option<&str>, date: Option<&str>) -> Option<u64> {
    let age = control.and_then(|c| c.split(',').find_map(|p| p.trim().strip_prefix("max-age=")?.parse().ok()));
    age.or_else(|| {
        let time = |t: &str| chrono::DateTime::parse_from_rfc2822(t).ok().map(|t| t.timestamp());
        u64::try_from(time(expires?)? - time(date?)?).ok()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read as _, Write as _},
        net::TcpListener,
    };

    #[test]
    fn reads_how_long_an_answer_is_fresh() {
        assert_eq!(fresh(Some("public, max-age=600"), None, None), Some(600));
        let (a, b) = ("Tue, 29 Dec 2026 04:45:46 GMT", "Tue, 29 Dec 2026 03:45:46 GMT");
        assert_eq!(fresh(None, Some(a), Some(b)), Some(3600));
        assert_eq!(fresh(Some("no-store"), Some("0"), Some(b)), None);
    }

    #[test]
    fn speaks_http() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/1/0/0.pbf", server.local_addr().unwrap());
        let seen = std::thread::spawn(move || {
            let mut asked = Vec::new();
            for reply in [
                "HTTP/1.1 200 OK\r\nETag: \"a\"\r\nCache-Control: public\r\nCache-Control: max-age=9\r\nContent-Length: 3\r\nConnection: close\r\n\r\nabc",
                "HTTP/1.1 304 Not Modified\r\nConnection: close\r\n\r\n",
                "HTTP/1.1 429 Too Many Requests\r\nRetry-After: 7\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            ] {
                let (mut stream, _) = server.accept().unwrap();
                let mut text = Vec::new();
                let mut buffer = [0; 1024];
                while !text.ends_with(b"\r\n\r\n") {
                    let n = stream.read(&mut buffer).unwrap();
                    text.extend(&buffer[..n]);
                }
                asked.push(String::from_utf8(text).unwrap().to_ascii_lowercase());
                stream.write_all(reply.as_bytes()).unwrap();
            }
            asked
        });
        let http = Http::default();
        let a = http.fetch(&Ask { url: &url, ..Ask::default() }).unwrap();
        assert_eq!((a.status, a.body.as_slice(), a.fresh_s), (200, &b"abc"[..], Some(9)));
        let b = http.fetch(&Ask { url: &url, etag: a.etag.as_deref(), modified: None }).unwrap();
        assert_eq!(b.status, 304);
        assert_eq!(http.fetch(&Ask { url: &url, ..Ask::default() }).unwrap().retry_s, Some(7));
        let asked = seen.join().unwrap();
        assert!(asked[0].contains("user-agent: paceborne/") && !asked[0].contains("no-cache"));
        assert!(asked[1].contains("if-none-match: \"a\""));
        assert!(http.fetch(&Ask { url: "http://127.0.0.1:1/", ..Ask::default() }).is_err());
    }
}
