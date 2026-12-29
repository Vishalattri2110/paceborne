// SPDX-License-Identifier: Apache-2.0
//! Reports to the owner of the server, and the files of my other devices.

use crate::*;
use paceborne_social::*;

impl Ask<'_> {
    fn owner(&self) -> Res<i64> {
        let me = self.me()?;
        if self.is_owner() {
            Ok(me)
        } else {
            no(Why::NotAllowed, "This is for the owner of the server.")
        }
    }

    /// What a report is about, in a line.
    fn about(&self, about: About, target: &str) -> Res<String> {
        let sql = match about {
            About::Item => "SELECT p.name || ': ' || CASE WHEN i.activity IS NULL THEN i.text ELSE json_extract(i.activity,'$.name') || ' ' || json_extract(i.activity,'$.note') END FROM items i JOIN people p ON p.id=i.person WHERE i.id=?",
            About::Comment => "SELECT p.name || ': ' || c.text FROM comments c JOIN people p ON p.id=c.person WHERE c.id=?",
            About::Person => "SELECT name || ': ' || shown || ' ' || text FROM people WHERE name=?",
            About::Club => "SELECT name || ': ' || text FROM clubs WHERE id=?",
            About::Segment => "SELECT name FROM segments WHERE id=?",
        };
        self.one(sql, [target])
    }
}

impl Do for Tell {
    fn run(self, ask: &Ask) -> Res<()> {
        let me = ask.me()?;
        match self.about {
            About::Item => {
                ask.owner_of(&self.target)?;
            }
            About::Comment => {
                let item: String = ask.one("SELECT item FROM comments WHERE id=?", [&self.target])?;
                ask.owner_of(&item)?;
            }
            _ => {
                ask.about(self.about, &self.target)?;
            }
        }
        if ask.one::<u32>("SELECT COUNT(*) FROM reports WHERE person=? AND at>?", params![me, ask.now - 86_400_000])?
            >= 30
        {
            return no(Why::TooMany, "These are many reports for one day. Please write to the owner of the server.");
        }
        ask.put(
            "INSERT INTO reports(id, person, about, target, text, at) VALUES(?,?,?,?,?,?)",
            params![new_id(), me, word(&self.about), self.target, text(&self.text, LONG)?, ask.now],
        )
        .map(|_| ())
    }
}

impl Do for Reports {
    fn run(self, ask: &Ask) -> Res<Vec<Report>> {
        ask.owner()?;
        let rows = ask.all(
            "SELECT id, person, about, target, text, at FROM reports WHERE done=0 ORDER BY at, id LIMIT 200",
            [],
            |r| {
                let report = Report {
                    id: r.get(0)?,
                    about: unword(&r.get::<_, String>(2)?),
                    target: r.get(3)?,
                    text: r.get(4)?,
                    at_ms: r.get(5)?,
                    ..Report::default()
                };
                Ok((r.get::<_, i64>(1)?, report))
            },
        )?;
        rows.into_iter()
            .map(|(by, r)| {
                let shown = ask.about(r.about, &r.target).unwrap_or_else(|_| "Gone already.".into());
                Ok(Report { by: ask.person(by)?, shown, ..r })
            })
            .collect()
    }
}

impl Do for Decide {
    fn run(self, ask: &Ask) -> Res<()> {
        ask.owner()?;
        let (about, target): (String, String) = ask
            .db
            .query_row("SELECT about, target FROM reports WHERE id=?", [&self.id], |r| Ok((r.get(0)?, r.get(1)?)))
            .fine()?;
        if self.away {
            match unword::<About>(&about) {
                About::Item => ask.put("UPDATE items SET hidden=1 WHERE id=?", [&target])?,
                About::Comment => ask.put("UPDATE comments SET hidden=1 WHERE id=?", [&target])?,
                About::Club => ask.put("DELETE FROM clubs WHERE id=?", [&target])?,
                About::Segment => ask.put("DELETE FROM segments WHERE id=?", [&target])?,
                About::Person => {
                    if ask.put("UPDATE people SET closed=1 WHERE name=? AND owner=0", [&target])? == 0 {
                        return no(Why::NotAllowed, "The owner of the server cannot be closed out.");
                    }
                    ask.put(
                        "UPDATE lives SET ended=1, spots='[]' WHERE person=(SELECT id FROM people WHERE name=?)",
                        [&target],
                    )?;
                    ask.put("DELETE FROM devices WHERE person=(SELECT id FROM people WHERE name=?)", [&target])?
                }
            };
        }
        // The same thing is not asked twice.
        ask.put("UPDATE reports SET done=1 WHERE about=? AND target=?", [&about, &target]).map(|_| ())
    }
}

impl Do for Files {
    fn run(self, ask: &Ask) -> Res<Vec<File>> {
        ask.all("SELECT name, at, length(data) FROM files WHERE person=? ORDER BY name", [ask.me()?], |r| {
            Ok(File { name: r.get(0)?, at_ms: r.get(1)?, size: r.get(2)? })
        })
    }
}

impl Do for PutFile {
    fn run(self, ask: &Ask) -> Res<()> {
        let me = ask.me()?;
        let name = needed(&self.name, SHORT)?;
        let used: u64 =
            ask.one("SELECT COALESCE(SUM(length(data)),0) FROM files WHERE person=? AND name!=?", params![me, name])?;
        if used + self.data.len() as u64 > ask.conf.room {
            return no(Why::TooMany, &format!("There is room for {} MB on this server.", ask.conf.room >> 20));
        }
        ask.put(
            "INSERT INTO files(person, name, at, data) VALUES(?,?,?,?) ON CONFLICT DO UPDATE SET at=excluded.at, data=excluded.data",
            params![me, name, ask.now, self.data],
        )
        .map(|_| ())
    }
}

impl Do for GetFile {
    fn run(self, ask: &Ask) -> Res<String> {
        ask.one("SELECT data FROM files WHERE person=? AND name=?", params![ask.me()?, self.name])
    }
}

impl Do for DropFile {
    fn run(self, ask: &Ask) -> Res<()> {
        ask.put("DELETE FROM files WHERE person=? AND name=?", params![ask.me()?, self.name]).map(|_| ())
    }
}
