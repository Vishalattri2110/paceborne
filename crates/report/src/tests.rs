// SPDX-License-Identifier: Apache-2.0
use super::*;
use paceborne_diary::{glucose::Glucose, mood::Symptom, pressure::Pressure, record::What, Item};
use paceborne_health::{day::Value, Kind};
use std::collections::BTreeMap;

fn date(text: &str) -> NaiveDate {
    text.parse().unwrap()
}

fn entry(day: &str, hour: i64, item: Item) -> Entry {
    let at_ms = date(day).and_time(chrono::NaiveTime::MIN).and_utc().timestamp_millis() + hour * 3_600_000;
    Entry { id: format!("{day}-{hour}"), at_ms, offset_min: 0, note: "a private note".into(), item }
}

fn weights() -> History {
    let days: BTreeMap<NaiveDate, Value> = date("2026-03-01")
        .iter_days()
        .take(40)
        .enumerate()
        .map(|(n, d)| (d, Value { value: 80.0 - n as f64 * 0.1, value2: None, origins: vec!["paceborne".into()] }))
        .collect();
    History { kind: Kind::Weight, days }
}

fn input<'a>(histories: &'a [History], entries: &'a [Entry], records: &'a [Record]) -> Input<'a> {
    Input {
        from: date("2026-03-01"),
        to: date("2026-04-09"),
        made: date("2026-04-10"),
        person: "Mara <Sample>",
        histories,
        nights: &[],
        entries,
        medicines: &[],
        records,
        sample: true,
    }
}

#[test]
fn a_page_for_a_doctor() {
    let histories = [weights()];
    let entries = [
        entry("2026-03-02", 7, Item::Pressure(Pressure { upper: 128.0, lower: 82.0, pulse: Some(61) })),
        entry("2026-03-03", 7, Item::Pressure(Pressure { upper: 124.0, lower: 78.0, pulse: None })),
        entry("2026-03-03", 8, Item::Glucose(Glucose { mmol: 5.6, moment: Default::default() })),
        entry("2026-03-04", 8, Item::Symptom(Symptom { name: "<script>alert(1)</script>".into(), strength: 2 })),
        // Outside the time.
        entry("2026-05-04", 8, Item::Glucose(Glucose { mmol: 25.0, moment: Default::default() })),
    ];
    let record = |title: &str, what| Record {
        id: title.into(),
        title: title.into(),
        day: None,
        note: String::new(),
        emergency: true,
        what,
    };
    let records = [
        record("Penicillin", What::Allergy { reaction: "Rash".into() }),
        record("Brother", What::Contact { phone: "555 0100".into() }),
    ];
    let page = html(&input(&histories, &entries, &records), &Section::ALL.into());
    for text in ["Mara &lt;Sample&gt;", "-3.9 kg", "126 / 80 mmHg", "5.6 mmol/l (101 mg/dl)", "Penicillin", "Rash"] {
        assert!(page.contains(text), "{text}");
    }
    for text in ["<script", "a private note", "555 0100", "25.0", "NaN", "http:", "https:"] {
        assert!(!page.contains(text), "{text}");
    }
    assert!(page.contains("No data in this time for: Sleep, Menstrual cycle, Medicines."));
    assert!(page.contains("This person is made up") && page.contains("no diagnosis"));
    for tag in ["section", "table", "svg", "figure", "div", "p", "tr"] {
        let open = page.matches(&format!("<{tag}>")).count() + page.matches(&format!("<{tag} ")).count();
        assert_eq!(open, page.matches(&format!("</{tag}>")).count(), "{tag}");
    }
}

#[test]
fn only_what_was_chosen() {
    let histories = [weights()];
    let page = html(&input(&histories, &[], &[]), &[Section::Sleep].into());
    assert!(!page.contains("Weight") && page.contains("No data in this time for: Sleep."));
}
