// SPDX-License-Identifier: Apache-2.0
//! What every number of the daily health part means, how it is made and how far it can be trusted.
//! The app shows these texts, and docs/HEALTH.md holds the same.

mod body;
mod movement;
mod sleep;
mod state;
mod training;
mod trends;

pub use paceborne_train::explain::Topic;

/// A heading with its topics.
pub struct Area {
    pub title: &'static str,
    pub topics: &'static [Topic],
}

pub const AREAS: &[Area] = &[
    Area { title: "Values and trends", topics: trends::TOPICS },
    Area { title: "Sleep", topics: sleep::TOPICS },
    Area { title: "Readiness and strain", topics: state::TOPICS },
    Area { title: "Movement and energy", topics: movement::TOPICS },
    Area { title: "Training and calm", topics: training::TOPICS },
    Area { title: "Body, food and cycle", topics: body::TOPICS },
];

pub fn topic(key: &str) -> Option<&'static Topic> {
    AREAS.iter().flat_map(|a| a.topics).find(|t| t.key == key)
}

/// All topics as a page.
pub fn page() -> String {
    let mut out = String::new();
    for area in AREAS {
        out.push_str(&format!("## {}\n\n", area.title));
        for t in area.topics {
            out.push_str(&format!(
                "### {}\n\n{}\n\n**How.** {}\n\n**Formula.** `{}`\n\n**Source.** {}\n\n**Limits.** {}\n\n",
                t.title, t.meaning, t.method, t.formula, t.source, t.limits
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const BEGIN: &str = "<!-- made by explain::page(), do not edit below -->\n\n";

    #[test]
    fn every_topic_is_complete() {
        let all: Vec<&Topic> = AREAS.iter().flat_map(|a| a.topics).collect();
        assert_eq!(all.iter().map(|t| t.key).collect::<BTreeSet<_>>().len(), all.len());
        for t in all {
            for text in [t.title, t.meaning, t.method, t.formula, t.source, t.limits] {
                assert!(!text.is_empty() && text.trim() == text && !text.contains("  "), "{}: {text}", t.key);
            }
            for text in [t.meaning, t.method, t.source, t.limits] {
                assert!(text.ends_with('.'), "{}: {text}", t.key);
            }
        }
        assert_eq!(topic("nothing"), None);
    }

    /// `PACEBORNE_WRITE_DOCS=1 cargo test -p paceborne-health document` writes the page.
    #[test]
    fn the_document_holds_the_same() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/HEALTH.md");
        let doc = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
        let (head, body) = doc.split_once(BEGIN).unwrap();
        let page = page();
        if std::env::var_os("PACEBORNE_WRITE_DOCS").is_some() {
            std::fs::write(path, format!("{head}{BEGIN}{}\n", page.trim_end())).unwrap();
        } else {
            assert!(body.trim_end() == page.trim_end(), "write docs/HEALTH.md again, see this test");
        }
    }
}
