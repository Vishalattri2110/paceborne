// SPDX-License-Identifier: Apache-2.0
//! A folder that is looked through for new files, such as the one that a watch copies its files into.

use crate::{
    take::{take, Report},
    Error, Result,
};
use paceborne_formats::export::Zone;
use paceborne_store::Store;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::BufReader,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

/// Where the store keeps it.
pub const KEY: &str = "watched-folder";
const ENDINGS: [&str; 5] = ["fit", "gpx", "tcx", "gz", "zip"];
/// A file that changed less long ago may still be written.
const SETTLED_S: u64 = 5;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Folder {
    pub path: PathBuf,
    /// The size and the time of change of each file that was read.
    seen: BTreeMap<String, (u64, u64)>,
}

impl Folder {
    pub fn new(path: PathBuf) -> Folder {
        Folder { path, seen: BTreeMap::new() }
    }

    /// Files that were not read yet, or have changed since.
    fn fresh(&self, now_s: u64) -> Result<Vec<(String, (u64, u64))>> {
        let mut found = Vec::new();
        for entry in fs::read_dir(&self.path)?.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let ending = Path::new(&name).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            if name.starts_with('.') || !ENDINGS.contains(&ending.as_str()) {
                continue;
            }
            // Follows links.
            let Ok(about) = fs::metadata(entry.path()) else { continue };
            let changed =
                about.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
            let mark = (about.len(), changed);
            // A clock that was set back must not hide a file for ever.
            let settled = changed > now_s || now_s - changed >= SETTLED_S;
            if about.is_file() && settled && self.seen.get(&name) != Some(&mark) {
                found.push((name, mark));
            }
        }
        found.sort();
        Ok(found)
    }

    /// Reads what is new. Nothing when there was no new file.
    pub fn look(&mut self, store: &mut Store, zone: &Zone) -> Result<Option<Report>> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let fresh = self.fresh(now)?;
        if fresh.is_empty() {
            return Ok(None);
        }
        let mut sum = Report::default();
        for (name, mark) in fresh {
            let got = File::open(self.path.join(&name))
                .map_err(Error::from)
                .and_then(|f| take(store, &name, BufReader::new(f), zone, &mut |_| true));
            match got {
                Ok(r) => sum.add(r),
                // Not the fault of the file: it is tried again.
                Err(e @ Error::Store(_)) => return Err(e),
                Err(e) => sum.problems.push(format!("{name}: {e}")),
            }
            self.seen.insert(name, mark);
        }
        // Another folder may have been chosen in the meantime.
        if store.get::<Option<Folder>>(KEY)?.is_some_and(|f| f.path == self.path) {
            store.put(KEY, &Some(&*self))?;
        }
        Ok(Some(sum))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUN: &str = r#"<?xml version="1.0"?><gpx version="1.1" creator="made up" xmlns="http://www.topografix.com/GPX/1/1"><trk><type>running</type><trkseg>
<trkpt lat="10.0000" lon="20.0000"><time>2026-05-01T06:00:00Z</time></trkpt>
<trkpt lat="10.0010" lon="20.0000"><time>2026-05-01T06:00:40Z</time></trkpt>
<trkpt lat="10.0020" lon="20.0000"><time>2026-05-01T06:01:20Z</time></trkpt>
<trkpt lat="10.0030" lon="20.0000"><time>2026-05-01T06:02:00Z</time></trkpt>
</trkseg></trk></gpx>"#;

    #[test]
    fn each_file_is_read_once() {
        let dir = std::env::temp_dir().join(format!("paceborne-watch-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let old = SystemTime::now() - std::time::Duration::from_secs(60);
        let write = |name: &str, text: &str| {
            let file = File::create(dir.join(name)).unwrap();
            fs::write(dir.join(name), text).unwrap();
            file.set_modified(old).unwrap();
        };
        write("run.gpx", RUN);
        write("notes.txt", "nothing");
        write("broken.fit", "nothing");
        let mut store = Store::in_memory().unwrap();
        let mut folder = Folder::new(dir.clone());
        store.put(KEY, &Some(&folder)).unwrap();
        let report = folder.look(&mut store, &|_| 0).unwrap().unwrap();
        assert_eq!((report.activities, report.problems.len()), (1, 1));
        assert_eq!(folder.look(&mut store, &|_| 0).unwrap(), None);
        // The app was started again.
        let mut folder = store.get::<Option<Folder>>(KEY).unwrap().unwrap();
        assert_eq!(folder.look(&mut store, &|_| 0).unwrap(), None);
        write("run.gpx", &RUN.replace("made up", "made up again"));
        assert!(folder.look(&mut store, &|_| 0).unwrap().is_some());
        // Just written: not before it has settled.
        fs::write(dir.join("new.gpx"), RUN).unwrap();
        assert_eq!(folder.look(&mut store, &|_| 0).unwrap(), None);
        fs::remove_dir_all(&dir).unwrap();
        assert!(folder.look(&mut store, &|_| 0).is_err());
    }
}
