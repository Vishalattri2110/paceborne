// SPDX-License-Identifier: Apache-2.0
//! The licences of the libraries in the program, gathered from their packages into
//! `generated/assets/licences.txt`. The app shows that file.

use crate::{output, package::rustc_host, root, write, Result};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs,
    path::Path,
    process::Command,
};

/// Part of the Android package, and not Rust.
const ANDROID: &str = "AndroidX libraries and the Kotlin standard library";

/// `name` is the package with the program, `triple` the machine that it is built for.
pub fn gather(name: &str, triple: Option<&str>) -> Result {
    let triple = triple.map_or_else(rustc_host, |t| Ok(t.to_string()))?;
    let mut cargo = Command::new(env!("CARGO"));
    cargo.current_dir(root()).args(["metadata", "--format-version", "1", "--locked", "--filter-platform", &triple]);
    let all: Value = serde_json::from_str(&output(&mut cargo)?).map_err(|e| e.to_string())?;
    let mut texts: BTreeMap<String, (String, BTreeSet<String>)> = BTreeMap::new();
    let mut plain = BTreeSet::new();
    for package in inside(&all, name) {
        let text = |key: &str| package[key].as_str().unwrap_or_default();
        // Our own crates have no source.
        if package["source"].is_null() {
            continue;
        }
        let title = format!("{} {} ({})", text("name"), text("version"), text("license"));
        let found = Path::new(text("manifest_path")).parent().map(files).unwrap_or_default();
        if found.is_empty() {
            plain.insert(title.clone());
        }
        for file in found {
            let words = file.split_whitespace().collect::<Vec<_>>().join(" ");
            texts.entry(words).or_insert_with(|| (file, BTreeSet::new())).1.insert(title.clone());
        }
    }
    if triple.contains("android") {
        plain.insert(format!("{ANDROID} (Apache-2.0)"));
    }
    let mut parts: Vec<(String, String)> = texts
        .into_values()
        .map(|(text, names)| (names.into_iter().collect::<Vec<_>>().join(", "), text.trim().replace(MARK, " ")))
        .collect();
    parts.sort_by_key(|p| p.0.to_lowercase());
    if !plain.is_empty() {
        let names = plain.into_iter().collect::<Vec<_>>().join("\n");
        parts.push(("Without a licence file of their own".into(), names));
    }
    let out: String = parts.iter().map(|(names, text)| format!("{MARK}{names}\n{text}\n")).collect();
    eprintln!("{} licence texts, {} KB", parts.len(), out.len() / 1024);
    write(&root().join("generated/assets/licences.txt"), out.as_bytes())
}

/// Starts each part of the file.
const MARK: char = '\u{1e}';

/// The packages that end up in the program: no build scripts, no tests, no macros.
fn inside<'a>(all: &'a Value, name: &str) -> Vec<&'a Value> {
    let list = |v: &'a Value| v.as_array().map(Vec::as_slice).unwrap_or_default();
    let by_id: HashMap<&str, &Value> =
        list(&all["packages"]).iter().filter_map(|p| Some((p["id"].as_str()?, p))).collect();
    let nodes: HashMap<&str, &Value> =
        list(&all["resolve"]["nodes"]).iter().filter_map(|n| Some((n["id"].as_str()?, n))).collect();
    let is_macro = |p: &Value| p["targets"].as_array().is_some_and(|t| t.iter().any(|t| t["kind"][0] == "proc-macro"));
    let mut open: Vec<&str> = by_id.iter().filter(|(_, p)| p["name"] == name).map(|(id, _)| *id).collect();
    let mut seen = BTreeSet::new();
    while let Some(id) = open.pop() {
        if by_id.get(id).is_none_or(|p| is_macro(p)) || !seen.insert(id) {
            continue;
        }
        for dep in nodes.get(id).map(|n| list(&n["deps"])).unwrap_or_default() {
            if list(&dep["dep_kinds"]).iter().any(|k| k["kind"].is_null()) {
                open.extend(dep["pkg"].as_str());
            }
        }
    }
    seen.into_iter().filter_map(|id| by_id.get(id).copied()).collect()
}

/// The texts of a package. With a choice of licences the Apache one, which is the app's own, stays out.
fn files(dir: &Path) -> Vec<String> {
    let mut found: Vec<(String, String)> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_uppercase();
            let ours = ["LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT", "UNLICENSE"]
                .iter()
                .any(|n| name.starts_with(n));
            ours.then(|| Some((name, fs::read_to_string(e.path()).ok()?))).flatten()
        })
        .collect();
    if found.iter().any(|(n, _)| !n.contains("APACHE") && !n.starts_with("NOTICE")) {
        found.retain(|(n, _)| !n.contains("APACHE"));
    }
    found.sort();
    found.into_iter().map(|(_, text)| text).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_in_the_program_counts() {
        let dep = |id: &str, kind: Value| serde_json::json!({"pkg": id, "dep_kinds": [{"kind": kind}]});
        let package = |id: &str, kind: &str| serde_json::json!({"id": id, "name": id, "targets": [{"kind": [kind]}]});
        let all = serde_json::json!({
            "packages": [package("app", "bin"), package("lib", "lib"), package("tool", "lib"), package("mac", "proc-macro")],
            "resolve": {"nodes": [
                {"id": "app", "deps": [dep("lib", Value::Null), dep("tool", "build".into()), dep("mac", Value::Null)]},
                {"id": "lib", "deps": []},
            ]},
        });
        let names: Vec<&str> = inside(&all, "app").iter().filter_map(|p| p["name"].as_str()).collect();
        assert_eq!(names, ["app", "lib"]);
    }
}
