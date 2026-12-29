// SPDX-License-Identifier: Apache-2.0
//! The bin, and activities that were made from others.

use crate::{photos::hand_over, Borrowed, Result, Store};
use paceborne_core::{edit, Activity, Point};
use rusqlite::params;

impl Store {
    /// It can be brought back until `purge`.
    pub fn delete(&self, id: &str, now_ms: i64) -> Result {
        self.db.execute("UPDATE activity SET deleted = 1, deleted_ms = ?2 WHERE id = ?1", params![id, now_ms])?;
        Ok(())
    }

    /// What was deleted and when, the latest first.
    pub fn bin(&self) -> Result<Vec<(Activity, i64)>> {
        let mut query = self
            .db
            .prepare("SELECT json, coalesce(deleted_ms, 0) FROM activity WHERE deleted = 1 ORDER BY deleted_ms DESC")?;
        let rows = query.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get(1)?)))?;
        let mut out = Vec::new();
        for row in rows {
            let (json, at) = row?;
            out.extend(Store::read(json).map(|a| (a, at)));
        }
        Ok(out)
    }

    /// Forgets for good what was deleted before a moment. Only the id stays, so that a source that
    /// sends the same record again does not bring it back.
    pub fn purge(&self, before_ms: i64) -> Result {
        self.db.execute(
            "DELETE FROM track WHERE activity IN (SELECT id FROM activity WHERE deleted = 1 AND deleted_ms < ?1)",
            [before_ms],
        )?;
        self.db.execute(
            "DELETE FROM photo WHERE activity IN (SELECT id FROM activity WHERE deleted = 1 AND deleted_ms < ?1)",
            [before_ms],
        )?;
        self.db.execute(
            "UPDATE activity SET deleted = 2, start_ms = 0, sport = '', json = '' WHERE deleted = 1 AND deleted_ms < ?1",
            [before_ms],
        )?;
        Ok(())
    }

    /// Puts new activities in the place of old ones, which go to the bin.
    pub fn replace(&mut self, old: &[String], new: &[(Activity, Vec<Point>)], now_ms: i64) -> Result {
        let tx = self.db.transaction()?;
        for id in old {
            tx.execute("UPDATE activity SET deleted = 1, deleted_ms = ?2 WHERE id = ?1", params![id, now_ms])?;
        }
        for (activity, points) in new {
            Borrowed(&tx).insert(activity, points)?;
        }
        let new: Vec<Activity> = new.iter().map(|(a, _)| a.clone()).collect();
        hand_over(&tx, old, &new)?;
        tx.commit()?;
        Ok(())
    }

    /// Takes a change back, or a deletion: `id` is an activity that was made from others, or one in
    /// the bin. What was made from the originals goes, and the originals come back. Returns them;
    /// empty if they are gone for good.
    pub fn bring_back(&mut self, id: &str) -> Result<Vec<String>> {
        let mut origins = match self.activity(id)? {
            Some(live) => edit::made_from(&live),
            None => vec![id.to_string()],
        };
        let mut made: Vec<(String, Vec<String>)> = Vec::new();
        {
            let mut query = self.db.prepare("SELECT json FROM activity WHERE json LIKE '%\"made_from\"%'")?;
            let rows = query.query_map([], |r| r.get::<_, String>(0))?;
            for row in rows {
                made.extend(Store::read(row?).map(|a| (a.id.clone(), edit::made_from(&a))));
            }
        }
        // A part may have been changed again, or joined with another activity, which then comes back too.
        let mut gone: Vec<String> = Vec::new();
        loop {
            let before = (gone.len(), origins.len());
            for (id, from) in &made {
                let touched = from.iter().any(|f| origins.contains(f) || gone.contains(f));
                if touched && !gone.contains(id) && !origins.contains(id) {
                    gone.push(id.clone());
                    let new: Vec<String> =
                        from.iter().filter(|f| !gone.contains(f) && !origins.contains(f)).cloned().collect();
                    origins.extend(new);
                }
            }
            if before == (gone.len(), origins.len()) {
                break;
            }
        }
        for id in &origins {
            let sql = "SELECT count(*) FROM activity WHERE id = ?1 AND deleted < 2";
            if self.db.query_row(sql, [id], |r| r.get::<_, i64>(0))? == 0 {
                return Ok(Vec::new());
            }
        }
        let tx = self.db.transaction()?;
        for id in &gone {
            tx.execute("DELETE FROM activity WHERE id = ?1", [id])?;
        }
        for id in &origins {
            tx.execute("UPDATE activity SET deleted = 0, deleted_ms = NULL WHERE id = ?1", [id])?;
        }
        let back: Vec<Activity> = {
            let mut read = tx.prepare("SELECT json FROM activity WHERE id = ?1")?;
            origins.iter().filter_map(|id| Store::read(read.query_row([id], |r| r.get(0)).ok()?)).collect()
        };
        hand_over(&tx, &gone, &back)?;
        tx.commit()?;
        Ok(origins)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use paceborne_core::Sport;

    fn sample(id: &str) -> (Activity, Vec<Point>) {
        let points: Vec<Point> = (0..=600)
            .map(|i| Point { t: i * 1000, dist: f64::from(i) * 3.0, moving: true, ..Point::default() })
            .collect();
        let summary = paceborne_core::track::summarize(&points);
        (Activity { id: id.into(), sport: Sport::Run, summary, ..Activity::default() }, points)
    }

    fn ids(store: &Store) -> Vec<String> {
        let mut ids: Vec<String> = store.activities().unwrap().into_iter().map(|a| a.id).collect();
        ids.sort();
        ids
    }

    #[test]
    fn a_change_of_a_change_can_be_taken_back() {
        let mut store = Store::in_memory().unwrap();
        let (a, points) = sample("a");
        store.save(&a, Some(&points)).unwrap();
        let (x, y) = edit::split(&a, &points, 300_000).unwrap();
        store.replace(&["a".into()], &[x.clone(), y.clone()], 1).unwrap();
        assert_eq!(ids(&store).len(), 2);
        let z = edit::crop(&x.0, &x.1, 0, 100_000).unwrap();
        store.replace(std::slice::from_ref(&x.0.id), std::slice::from_ref(&z), 2).unwrap();
        // The last change first.
        assert_eq!(store.bring_back(&z.0.id).unwrap(), std::slice::from_ref(&x.0.id));
        assert_eq!(ids(&store).len(), 2);
        store.replace(std::slice::from_ref(&x.0.id), &[z], 3).unwrap();
        // The first change takes the later one with it.
        assert_eq!(store.bring_back(&y.0.id).unwrap(), ["a"]);
        assert_eq!(ids(&store), ["a"]);
        assert_eq!(store.points("a").unwrap(), points);
        assert!(store.bin().unwrap().is_empty());
        assert!(store.bring_back("a").unwrap().is_empty());
        // From the bin the same way.
        store.replace(&["a".into()], &[x, y], 4).unwrap();
        store.bring_back("a").unwrap();
        assert_eq!(ids(&store), ["a"]);
    }

    #[test]
    fn what_was_deleted_stays_deleted() {
        let mut store = Store::in_memory().unwrap();
        let batch = paceborne_health::connect::Batch { activities: vec![sample("hc-1")], ..Default::default() };
        store.save_batch(&batch).unwrap();
        store.delete("hc-1", 5).unwrap();
        store.save_batch(&batch).unwrap();
        assert!(ids(&store).is_empty());
        store.purge(6).unwrap();
        store.save_batch(&batch).unwrap();
        assert!(store.bring_back("hc-1").unwrap().is_empty());
        assert!(ids(&store).is_empty() && store.bin().unwrap().is_empty());
    }
}
