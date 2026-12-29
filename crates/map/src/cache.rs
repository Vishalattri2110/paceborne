// SPDX-License-Identifier: Apache-2.0
//! Tiles on the device: one SQLite file. Tiles that were only looked at make room for newer ones
//! when a limit is reached. Tiles of a saved area stay until the area is deleted.

use crate::tile::Tile;
use rusqlite::{params, Connection, OptionalExtension as _, Row};
use std::{path::Path, time::Duration};

pub type Result<T = ()> = rusqlite::Result<T>;

pub const FILE: &str = "maps.db";
const DAY: i64 = 86_400;

/// A tile as it was sent. Empty data stands for a place where there is nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stored {
    pub data: Vec<u8>,
    pub etag: Option<String>,
    pub modified: Option<String>,
    /// Seconds since 1970 when it was asked for and until when it need not be asked for again.
    pub fetched: i64,
    pub fresh: i64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Room {
    /// Bytes of tiles that were looked at.
    pub loose: u64,
    /// Bytes of tiles that belong to saved areas.
    pub kept: u64,
    pub tiles: u64,
}

pub struct Cache {
    db: Connection,
    limit: u64,
    loose: u64,
}

const TABLES: &str = "
    CREATE TABLE tile (
        id INTEGER PRIMARY KEY,
        source TEXT NOT NULL, z INTEGER NOT NULL, x INTEGER NOT NULL, y INTEGER NOT NULL,
        etag TEXT, modified TEXT,
        fetched INTEGER NOT NULL, fresh INTEGER NOT NULL, used INTEGER NOT NULL,
        kept INTEGER NOT NULL DEFAULT 0, size INTEGER NOT NULL,
        data BLOB NOT NULL
    );
    CREATE UNIQUE INDEX tile_place ON tile (source, z, x, y);
    CREATE INDEX tile_used ON tile (kept, used);
    CREATE TABLE area (id INTEGER PRIMARY KEY AUTOINCREMENT, json TEXT NOT NULL);
    CREATE TABLE area_tile (
        area INTEGER NOT NULL REFERENCES area (id) ON DELETE CASCADE,
        tile INTEGER NOT NULL REFERENCES tile (id) ON DELETE CASCADE,
        PRIMARY KEY (area, tile)
    ) WITHOUT ROWID;
    CREATE INDEX area_tile_tile ON area_tile (tile);
    CREATE TABLE note (key TEXT PRIMARY KEY, text TEXT NOT NULL, fresh INTEGER NOT NULL) WITHOUT ROWID;
    PRAGMA user_version = 1;
";

impl Cache {
    pub fn open(dir: &Path, limit: u64) -> Result<Cache> {
        // An error in making the folder shows when the file is opened.
        let _ = std::fs::create_dir_all(dir);
        Cache::set_up(Connection::open(dir.join(FILE))?, limit)
    }

    pub fn in_memory(limit: u64) -> Result<Cache> {
        Cache::set_up(Connection::open_in_memory()?, limit)
    }

    fn set_up(mut db: Connection, limit: u64) -> Result<Cache> {
        db.busy_timeout(Duration::from_secs(10))?;
        db.pragma_update(None, "auto_vacuum", "INCREMENTAL")?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        // Tiles can be fetched again, so a power cut may cost the last ones.
        db.pragma_update(None, "synchronous", "NORMAL")?;
        db.pragma_update(None, "foreign_keys", true)?;
        let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if tx.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? == 0 {
            tx.execute_batch(TABLES)?;
        }
        tx.commit()?;
        let loose = db.query_row("SELECT coalesce(sum(size), 0) FROM tile WHERE kept = 0", [], |r| r.get(0))?;
        Ok(Cache { db, limit, loose })
    }

    fn read(r: &Row) -> Result<Stored> {
        Ok(Stored { data: r.get(0)?, etag: r.get(1)?, modified: r.get(2)?, fetched: r.get(3)?, fresh: r.get(4)? })
    }

    pub fn get(&self, source: &str, t: Tile, now: i64) -> Result<Option<Stored>> {
        let mut query = self.db.prepare_cached(
            "SELECT data, etag, modified, fetched, fresh, used, id FROM tile
             WHERE source = ?1 AND z = ?2 AND x = ?3 AND y = ?4",
        )?;
        let found = query
            .query_row(params![source, t.z, t.x, t.y], |r| {
                Ok((Cache::read(r)?, r.get::<_, i64>(5)?, r.get::<_, i64>(6)?))
            })
            .optional()?;
        let Some((stored, used, id)) = found else { return Ok(None) };
        // Writing each time would wear the storage for nothing.
        if now - used > DAY / 4 {
            self.db.prepare_cached("UPDATE tile SET used = ?1 WHERE id = ?2")?.execute([now, id])?;
        }
        Ok(Some(stored))
    }

    pub fn has(&self, source: &str, t: Tile) -> Result<bool> {
        self.db
            .prepare_cached("SELECT 1 FROM tile WHERE source = ?1 AND z = ?2 AND x = ?3 AND y = ?4")?
            .exists(params![source, t.z, t.x, t.y])
    }

    pub fn put(&mut self, source: &str, t: Tile, tile: &Stored) -> Result {
        let old: Option<(u64, i64)> = self
            .db
            .prepare_cached("SELECT size, kept FROM tile WHERE source = ?1 AND z = ?2 AND x = ?3 AND y = ?4")?
            .query_row(params![source, t.z, t.x, t.y], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        // A row costs about 100 bytes besides its data.
        let size = tile.data.len() as u64 + 100;
        self.db
            .prepare_cached(
                "INSERT INTO tile (source, z, x, y, etag, modified, fetched, fresh, used, size, data)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?7, ?9, ?10)
                 ON CONFLICT (source, z, x, y) DO UPDATE SET etag = excluded.etag, modified = excluded.modified,
                     fetched = excluded.fetched, fresh = excluded.fresh, used = excluded.used,
                     size = excluded.size, data = excluded.data",
            )?
            .execute(params![
                source,
                t.z,
                t.x,
                t.y,
                tile.etag,
                tile.modified,
                tile.fetched,
                tile.fresh,
                size,
                tile.data
            ])?;
        match old {
            Some((_, kept)) if kept > 0 => {}
            Some((old, _)) => self.loose = self.loose.saturating_sub(old) + size,
            None => self.loose += size,
        }
        if self.loose > self.limit {
            self.make_room(self.limit / 10 * 9)?;
        }
        Ok(())
    }

    /// The server says that the copy is still good.
    pub fn refresh(&self, source: &str, t: Tile, now: i64, fresh: i64) -> Result {
        self.db
            .prepare_cached(
                "UPDATE tile SET fetched = ?5, fresh = ?6, used = ?5 WHERE source = ?1 AND z = ?2 AND x = ?3 AND y = ?4",
            )?
            .execute(params![source, t.z, t.x, t.y, now, fresh])?;
        Ok(())
    }

    /// Deletes the tiles that were not used for longest.
    fn make_room(&mut self, goal: u64) -> Result {
        while self.loose > goal {
            let mut gone = 0u64;
            {
                let mut query = self.db.prepare_cached(
                    "DELETE FROM tile WHERE id IN (SELECT id FROM tile WHERE kept = 0 ORDER BY used LIMIT 32) RETURNING size",
                )?;
                for size in query.query_map([], |r| r.get::<_, u64>(0))? {
                    gone += size?;
                }
            }
            if gone == 0 {
                self.loose = 0;
                break;
            }
            self.loose = self.loose.saturating_sub(gone);
        }
        self.shrink()
    }

    /// Gives the space of deleted tiles back to the system.
    fn shrink(&self) -> Result {
        self.db.prepare("PRAGMA incremental_vacuum")?.query([])?.next()?;
        Ok(())
    }

    pub fn set_limit(&mut self, limit: u64) -> Result {
        self.limit = limit;
        if self.loose > limit {
            self.make_room(limit)
        } else {
            Ok(())
        }
    }

    /// Deletes everything that belongs to no saved area.
    pub fn clear(&mut self) -> Result {
        self.make_room(0)
    }

    pub fn room(&self) -> Result<Room> {
        self.db.query_row(
            "SELECT coalesce(sum(CASE WHEN kept = 0 THEN size END), 0),
                    coalesce(sum(CASE WHEN kept > 0 THEN size END), 0), count(*) FROM tile",
            [],
            |r| Ok(Room { loose: r.get(0)?, kept: r.get(1)?, tiles: r.get(2)? }),
        )
    }

    /// The mean size of the tiles of a zoom, when enough are known.
    pub fn mean_size(&self, source: &str, z: u8) -> Result<Option<f64>> {
        self.db.query_row(
            "SELECT CASE WHEN count(*) >= 8 THEN avg(size) END
             FROM (SELECT size FROM tile WHERE source = ?1 AND z = ?2 LIMIT 400)",
            params![source, z],
            |r| r.get(0),
        )
    }

    pub fn add_area(&self, json: &str) -> Result<i64> {
        self.db.execute("INSERT INTO area (json) VALUES (?1)", [json])?;
        Ok(self.db.last_insert_rowid())
    }

    pub fn change_area(&self, id: i64, json: &str) -> Result {
        self.db.execute("UPDATE area SET json = ?2 WHERE id = ?1", params![id, json])?;
        Ok(())
    }

    /// Each area with its text, its tiles and their bytes.
    pub fn areas(&self) -> Result<Vec<(i64, String, u64, u64)>> {
        self.db
            .prepare(
                "SELECT area.id, area.json, count(tile.id), coalesce(sum(tile.size), 0) FROM area
                 LEFT JOIN area_tile ON area_tile.area = area.id LEFT JOIN tile ON tile.id = area_tile.tile
                 GROUP BY area.id ORDER BY area.id",
            )?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect()
    }

    /// Ties tiles that are here to an area. Returns how many of them are here.
    pub fn keep(&mut self, area: i64, source: &str, tiles: &[Tile]) -> Result<u64> {
        let tx = self.db.transaction()?;
        let mut count = 0;
        let mut freed = 0;
        {
            let mut find = tx
                .prepare_cached("SELECT id, size, kept FROM tile WHERE source = ?1 AND z = ?2 AND x = ?3 AND y = ?4")?;
            let mut tie = tx.prepare_cached("INSERT OR IGNORE INTO area_tile (area, tile) VALUES (?1, ?2)")?;
            let mut mark = tx.prepare_cached("UPDATE tile SET kept = kept + 1 WHERE id = ?1")?;
            for t in tiles {
                let row = find
                    .query_row(params![source, t.z, t.x, t.y], |r| {
                        Ok((r.get::<_, i64>(0)?, r.get::<_, u64>(1)?, r.get::<_, i64>(2)?))
                    })
                    .optional()?;
                let Some((id, size, kept)) = row else { continue };
                count += 1;
                if tie.execute([area, id])? > 0 {
                    mark.execute([id])?;
                    freed += if kept == 0 { size } else { 0 };
                }
            }
        }
        tx.commit()?;
        self.loose = self.loose.saturating_sub(freed);
        Ok(count)
    }

    /// Deletes an area and the tiles that no other area needs.
    pub fn drop_area(&mut self, id: i64) -> Result {
        let tx = self.db.transaction()?;
        tx.execute("UPDATE tile SET kept = kept - 1 WHERE id IN (SELECT tile FROM area_tile WHERE area = ?1)", [id])?;
        tx.execute("DELETE FROM tile WHERE kept = 0 AND id IN (SELECT tile FROM area_tile WHERE area = ?1)", [id])?;
        tx.execute("DELETE FROM area WHERE id = ?1", [id])?;
        tx.commit()?;
        self.shrink()
    }

    /// Small texts, such as where the tiles of a source are.
    pub fn note(&self, key: &str) -> Result<Option<(String, i64)>> {
        self.db
            .query_row("SELECT text, fresh FROM note WHERE key = ?1", [key], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()
    }

    pub fn put_note(&self, key: &str, text: &str, fresh: i64) -> Result {
        self.db
            .execute("INSERT OR REPLACE INTO note (key, text, fresh) VALUES (?1, ?2, ?3)", params![key, text, fresh])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tile(x: u32) -> Tile {
        Tile { z: 14, x, y: 7 }
    }

    fn stored(size: usize, now: i64) -> Stored {
        Stored { data: vec![1; size], etag: Some("e".into()), modified: None, fetched: now, fresh: now + 10 }
    }

    #[test]
    fn old_tiles_make_room() {
        let mut c = Cache::in_memory(100_000).unwrap();
        for x in 0..200 {
            c.put("a", tile(x), &stored(900, i64::from(x))).unwrap();
        }
        let room = c.room().unwrap();
        assert!(room.loose <= 100_000 && room.loose > 50_000 && room.kept == 0, "{room:?}");
        assert_eq!(room.loose, c.loose);
        assert_eq!(c.get("a", tile(0), 300).unwrap(), None);
        assert_eq!(c.get("a", tile(199), 300).unwrap(), Some(stored(900, 199)));
        assert!(!c.has("b", tile(199)).unwrap());
        c.clear().unwrap();
        assert_eq!(c.room().unwrap(), Room::default());
    }

    #[test]
    fn areas_keep_their_tiles() {
        let mut c = Cache::in_memory(50_000).unwrap();
        for x in 0..20 {
            c.put("a", tile(x), &stored(900, 1)).unwrap();
        }
        let (one, two) = (c.add_area("one").unwrap(), c.add_area("two").unwrap());
        let tiles: Vec<Tile> = (0..12).map(tile).collect();
        assert_eq!(c.keep(one, "a", &tiles[..10]).unwrap(), 10);
        assert_eq!(c.keep(one, "a", &tiles[..10]).unwrap(), 10);
        assert_eq!(c.keep(two, "a", &tiles[8..]).unwrap(), 4);
        assert_eq!(c.room().unwrap(), Room { loose: 8000, kept: 12_000, tiles: 20 });
        // Many newer ones push out the loose tiles only.
        for x in 100..200 {
            c.put("a", tile(x), &stored(900, 5)).unwrap();
        }
        assert!(tiles.iter().all(|t| c.has("a", *t).unwrap()) && !c.has("a", tile(15)).unwrap());
        // A newer copy stays in the area.
        c.put("a", tile(3), &stored(1900, 9)).unwrap();
        assert_eq!(c.areas().unwrap(), [(one, "one".into(), 10, 11_000), (two, "two".into(), 4, 4000)]);
        c.drop_area(one).unwrap();
        assert!(!c.has("a", tile(3)).unwrap() && c.has("a", tile(9)).unwrap());
        assert_eq!(c.room().unwrap().kept, 4000);
        assert_eq!(c.room().unwrap().loose, c.loose);
    }

    #[test]
    fn opens_again() {
        let dir = std::env::temp_dir().join(format!("paceborne-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut c = Cache::open(&dir, 1 << 20).unwrap();
        c.put("a", tile(1), &stored(10, 1)).unwrap();
        c.refresh("a", tile(1), 50, 90).unwrap();
        c.put_note("k", "v", 7).unwrap();
        drop(c);
        let c = Cache::open(&dir, 1 << 20).unwrap();
        assert_eq!(c.get("a", tile(1), 60).unwrap().unwrap().fresh, 90);
        assert_eq!((c.loose, c.note("k").unwrap()), (110, Some(("v".into(), 7))));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn mean_sizes_need_some_tiles() {
        let mut c = Cache::in_memory(1 << 20).unwrap();
        for x in 0..8 {
            assert_eq!(c.mean_size("a", 14).unwrap(), None);
            c.put("a", tile(x), &stored(900, 1)).unwrap();
        }
        assert_eq!(c.mean_size("a", 14).unwrap(), Some(1000.0));
    }
}
