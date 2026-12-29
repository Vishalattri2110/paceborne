// SPDX-License-Identifier: Apache-2.0
//! Clubs and events.

use crate::*;
use paceborne_core::geo::Pos;
use paceborne_social::*;

const DAY: i64 = 86_400_000;
/// Metres around a place for "near you".
const NEAR: f64 = 50_000.0;

impl Ask<'_> {
    pub fn club(&self, id: &str) -> Res<Club> {
        let mut club = self
            .db
            .prepare_cached(
                "SELECT name, text, open, (SELECT COUNT(*) FROM club_people c WHERE c.club=clubs.id AND c.role!='asks') FROM clubs WHERE id=?",
            )
            .and_then(|mut q| {
                q.query_row([id], |r| {
                    Ok(Club { id: id.into(), name: r.get(0)?, text: r.get(1)?, open: r.get(2)?, people: r.get(3)?, role: None })
                })
            })
            .fine()?;
        club.role = self.role(id)?;
        Ok(club)
    }

    /// The oldest helper or member runs the club when its owner goes. Without anybody it ends.
    pub fn hand_over(&self, club: &str, from: i64) -> Res<()> {
        self.put("DELETE FROM club_people WHERE club=? AND person=?", params![club, from])?;
        if self.has("SELECT 1 FROM club_people WHERE club=? AND role='owner'", [club])? {
            return Ok(());
        }
        let next: Option<i64> = self
            .db
            .query_row(
                "SELECT person FROM club_people WHERE club=? AND role!='asks' ORDER BY role='helper' DESC, person LIMIT 1",
                [club],
                |r| r.get(0),
            )
            .optional()
            .fine()?;
        match next {
            Some(next) => {
                self.put("UPDATE club_people SET role='owner' WHERE club=? AND person=?", params![club, next])
            }
            None => self.put("DELETE FROM clubs WHERE id=?", [club]),
        }
        .map(|_| ())
    }

    /// An event as I may see it, with the next time it takes place.
    pub fn event(&self, id: &str) -> Res<Event> {
        let (person, club, at, every, seen, body) = self
            .db
            .prepare_cached("SELECT person, club, at, every_days, seen, body FROM events WHERE id=?")
            .and_then(|mut q| {
                q.query_row([id], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, Option<u16>>(3)?,
                        unword::<Seen>(&r.get::<_, String>(4)?),
                        r.get::<_, String>(5)?,
                    ))
                })
            })
            .fine()?;
        if !self.may_see(person, seen, club.as_deref())? {
            return no(Why::NotFound, "This is not there, or not for you.");
        }
        let mut event: Event = unjson(&body);
        event.at_ms = next(at, every, event.minutes, self.now);
        let going = self.all(
            "SELECT person, team FROM comers WHERE event=? AND at=? ORDER BY person LIMIT 500",
            params![id, event.at_ms],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, u8>(1)?)),
        )?;
        event.id = id.into();
        event.me = going.iter().find(|g| Some(g.0) == self.who).map(|g| g.1);
        event.came = self.people(self.came(&event, every)?)?;
        event.going = self.people(going.into_iter().map(|g| g.0).collect())?;
        event.by = self.person(person)?;
        event.club = club.map(|c| self.club(&c)).transpose()?;
        (event.every_days, event.seen) = (every, seen);
        Ok(event)
    }

    /// Who said yes and shared an outing that began near the place at the time: of this one, or of
    /// the one before when this one is still to come.
    fn came(&self, event: &Event, every: Option<u16>) -> Res<Vec<i64>> {
        let Some(place) = event.pos else { return Ok(Vec::new()) };
        let at = match every {
            Some(days) if event.at_ms > self.now => event.at_ms - i64::from(days) * DAY,
            _ => event.at_ms,
        };
        let sql = format!(
            "SELECT i.person, i.line FROM items i JOIN comers c ON c.event=?2 AND c.at=?3 AND c.person=i.person
             WHERE i.start BETWEEN ?3-3600000 AND ?3+3600000*2 AND {VISIBLE}"
        );
        let rows = self.all(&sql, params![self.who.unwrap_or(-1), event.id, at], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })?;
        let mut came: Vec<i64> = rows
            .into_iter()
            .filter(|(_, line)| unjson::<Vec<Pos>>(line).iter().any(|p| p.distance(place) < 500.0))
            .map(|(person, _)| person)
            .collect();
        came.dedup();
        Ok(came)
    }

    fn my_event(&self, id: &str) -> Res<()> {
        let (person, club): (i64, Option<String>) = self
            .db
            .query_row("SELECT person, club FROM events WHERE id=?", [id], |r| Ok((r.get(0)?, r.get(1)?)))
            .fine()?;
        if person == self.me()? {
            return Ok(());
        }
        match club {
            Some(club) => self.leads(&club),
            None => no(Why::NotAllowed, "This is not yours."),
        }
    }
}

/// The next time that is not over yet. One that does not repeat keeps its time.
fn next(at: i64, every: Option<u16>, minutes: u32, now: i64) -> i64 {
    let over = at + i64::from(minutes.max(60)) * 60_000;
    match every.filter(|d| *d > 0) {
        Some(days) if over < now => {
            let step = i64::from(days) * DAY;
            at + ((now - over) / step + 1) * step
        }
        _ => at,
    }
}

impl Do for Clubs {
    fn run(self, ask: &Ask) -> Res<Vec<Club>> {
        let ids = ask.all(
            "SELECT id FROM clubs WHERE ?2 OR EXISTS(SELECT 1 FROM club_people c WHERE c.club=clubs.id AND c.person=?1) ORDER BY name LIMIT 500",
            params![ask.me()?, self.all],
            |r| r.get::<_, String>(0),
        )?;
        ids.iter().map(|id| ask.club(id)).collect()
    }
}

impl Do for SetClub {
    fn run(self, ask: &Ask) -> Res<Club> {
        let me = ask.me()?;
        let (name, words) = (needed(&self.name, SHORT)?, text(&self.text, LONG)?);
        let id = match self.id {
            Some(id) => {
                ask.leads(&id)?;
                ask.put("UPDATE clubs SET name=?2, text=?3, open=?4 WHERE id=?1", params![id, name, words, self.open])?;
                id
            }
            None => {
                let id = new_id();
                ask.put(
                    "INSERT INTO clubs(id, name, text, open, made) VALUES(?,?,?,?,?)",
                    params![id, name, words, self.open, ask.now],
                )?;
                ask.put("INSERT INTO club_people(club, person, role) VALUES(?,?,'owner')", params![id, me])?;
                id
            }
        };
        ask.club(&id)
    }
}

impl Do for GetClub {
    fn run(self, ask: &Ask) -> Res<ClubPage> {
        let me = ask.me()?;
        let club = ask.club(&self.id)?;
        if club.role.is_none_or(|r| r == Role::Asks) {
            // Strangers see that it is there and how many are in it.
            return Ok(ClubPage { club, ..ClubPage::default() });
        }
        let leads = club.role >= Some(Role::Helper);
        let people = ask.all(
            "SELECT person, role FROM club_people WHERE club=? AND (role!='asks' OR ?) ORDER BY role='asks' DESC, role='owner' DESC, role='helper' DESC, person LIMIT 1000",
            params![self.id, leads],
            |r| Ok((r.get::<_, i64>(0)?, unword::<Role>(&r.get::<_, String>(1)?))),
        )?;
        let events = ask.all("SELECT id FROM events WHERE club=?", [&self.id], |r| r.get::<_, String>(0))?;
        let mut events: Vec<Event> = events.iter().map(|id| ask.event(id)).collect::<Res<_>>()?;
        events.retain(|e| e.at_ms > ask.now - DAY);
        events.sort_by_key(|e| e.at_ms);
        let sql = format!(
            "SELECT i.person, SUM(i.meters), MAX(i.start) FROM items i JOIN club_people m ON m.club=?2 AND m.person=i.person AND m.role!='asks'
             WHERE i.start>=?3 AND i.meters>0 AND {VISIBLE} GROUP BY i.person ORDER BY 2 DESC LIMIT 100"
        );
        let board = ask.places(&sql, params![me, self.id, ask.now - 7 * DAY])?;
        Ok(ClubPage {
            club,
            people: people.into_iter().map(|(p, r)| Ok((ask.person(p)?, r))).collect::<Res<_>>()?,
            board,
            events,
            items: Feed { before_ms: None, club: Some(self.id) }.run(ask)?,
        })
    }
}

impl Do for JoinClub {
    fn run(self, ask: &Ask) -> Res<Option<Role>> {
        let me = ask.me()?;
        let club = ask.club(&self.id)?;
        if !self.on {
            ask.put("UPDATE items SET club=NULL WHERE club=? AND person=?", params![self.id, me])?;
            ask.hand_over(&self.id, me)?;
            return Ok(None);
        }
        let role = if club.open { Role::Member } else { Role::Asks };
        ask.put(
            "INSERT OR IGNORE INTO club_people(club, person, role) VALUES(?,?,?)",
            params![self.id, me, word(&role)],
        )?;
        ask.role(&self.id)
    }
}

impl Do for SetRole {
    fn run(self, ask: &Ask) -> Res<()> {
        let mine = ask.member(&self.id)?;
        ask.leads(&self.id)?;
        let whom = ask.id_of(&self.name)?;
        let theirs: String =
            ask.one("SELECT role FROM club_people WHERE club=? AND person=?", params![self.id, whom])?;
        let theirs: Role = unword(&theirs);
        // Helpers let people in and out. Only the owner makes helpers, or gives the club away.
        let ok = whom != ask.me()?
            && theirs < mine
            && match self.role {
                None | Some(Role::Member) => true,
                Some(Role::Helper | Role::Owner) => mine == Role::Owner,
                Some(Role::Asks) => false,
            };
        if !ok {
            return no(Why::NotAllowed, "Only the owner of the club can do this.");
        }
        match self.role {
            None => ask.put("DELETE FROM club_people WHERE club=? AND person=?", params![self.id, whom])?,
            Some(role) => {
                if role == Role::Owner {
                    ask.put("UPDATE club_people SET role='helper' WHERE club=? AND role='owner'", [&self.id])?;
                }
                ask.put("UPDATE club_people SET role=? WHERE club=? AND person=?", params![word(&role), self.id, whom])?
            }
        };
        Ok(())
    }
}

impl Do for EndClub {
    fn run(self, ask: &Ask) -> Res<()> {
        if ask.member(&self.id)? != Role::Owner {
            return no(Why::NotAllowed, "Only the owner of the club can do this.");
        }
        ask.put("DELETE FROM clubs WHERE id=?", [&self.id]).map(|_| ())
    }
}

impl Do for Events {
    fn run(self, ask: &Ask) -> Res<Vec<Event>> {
        ask.me()?;
        let ids = ask.all("SELECT id FROM events WHERE every_days IS NOT NULL OR at>?", [ask.now - DAY], |r| {
            r.get::<_, String>(0)
        })?;
        let mut events = Vec::new();
        for id in ids {
            match ask.event(&id) {
                Ok(e) => events.push(e),
                Err(e) if e.why == Why::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        if let Some(near) = self.near {
            events.retain(|e| e.pos.is_some_and(|p| p.distance(near) < NEAR));
        }
        events.sort_by_key(|e| e.at_ms);
        events.truncate(200);
        Ok(events)
    }
}

impl Do for SetEvent {
    fn run(self, ask: &Ask) -> Res<Event> {
        let me = ask.me()?;
        let e = self.event;
        if let Some(club) = &self.club {
            ask.leads(club)?;
        }
        if e.pos.is_some_and(|p| !p.is_valid())
            || e.way.len() > 5000
            || e.way.iter().any(|p| !p.is_valid())
            || e.groups.len() > 20
        {
            return no(Why::Wrong, "The place or the way is not right.");
        }
        if e.at_ms < ask.now - 365 * DAY || e.at_ms > ask.now + 3 * 365 * DAY || e.every_days == Some(0) {
            return no(Why::Wrong, "The time is not right.");
        }
        let body = Event {
            title: needed(&e.title, SHORT)?,
            text: text(&e.text, LONG)?,
            place: text(&e.place, SHORT)?,
            groups: e.groups.iter().map(|g| needed(g, SHORT)).collect::<Res<_>>()?,
            minutes: e.minutes.clamp(1, 7 * 1440),
            offset_min: e.offset_min,
            pos: e.pos,
            way: e.way,
            sport: e.sport,
            meters: e.meters,
            places: e.places,
            ..Event::default()
        };
        let id = if e.id.is_empty() { new_id() } else { e.id };
        if ask.has("SELECT 1 FROM events WHERE id=?", [&id])? {
            ask.my_event(&id)?;
            ask.put(
                "UPDATE events SET at=?2, every_days=?3, seen=?4, lat=?5, lon=?6, body=?7 WHERE id=?1",
                params![
                    id,
                    e.at_ms,
                    e.every_days,
                    word(&e.seen),
                    e.pos.map(|p| p.lat),
                    e.pos.map(|p| p.lon),
                    json(&body)
                ],
            )?;
        } else {
            ask.put(
                "INSERT INTO events(id, person, club, at, every_days, seen, lat, lon, body) VALUES(?,?,?,?,?,?,?,?,?)",
                params![
                    id,
                    me,
                    self.club,
                    e.at_ms,
                    e.every_days,
                    word(&e.seen),
                    e.pos.map(|p| p.lat),
                    e.pos.map(|p| p.lon),
                    json(&body)
                ],
            )?;
        }
        ask.event(&id)
    }
}

impl Do for Come {
    fn run(self, ask: &Ask) -> Res<Event> {
        let me = ask.me()?;
        let event = ask.event(&self.id)?;
        match self.group {
            None => {
                ask.put("DELETE FROM comers WHERE event=? AND at=? AND person=?", params![self.id, event.at_ms, me])?
            }
            Some(group) => {
                if event.me.is_none() && event.places.is_some_and(|n| event.going.len() >= n as usize) {
                    return no(Why::NotAllowed, "All places are taken.");
                }
                if usize::from(group) >= event.groups.len().max(1) {
                    return no(Why::Wrong, "There is no such group.");
                }
                ask.put(
                    "INSERT INTO comers(event, at, person, team) VALUES(?,?,?,?) ON CONFLICT DO UPDATE SET team=excluded.team",
                    params![self.id, event.at_ms, me, group],
                )?
            }
        };
        ask.event(&self.id)
    }
}

impl Do for EndEvent {
    fn run(self, ask: &Ask) -> Res<()> {
        ask.my_event(&self.id)?;
        ask.put("DELETE FROM events WHERE id=?", [&self.id]).map(|_| ())
    }
}
