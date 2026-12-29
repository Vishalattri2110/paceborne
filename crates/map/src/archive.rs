// SPDX-License-Identifier: Apache-2.0
//! Map files on the device: PMTiles version 3 and MBTiles, both open formats.

use crate::{mvt::plain, tile::Tile};
use rusqlite::{Connection, OpenFlags, OptionalExtension as _};
use std::{
    collections::HashMap,
    fs::File,
    io::{self, Read as _, Seek as _, SeekFrom},
    path::Path,
    sync::{Arc, Mutex, PoisonError},
};

#[derive(Debug, thiserror::Error)]
pub enum ArchiveError {
    #[error("the map file cannot be read: {0}")]
    Io(#[from] io::Error),
    #[error("the map file cannot be read: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("this is not a map file that can be used")]
    Unknown,
    #[error("the map file is packed in a way that is not supported; pack it with gzip")]
    Packing,
}

type Result<T> = std::result::Result<T, ArchiveError>;

pub struct Archive {
    kind: Kind,
    pub deepest: u8,
    /// The credit that the file carries, as plain text.
    pub credit: String,
}

enum Kind {
    Mb(Mutex<Connection>),
    Pm(Box<Mutex<PmTiles>>),
}

impl Archive {
    pub fn open(path: &Path) -> Result<Archive> {
        let mut start = [0; 16];
        File::open(path)?.read_exact(&mut start).map_err(|_| ArchiveError::Unknown)?;
        if start.starts_with(b"PMTiles\x03") {
            let file = PmTiles::open(File::open(path)?)?;
            return Ok(Archive {
                deepest: file.deepest,
                credit: file.credit.clone(),
                kind: Kind::Pm(Box::new(Mutex::new(file))),
            });
        }
        if !start.starts_with(b"SQLite format 3") {
            return Err(ArchiveError::Unknown);
        }
        let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
        let note = |name: &str| {
            db.query_row("SELECT value FROM metadata WHERE name = ?1", [name], |r| r.get::<_, String>(0)).optional()
        };
        let deepest = match note("maxzoom")?.and_then(|z| z.trim().parse().ok()) {
            Some(z) => z,
            None => db.query_row("SELECT max(zoom_level) FROM tiles", [], |r| r.get::<_, Option<u8>>(0))?.unwrap_or(0),
        };
        let credit = plain_text(&note("attribution")?.unwrap_or_default());
        Ok(Archive { kind: Kind::Mb(Mutex::new(db)), deepest, credit })
    }

    pub fn tile(&self, tile: Tile) -> Result<Option<Vec<u8>>> {
        match &self.kind {
            Kind::Mb(db) => {
                let db = db.lock().unwrap_or_else(PoisonError::into_inner);
                // Rows count from the south.
                let row = (1u32 << tile.z) - 1 - tile.y;
                let mut query = db.prepare_cached(
                    "SELECT tile_data FROM tiles WHERE zoom_level = ?1 AND tile_column = ?2 AND tile_row = ?3",
                )?;
                Ok(query.query_row((tile.z, tile.x, row), |r| r.get(0)).optional()?)
            }
            Kind::Pm(file) => file.lock().unwrap_or_else(PoisonError::into_inner).tile(tile),
        }
    }
}

/// A credit without its links.
fn plain_text(html: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in html.chars() {
        match c {
            '<' => inside = true,
            '>' => inside = false,
            c if !inside => out.push(c),
            _ => {}
        }
    }
    out.replace("&copy;", "©").replace("&amp;", "&").trim().to_string()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Entry {
    id: u64,
    offset: u64,
    length: u64,
    /// 0 for the place of another list of entries.
    run: u64,
}

struct PmTiles {
    file: File,
    root: Vec<Entry>,
    leaves_at: u64,
    data_at: u64,
    packed: bool,
    deepest: u8,
    credit: String,
    leaves: HashMap<u64, Arc<Vec<Entry>>>,
}

fn number(data: &mut &[u8]) -> Option<u64> {
    let mut v = 0;
    for shift in (0..64).step_by(7) {
        let (&byte, rest) = data.split_first()?;
        *data = rest;
        v |= u64::from(byte & 0x7f) << shift;
        if byte < 0x80 {
            return Some(v);
        }
    }
    None
}

fn entries(mut data: &[u8]) -> Option<Vec<Entry>> {
    let data = &mut data;
    let count = usize::try_from(number(data)?).ok().filter(|c| *c <= data.len())?;
    let mut out = vec![Entry { id: 0, offset: 0, length: 0, run: 0 }; count];
    let mut id = 0u64;
    for e in &mut out {
        id = id.checked_add(number(data)?)?;
        e.id = id;
    }
    for e in &mut out {
        e.run = number(data)?;
    }
    for e in &mut out {
        e.length = number(data)?;
    }
    for i in 0..count {
        let v = number(data)?;
        out[i].offset = match v.checked_sub(1) {
            Some(v) => v,
            None => {
                let before = out.get(i.checked_sub(1)?)?;
                before.offset.checked_add(before.length)?
            }
        };
    }
    Some(out)
}

/// The number of a tile: all tiles of the lower zooms, then along a Hilbert curve.
fn tile_id(tile: Tile) -> u64 {
    let before = ((1u64 << (2 * u32::from(tile.z))) - 1) / 3;
    let (mut x, mut y, mut d) = (u64::from(tile.x), u64::from(tile.y), 0u64);
    let mut s = (1u64 << tile.z) / 2;
    while s > 0 {
        let (rx, ry) = (u64::from(x & s > 0), u64::from(y & s > 0));
        d += s * s * ((3 * rx) ^ ry);
        if ry == 0 {
            if rx == 1 {
                (x, y) = ((s - 1).wrapping_sub(x), (s - 1).wrapping_sub(y));
            }
            (x, y) = (y, x);
        }
        s /= 2;
    }
    before + d
}

impl PmTiles {
    fn open(mut file: File) -> Result<PmTiles> {
        let mut head = [0; 127];
        file.read_exact(&mut head).map_err(|_| ArchiveError::Unknown)?;
        let at = |i: usize| head[i..i + 8].iter().rev().fold(0u64, |v, b| v << 8 | u64::from(*b));
        // 1 is plain and 2 is gzip.
        if !matches!(head[97], 0..=2) || !matches!(head[98], 0..=2) {
            return Err(ArchiveError::Packing);
        }
        let mut out = PmTiles {
            file,
            root: vec![],
            leaves_at: at(40),
            data_at: at(56),
            packed: head[97] == 2,
            deepest: head[101].min(crate::tile::MAX_ZOOM),
            credit: String::new(),
            leaves: HashMap::new(),
        };
        let root = out.bytes(at(8), at(16), out.packed)?;
        out.root = entries(&root).ok_or(ArchiveError::Unknown)?;
        let about = out.bytes(at(24), at(32), out.packed).unwrap_or_default();
        if let Ok(about) = serde_json::from_slice::<serde_json::Value>(&about) {
            out.credit = plain_text(about["attribution"].as_str().unwrap_or(""));
        }
        Ok(out)
    }

    fn bytes(&mut self, from: u64, length: u64, packed: bool) -> Result<Vec<u8>> {
        if length > 64 << 20 {
            return Err(ArchiveError::Unknown);
        }
        self.file.seek(SeekFrom::Start(from))?;
        let mut data = vec![0; length as usize];
        self.file.read_exact(&mut data)?;
        if packed {
            plain(&data).map(|d| d.into_owned()).map_err(|_| ArchiveError::Unknown)
        } else {
            Ok(data)
        }
    }

    fn tile(&mut self, tile: Tile) -> Result<Option<Vec<u8>>> {
        let id = tile_id(tile);
        let mut list = None;
        // The format allows three steps from the root.
        for _ in 0..4 {
            let found = {
                let all: &[Entry] = list.as_ref().map_or(&self.root, |l: &Arc<Vec<Entry>>| l);
                all.partition_point(|e| e.id <= id).checked_sub(1).map(|i| all[i])
            };
            match found {
                Some(e) if e.run == 0 => {
                    let leaf = match self.leaves.get(&e.offset) {
                        Some(leaf) => leaf.clone(),
                        None => {
                            let data = self.bytes(self.leaves_at.saturating_add(e.offset), e.length, self.packed)?;
                            let leaf = Arc::new(entries(&data).ok_or(ArchiveError::Unknown)?);
                            if self.leaves.len() >= 64 {
                                self.leaves.clear();
                            }
                            self.leaves.insert(e.offset, leaf.clone());
                            leaf
                        }
                    };
                    list = Some(leaf);
                }
                Some(e) if id < e.id.saturating_add(e.run) => {
                    return self.bytes(self.data_at.saturating_add(e.offset), e.length, false).map(Some);
                }
                _ => return Ok(None),
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mvt::tests::gzip;

    fn file(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("paceborne-map-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join(name)
    }

    fn put(out: &mut Vec<u8>, mut v: u64) {
        while v >= 0x80 {
            out.push(v as u8 | 0x80);
            v >>= 7;
        }
        out.push(v as u8);
    }

    fn list(entries: &[Entry]) -> Vec<u8> {
        let mut out = Vec::new();
        put(&mut out, entries.len() as u64);
        let mut last = 0;
        for e in entries {
            put(&mut out, e.id - last);
            last = e.id;
        }
        entries.iter().for_each(|e| put(&mut out, e.run));
        entries.iter().for_each(|e| put(&mut out, e.length));
        entries.iter().for_each(|e| put(&mut out, e.offset + 1));
        gzip(&out)
    }

    #[test]
    fn numbers_follow_the_curve() {
        // From the examples of the specification.
        for (z, x, y, id) in [
            (0, 0, 0, 0),
            (1, 0, 0, 1),
            (1, 0, 1, 2),
            (1, 1, 1, 3),
            (1, 1, 0, 4),
            (2, 0, 0, 5),
            (12, 3423, 1763, 19_078_479),
        ] {
            assert_eq!(tile_id(Tile { z, x, y }), id, "{z}/{x}/{y}");
        }
    }

    #[test]
    fn reads_pmtiles() {
        let t = |x, y| Tile { z: 12, x, y };
        let (a, b) = (tile_id(t(100, 200)), tile_id(t(3000, 2000)));
        assert!(a < b);
        let leaf = list(&[Entry { id: b, offset: 5, length: 4, run: 2 }]);
        let root = list(&[
            Entry { id: a, offset: 0, length: 5, run: 1 },
            Entry { id: a + 10, offset: 0, length: leaf.len() as u64, run: 0 },
        ]);
        let about = gzip(br#"{"attribution":"<a href='x'>&copy; OpenStreetMap</a>"}"#);
        let mut data = b"PMTiles\x03".to_vec();
        let mut at = 127u64;
        for part in [root.len(), about.len(), leaf.len(), 9] {
            data.extend(at.to_le_bytes());
            data.extend((part as u64).to_le_bytes());
            at += part as u64;
        }
        data.resize(97, 0);
        data.extend([2, 1, 1, 0, 12]);
        data.resize(127, 0);
        data.extend(root.iter().chain(&about).chain(&leaf).chain(b"firstlast"));
        let path = file("a.pmtiles");
        std::fs::write(&path, &data).unwrap();
        let m = Archive::open(&path).unwrap();
        assert_eq!((m.deepest, m.credit.as_str()), (12, "© OpenStreetMap"));
        assert_eq!(m.tile(t(100, 200)).unwrap().as_deref(), Some(&b"first"[..]));
        assert_eq!(m.tile(t(3000, 2000)).unwrap().as_deref(), Some(&b"last"[..]));
        assert_eq!(m.tile(t(0, 0)).unwrap(), None);
        // A file that was cut off says so and does no harm.
        std::fs::write(&path, &data[..140]).unwrap();
        assert!(Archive::open(&path).is_err());
    }

    #[test]
    fn reads_mbtiles() {
        let path = file("b.mbtiles");
        let _ = std::fs::remove_file(&path);
        let db = Connection::open(&path).unwrap();
        db.execute_batch(
            "CREATE TABLE metadata (name TEXT, value TEXT);
             CREATE TABLE tiles (zoom_level INTEGER, tile_column INTEGER, tile_row INTEGER, tile_data BLOB);
             INSERT INTO metadata VALUES ('attribution', '© Town');
             INSERT INTO tiles VALUES (3, 2, 6, x'0102');",
        )
        .unwrap();
        drop(db);
        let m = Archive::open(&path).unwrap();
        assert_eq!((m.deepest, m.credit.as_str()), (3, "© Town"));
        assert_eq!(m.tile(Tile { z: 3, x: 2, y: 1 }).unwrap(), Some(vec![1, 2]));
        assert_eq!(m.tile(Tile { z: 3, x: 2, y: 2 }).unwrap(), None);
        std::fs::write(&path, b"something else entirely").unwrap();
        assert!(matches!(Archive::open(&path), Err(ArchiveError::Unknown)));
    }
}
