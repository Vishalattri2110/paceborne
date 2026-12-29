// SPDX-License-Identifier: Apache-2.0
use crate::{output, root, Result};
use std::process::Command;

const BANNED: [&str; 42] = [
    "png", "ico", "icns", "jpg", "jpeg", "gif", "webp", "avif", "svg", "bmp", "mp4", "webm", "mov", "mkv", "wav",
    "mp3", "ogg", "opus", "flac", "m4a", "ttf", "otf", "woff", "woff2", "jar", "aar", "keystore", "jks", "apk", "ipa",
    "dmg", "zip", "gz", "deb", "exe", "dll", "so", "onnx", "pack", "pbf", "fit", "db",
];

/// Files of our own that must name their licence.
const CODE: [&str; 8] = ["rs", "kt", "kts", "swift", "css", "py", "sh", "toml"];

/// Looks at every file git tracks or would add.
pub fn run() -> Result {
    let list = output(Command::new("git").current_dir(root()).args([
        "ls-files",
        "-z",
        "--cached",
        "--others",
        "--exclude-standard",
    ]))?;
    let mut bad = Vec::new();
    let mut seen = 0;
    for name in list.split('\0').filter(|n| !n.is_empty()) {
        let path = root().join(name);
        if !path.is_file() {
            continue;
        }
        seen += 1;
        let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        if BANNED.contains(&extension.as_str()) {
            bad.push(format!("{name}: .{extension} files do not belong in the repository"));
            continue;
        }
        let bytes = std::fs::read(&path).map_err(|e| format!("{name}: {e}"))?;
        if bytes.contains(&0) || std::str::from_utf8(&bytes).is_err() {
            bad.push(format!("{name}: this is not text"));
            continue;
        }
        let head = &bytes[..bytes.len().min(300)];
        let own = CODE.contains(&extension.as_str()) && !name.starts_with('.') && name != "rustfmt.toml";
        if own && !String::from_utf8_lossy(head).contains("SPDX-License-Identifier: Apache-2.0") {
            bad.push(format!("{name}: the licence line is missing"));
        }
    }
    if seen == 0 {
        return Err("no files to check".into());
    }
    if bad.is_empty() {
        println!("{seen} files checked, all text");
        Ok(())
    } else {
        Err(bad.join("\n"))
    }
}
