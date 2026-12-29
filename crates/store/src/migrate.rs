// SPDX-License-Identifier: Apache-2.0
//! Each step takes the database from one version to the next. A step that was released is never
//! changed; a new one is added at the end.

use crate::{Result, StoreError};
use rusqlite::Connection;

const STEPS: &[&str] = &[
    "
    CREATE TABLE kv (key TEXT PRIMARY KEY, json TEXT NOT NULL) WITHOUT ROWID;
    CREATE TABLE activity (
        id TEXT PRIMARY KEY,
        start_ms INTEGER NOT NULL,
        sport TEXT NOT NULL,
        json TEXT NOT NULL,
        deleted INTEGER NOT NULL DEFAULT 0
    );
    CREATE INDEX activity_start ON activity (start_ms);
    CREATE TABLE track (
        activity TEXT PRIMARY KEY REFERENCES activity (id) ON DELETE CASCADE,
        data BLOB NOT NULL
    );
",
    "
    CREATE TABLE reading (
        kind TEXT NOT NULL,
        start_ms INTEGER NOT NULL,
        end_ms INTEGER NOT NULL,
        value REAL NOT NULL,
        value2 REAL,
        source TEXT NOT NULL,
        origin TEXT NOT NULL,
        device TEXT NOT NULL,
        record TEXT NOT NULL,
        PRIMARY KEY (kind, start_ms, origin, record)
    ) WITHOUT ROWID;
    CREATE INDEX reading_record ON reading (record);
    CREATE TABLE sleep (
        record TEXT PRIMARY KEY,
        start_ms INTEGER NOT NULL,
        end_ms INTEGER NOT NULL,
        json TEXT NOT NULL
    );
    CREATE INDEX sleep_end ON sleep (end_ms);
",
];

pub fn run(db: &mut Connection) -> Result {
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let version: u32 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version as usize > STEPS.len() {
        return Err(StoreError::Newer);
    }
    for step in &STEPS[version as usize..] {
        tx.execute_batch(step)?;
    }
    tx.pragma_update(None, "user_version", STEPS.len() as u32)?;
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_once_and_refuses_the_future() {
        let mut db = Connection::open_in_memory().unwrap();
        run(&mut db).unwrap();
        run(&mut db).unwrap();
        db.pragma_update(None, "user_version", 99).unwrap();
        assert!(matches!(run(&mut db), Err(StoreError::Newer)));
    }
}
