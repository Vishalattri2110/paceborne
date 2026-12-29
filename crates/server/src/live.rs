// SPDX-License-Identifier: Apache-2.0
//! The position of somebody who is out, for those they chose.

use crate::*;
use paceborne_core::geo::Pos;
use paceborne_social::*;

const HOUR: i64 = 3_600_000;
/// More places than this are thinned out.
const KEPT: usize = 2000;

impl Ask<'_> {
    /// A live position. After its end nothing is left of the way.
    pub fn live(&self, token: &str) -> Res<Live> {
        let (person, mut live) = self
            .db
            .prepare_cached("SELECT person, title, started, until, heard, ended, spots FROM lives WHERE token=?")
            .and_then(|mut q| {
                q.query_row([token], |r| {
                    let live = Live {
                        token: token.into(),
                        title: r.get(1)?,
                        started_ms: r.get(2)?,
                        until_ms: r.get(3)?,
                        heard_ms: r.get(4)?,
                        ended: r.get(5)?,
                        spots: unjson(&r.get::<_, String>(6)?),
                        ..Live::default()
                    };
                    Ok((r.get::<_, i64>(0)?, live))
                })
            })
            .fine()?;
        live.person = self.person(person)?;
        if live.ended || live.until_ms < self.now {
            live.ended = true;
            live.spots.clear();
        }
        Ok(live)
    }

    fn my_live(&self, token: &str) -> Res<Live> {
        let me = self.me()?;
        if !self.has("SELECT 1 FROM lives WHERE token=? AND person=?", params![token, me])? {
            return no(Why::NotFound, "This live position is over.");
        }
        self.live(token)
    }
}

impl Do for StartLive {
    fn run(self, ask: &Ask) -> Res<Live> {
        let me = ask.me()?;
        // One at a time: a forgotten one does not go on in the dark.
        ask.put("UPDATE lives SET ended=1, spots='[]' WHERE person=?", [me])?;
        let token = hex(&random::<16>());
        let until = ask.now + i64::from(self.hours.clamp(1, 24)) * HOUR;
        ask.put(
            "INSERT INTO lives(token, person, title, started, until, heard, followers) VALUES(?,?,?,?,?,?,?)",
            params![token, me, text(&self.title, SHORT)?, ask.now, until, ask.now, self.followers],
        )?;
        ask.live(&token)
    }
}

impl Do for SendLive {
    fn run(self, ask: &Ask) -> Res<()> {
        let live = ask.my_live(&self.token)?;
        if live.ended {
            return no(Why::NotFound, "This live position is over.");
        }
        if self.spots.len() > KEPT
            || self
                .spots
                .iter()
                .any(|s| !Pos { lat: s.lat, lon: s.lon }.is_valid() || !s.t.is_finite() || !s.d.is_finite())
        {
            return no(Why::Wrong, "These places cannot be right.");
        }
        let mut spots = live.spots;
        spots.extend(self.spots);
        // What was sent late still comes in order.
        spots.sort_by(|a, b| a.t.total_cmp(&b.t));
        spots.dedup_by(|a, b| a.t == b.t);
        while spots.len() > KEPT {
            let last = spots.len() - 1;
            let mut i = 0;
            spots.retain(|_| {
                i += 1;
                (i - 1) % 2 == 0 || i - 1 == last
            });
        }
        ask.put("UPDATE lives SET spots=?, heard=? WHERE token=?", params![json(&spots), ask.now, self.token])
            .map(|_| ())
    }
}

impl Do for EndLive {
    fn run(self, ask: &Ask) -> Res<()> {
        ask.put(
            "UPDATE lives SET ended=1, spots='[]', heard=? WHERE token=? AND person=?",
            params![ask.now, self.token, ask.me()?],
        )
        .map(|_| ())
    }
}

impl Do for Lives {
    fn run(self, ask: &Ask) -> Res<Vec<Live>> {
        let me = ask.me()?;
        let rows = ask.all(
            "SELECT l.token, l.person FROM lives l WHERE l.ended=0 AND l.until>?2 AND (l.person=?1 OR (l.followers=1
             AND EXISTS(SELECT 1 FROM follows f WHERE f.who=?1 AND f.whom=l.person AND f.ok=1))) ORDER BY l.started DESC LIMIT 200",
            [me, ask.now],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
        )?;
        let mut lives = Vec::new();
        for (token, person) in rows {
            if !ask.blocked(me, person)? {
                let mut live = ask.live(&token)?;
                if person != me {
                    // The link is not theirs to give away.
                    live.token.clear();
                }
                lives.push(live);
            }
        }
        Ok(lives)
    }
}
