// SPDX-License-Identifier: Apache-2.0
use crate::*;
use paceborne_social::*;

const FOUR_WEEKS: i64 = 28 * 86_400_000;

fn id(r: &rusqlite::Row) -> rusqlite::Result<i64> {
    r.get(0)
}

impl Do for Find {
    fn run(self, ask: &Ask) -> Res<Vec<Person>> {
        let me = ask.me()?;
        let text = self.text.trim().trim_start_matches('@').to_lowercase();
        if text.chars().count() < 2 {
            return Ok(Vec::new());
        }
        // The whole name finds everybody, a part of it only those who want to be found.
        let ids = ask.all(
            "SELECT id FROM people p WHERE closed=0 AND id!=?1
             AND (name=?2 OR (findable=1 AND (instr(name, ?2) OR instr(lower(shown), ?2))))
             AND NOT EXISTS(SELECT 1 FROM blocks b WHERE b.who=p.id AND b.whom=?1)
             ORDER BY name=?2 DESC, name LIMIT 30",
            params![me, text],
            id,
        )?;
        ask.people(ids)
    }
}

impl Do for GetProfile {
    fn run(self, ask: &Ask) -> Res<Profile> {
        let me = ask.me()?;
        let who = ask.id_of(&self.name)?;
        let sum = |since: i64| {
            let sql = format!(
                "SELECT COUNT(*), COALESCE(SUM(meters),0), COALESCE(SUM(moving),0), COALESCE(SUM(ascent),0)
                 FROM items i WHERE person=?2 AND activity IS NOT NULL AND start>=?3 AND {VISIBLE}"
            );
            ask.db
                .query_row(&sql, [me, who, since], |r| {
                    Ok(Sum { count: r.get(0)?, meters: r.get(1)?, moving_s: r.get(2)?, ascent: r.get(3)? })
                })
                .fine()
        };
        let sql = format!("SELECT id FROM items i WHERE person=?2 AND {VISIBLE} ORDER BY at DESC LIMIT 30");
        let items = ask.all(&sql, [me, who], |r| r.get::<_, String>(0))?;
        Ok(Profile {
            person: ask.person(who)?,
            followers: ask.one("SELECT COUNT(*) FROM follows WHERE whom=? AND ok=1", [who])?,
            following: ask.one("SELECT COUNT(*) FROM follows WHERE who=? AND ok=1", [who])?,
            weeks: sum(ask.now - FOUR_WEEKS)?,
            ever: sum(0)?,
            items: items.iter().map(|id| ask.item(id)).collect::<Res<_>>()?,
        })
    }
}

impl Do for SetFollow {
    fn run(self, ask: &Ask) -> Res<Follow> {
        let me = ask.me()?;
        let whom = ask.id_of(&self.name)?;
        if whom == me {
            return no(Why::Wrong, "This is you.");
        }
        if !self.on {
            ask.put("DELETE FROM follows WHERE who=? AND whom=?", [me, whom])?;
            return Ok(Follow::No);
        }
        if ask.blocked(me, whom)? {
            return no(Why::NotAllowed, "You have blocked this person.");
        }
        ask.put(
            "INSERT OR IGNORE INTO follows(who, whom, ok, at) SELECT ?1, id, NOT approves, ?3 FROM people WHERE id=?2",
            [me, whom, ask.now],
        )?;
        ask.follows(me, whom)
    }
}

impl Do for Asks {
    fn run(self, ask: &Ask) -> Res<Vec<Person>> {
        ask.people(ask.all("SELECT who FROM follows WHERE whom=? AND ok=0", [ask.me()?], id)?)
    }
}

impl Do for AnswerAsk {
    fn run(self, ask: &Ask) -> Res<()> {
        let sql = if self.yes {
            "UPDATE follows SET ok=1 WHERE who=? AND whom=? AND ok=0"
        } else {
            "DELETE FROM follows WHERE who=? AND whom=? AND ok=0"
        };
        ask.put(sql, [ask.id_of(&self.name)?, ask.me()?]).map(|_| ())
    }
}

impl Do for DropFollower {
    fn run(self, ask: &Ask) -> Res<()> {
        ask.put("DELETE FROM follows WHERE who=? AND whom=?", [ask.id_of(&self.name)?, ask.me()?]).map(|_| ())
    }
}

impl Do for Followers {
    fn run(self, ask: &Ask) -> Res<(Vec<Person>, Vec<Person>)> {
        let me = ask.me()?;
        Ok((
            ask.people(ask.all("SELECT who FROM follows WHERE whom=? AND ok=1", [me], id)?)?,
            ask.people(ask.all("SELECT whom FROM follows WHERE who=?", [me], id)?)?,
        ))
    }
}

impl Do for SetBlock {
    fn run(self, ask: &Ask) -> Res<()> {
        let me = ask.me()?;
        // Also somebody who has blocked me can be blocked.
        let whom: i64 = ask.one("SELECT id FROM people WHERE name=?", [&self.name])?;
        if whom == me {
            return no(Why::Wrong, "This is you.");
        }
        if !self.on {
            return ask.put("DELETE FROM blocks WHERE who=? AND whom=?", [me, whom]).map(|_| ());
        }
        ask.put("INSERT OR IGNORE INTO blocks(who, whom) VALUES(?,?)", [me, whom])?;
        ask.put("DELETE FROM follows WHERE (who=?1 AND whom=?2) OR (who=?2 AND whom=?1)", [me, whom])?;
        Ok(())
    }
}

impl Do for SetMute {
    fn run(self, ask: &Ask) -> Res<()> {
        let both = [ask.me()?, ask.id_of(&self.name)?];
        let sql = if self.on {
            "INSERT OR IGNORE INTO mutes(who, whom) VALUES(?,?)"
        } else {
            "DELETE FROM mutes WHERE who=? AND whom=?"
        };
        ask.put(sql, both).map(|_| ())
    }
}
