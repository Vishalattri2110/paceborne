// SPDX-License-Identifier: Apache-2.0
//! Asks a service for one page. Only things that somebody switched on come here.

use std::{sync::Arc, time::Duration};
use ureq::tls::{TlsConfig, TlsProvider};

pub struct Ask {
    pub url: String,
    pub headers: Vec<(String, String)>,
    /// With a body it is sent, without one it is only asked for.
    pub body: Option<String>,
    pub seconds: u64,
    /// A longer answer is not read.
    pub most: u64,
}

impl Default for Ask {
    fn default() -> Ask {
        Ask { url: String::new(), headers: Vec::new(), body: None, seconds: 30, most: 2 << 20 }
    }
}

// The provider that also builds for phones with nothing but a C compiler.
#[allow(deprecated)]
fn agent(seconds: u64) -> ureq::Agent {
    let tls = TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .http_status_as_error(false)
        // Another address is not the one that was agreed to.
        .max_redirects(0)
        .max_redirects_will_error(false)
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_global(Some(Duration::from_secs(seconds)))
        .build()
        .new_agent()
}

/// Waits for the answer: the status and the text.
pub fn wait(ask: &Ask) -> Result<(u16, String), String> {
    let agent = agent(ask.seconds);
    let mut answer = match &ask.body {
        Some(body) => {
            let mut request = agent.post(&ask.url);
            for (name, value) in &ask.headers {
                request = request.header(name, value);
            }
            request.send(body.as_str())
        }
        None => {
            let mut request = agent.get(&ask.url);
            for (name, value) in &ask.headers {
                request = request.header(name, value);
            }
            request.call()
        }
    }
    .map_err(|e| e.to_string())?;
    let text = answer.body_mut().with_config().limit(ask.most).read_to_string().map_err(|e| e.to_string())?;
    Ok((answer.status().as_u16(), text))
}

/// The status and the text of the answer, without holding up the screen.
pub async fn fetch(ask: Ask) -> Result<(u16, String), String> {
    let (send, answer) = tokio::sync::oneshot::channel();
    std::thread::Builder::new()
        .name("ask".into())
        .spawn(move || {
            let _ = send.send(wait(&ask));
        })
        .map_err(|e| e.to_string())?;
    answer.await.unwrap_or_else(|_| Err("There was no answer.".into()))
}
