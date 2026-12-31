// SPDX-License-Identifier: Apache-2.0
//! Lets a test program drive the page. Only in builds for development: it runs each script that is
//! put into the file named by PACEBORNE_STEPS, and writes the answer next to it, with `.out` added.

use dioxus::prelude::*;
use std::{path::PathBuf, time::Duration};

pub async fn follow() {
    let Some(file) = std::env::var_os("PACEBORNE_STEPS").map(PathBuf::from) else { return };
    let (mut out, mut part) = (file.clone().into_os_string(), file.clone().into_os_string());
    out.push(".out");
    part.push(".part");
    loop {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let Ok(script) = std::fs::read_to_string(&file) else { continue };
        let _ = std::fs::remove_file(&file);
        let answer = match document::eval(&script).join::<serde_json::Value>().await {
            Ok(serde_json::Value::String(text)) => text,
            Ok(value) => value.to_string(),
            Err(e) => format!("error: {e}"),
        };
        if std::fs::write(&part, answer).and_then(|()| std::fs::rename(&part, &out)).is_err() {
            return;
        }
    }
}
