// SPDX-License-Identifier: Apache-2.0
use super::*;
use paceborne_drive::{badges, facts::Facts};
use paceborne_health::{
    change,
    readiness::{readiness, together, Inputs},
    usual::{notice, Place},
};
use paceborne_report::{Input, Section};
use paceborne_store::Store;
use paceborne_train::fitness::Loads;

/// 1 June 2026, 21:30 on a clock two hours east of UTC.
const NOW: i64 = 1_780_342_200_000;

#[test]
fn it_is_the_same_every_time_and_never_from_the_future() {
    let (a, b) = (Sample::new(NOW, 120), Sample::new(NOW, 120));
    assert!(a.readings == b.readings && a.entries == b.entries && a.sleeps == b.sleeps);
    assert!(a.readings.iter().all(|r| r.end_ms <= NOW && r.origin == ORIGIN && r.kind.is_possible(r.value)));
    assert!(a.entries.iter().all(|e| e.at_ms <= NOW));
    let wrong: Vec<_> = a.entries.iter().filter_map(|e| e.check().err()).collect();
    assert!(wrong.is_empty(), "{wrong:?}");
    let mut ids: Vec<&str> = a.entries.iter().map(|e| e.id.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), a.entries.len());
    assert!(a.activities.len() == a.busy.len() && a.activities.len() > 50 && a.logs.len() > 25);
    assert!(a.nights().len() > 160);
}

#[test]
fn it_shows_what_the_pages_are_for() {
    let s = Sample::new(NOW, 120);
    let all = s.histories();
    let get = |k: Kind| all.iter().find(|h| h.kind == k).unwrap().numbers();
    let (heart, hrv) = (get(Kind::RestingHeart), get(Kind::Hrv));
    let (first, last) = (s.spans[0].day, s.spans.last().unwrap().day);
    // The heart gets quieter and the weight goes down.
    let c = change::change(&heart, first, last).unwrap();
    assert!(c.sure && c.whole < -1.5, "{c:?}");
    assert!(change::change(&get(Kind::Weight), first, last).unwrap().whole < -1.5);
    // The cold is seen on its worst day, and by more than one sign.
    let (breathing, skin) = (get(Kind::Breathing), get(Kind::SkinTemperature));
    let worst = first + Days::new(DAYS - 41);
    assert_eq!(notice(Kind::RestingHeart, &heart, worst).unwrap().place, Place::Above);
    let loads = Loads::new();
    let inputs = Inputs {
        hrv: &hrv,
        rest_heart: &heart,
        breathing: &breathing,
        skin_temperature: &skin,
        sleep_score: None,
        sleep_debt: None,
        loads: &loads,
    };
    assert!(together(&inputs, worst).is_some());
    assert!(readiness(&inputs, worst).figure.value < readiness(&inputs, last).figure.value);
}

#[test]
fn it_fills_a_report() {
    let s = Sample::new(NOW, 120);
    let (histories, nights) = (s.histories(), s.nights());
    let to = s.spans.last().unwrap().day;
    let page = paceborne_report::html(
        &Input {
            from: to - Days::new(89),
            to,
            made: to,
            person: PERSON,
            histories: &histories,
            nights: &nights,
            entries: &s.entries,
            medicines: &s.medicines,
            records: &s.records,
            sample: true,
        },
        &Section::ALL.into(),
    );
    assert!(!page.contains("No data in this time") && !page.contains("NaN"));
    assert!(page.contains("Sources: Sample data"));
    if let Ok(path) = std::env::var("PACEBORNE_REPORT") {
        std::fs::write(path, page).unwrap();
    }
}

#[test]
fn it_earns_badges() {
    let s = Sample::new(NOW, 120);
    let steps = s.histories().iter().find(|h| h.kind == Kind::Steps).unwrap().numbers();
    let facts = Facts::new(s.activities.clone()).with(paceborne_drive::facts::What::Steps, steps);
    let today = s.spans.last().unwrap().day;
    assert!(badges::earned(&facts, today).len() >= 3 && !badges::next(&facts, today).is_empty());
}

/// What the store gives back is what the pages work with.
#[test]
fn it_goes_through_the_store() {
    let mut store = Store::in_memory().unwrap();
    let s = Sample::new(NOW, 120);
    let from = s.spans[DAYS as usize - 7].day;
    let to = s.spans.last().unwrap().day;
    let new: Vec<_> = s.entries.iter().filter(|e| e.day() >= from).cloned().collect();
    new.iter().for_each(|e| store.save_entry(e).unwrap());
    s.medicines.iter().for_each(|m| store.keep(m).unwrap());
    s.records.iter().for_each(|r| store.keep(r).unwrap());
    s.foods.iter().for_each(|f| store.keep(f).unwrap());
    s.logs.iter().for_each(|l| store.keep(l).unwrap());
    let back = store.entries(&[], from, to).unwrap();
    assert_eq!(back.len(), new.len());
    assert!(new.iter().all(|e| back.contains(e)));
    assert_eq!(store.kept::<Medicine>().unwrap().len(), s.medicines.len());
    assert_eq!(store.kept::<Record>().unwrap().len(), s.records.len());
    assert_eq!(store.kept::<Food>().unwrap(), s.foods);
    assert_eq!(store.kept::<Log>().unwrap().len(), s.logs.len());
    let weights = store.history(Kind::Weight, &s.spans, &[]).unwrap();
    assert_eq!(weights.days.len(), new.iter().filter(|e| matches!(e.item, paceborne_diary::Item::Weight(_))).count());
}
