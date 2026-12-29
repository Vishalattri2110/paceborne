// SPDX-License-Identifier: Apache-2.0
//! A small server for a circle of friends or a club. One process, one file of data, no other service.

mod accounts;
mod boards;
mod clubs;
mod db;
pub mod http;
mod items;
mod live;
mod pages;
mod people;
mod safety;
mod segments;
#[cfg(test)]
mod tests;
mod threads;

use accounts::is_picture;
use paceborne_social::{Call, Follow, Person, Refused, Role, Seen, Why};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{de::DeserializeOwned, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    path::Path,
    sync::{Mutex, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};

pub type Res<T> = Result<T, Refused>;

#[derive(Clone, Debug)]
pub struct Conf {
    pub name: String,
    /// Strangers may make an account without an invitation.
    pub open: bool,
    /// Where people reach the server, for links.
    pub address: String,
    /// The first account needs it.
    pub code: String,
    /// Bytes of files that one person may keep.
    pub room: u64,
}

pub struct Server {
    db: Mutex<Connection>,
    pub conf: Conf,
    /// Wrong passwords by name: how many, and when the last one.
    tries: Mutex<HashMap<String, (u32, i64)>>,
    #[cfg(test)]
    pub clock: std::sync::atomic::AtomicI64,
}

/// One question while it is answered: everything in one transaction.
pub struct Ask<'a> {
    pub db: &'a Connection,
    pub conf: &'a Conf,
    pub now: i64,
    pub who: Option<i64>,
    /// The hash of the pass of this device.
    pub device: String,
    tries: &'a Mutex<HashMap<String, (u32, i64)>>,
}

/// How a call is answered.
pub trait Do: Call {
    fn run(self, ask: &Ask) -> Res<Self::Answer>;
}

pub fn no<T>(why: Why, text: &str) -> Res<T> {
    Err(Refused { why, text: text.into() })
}

/// Errors of the database, with their line in the log.
pub trait Fine<T> {
    fn fine(self) -> Res<T>;
}

impl<T> Fine<T> for rusqlite::Result<T> {
    fn fine(self) -> Res<T> {
        self.map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => {
                Refused { why: Why::NotFound, text: "This is not there, or not for you.".into() }
            }
            e => {
                eprintln!("database: {e}");
                Refused { why: Why::Broken, text: "The server has a problem. Its owner finds more in the log.".into() }
            }
        })
    }
}

pub fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    // Without chance there is no safe pass, so it is better to stop.
    #[allow(clippy::expect_used)]
    getrandom::fill(&mut bytes).expect("the system gives random numbers");
    bytes
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Ids sort in the order they were given, so that things of the same moment stay in order.
pub fn new_id() -> String {
    static LAST: Mutex<u64> = Mutex::new(0);
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_micros() as u64);
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    *last = now.max(*last + 1);
    format!("{:014x}{}", *last, hex(&random::<8>()))
}

pub fn hashed(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}

/// The word of a choice as it is in the tables.
pub fn word<T: Serialize>(value: &T) -> String {
    serde_json::to_value(value).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default()
}

pub fn unword<T: DeserializeOwned + Default>(text: &str) -> T {
    serde_json::from_value(text.into()).unwrap_or_default()
}

pub fn json<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

pub fn unjson<T: DeserializeOwned + Default>(text: &str) -> T {
    serde_json::from_str(text).unwrap_or_default()
}

/// Without spaces around it, and not longer than so many characters.
pub fn text(value: &str, most: usize) -> Res<String> {
    let value = value.trim();
    if value.chars().count() > most {
        return no(Why::Wrong, &format!("This is too long: at most {most} characters."));
    }
    Ok(value.chars().filter(|c| !c.is_control() || *c == '\n').collect())
}

pub fn needed(value: &str, most: usize) -> Res<String> {
    let value = text(value, most)?;
    if value.is_empty() {
        return no(Why::Wrong, "There is no text.");
    }
    Ok(value)
}

/// Whether `?1` may see an item `i`. A block counts in both directions and before all else.
pub const VISIBLE: &str = "(i.hidden=0
 AND NOT EXISTS(SELECT 1 FROM blocks b WHERE (b.who=i.person AND b.whom=?1) OR (b.who=?1 AND b.whom=i.person))
 AND NOT EXISTS(SELECT 1 FROM people z WHERE z.id=i.person AND z.closed=1)
 AND (i.person=?1 OR i.seen='all'
  OR (i.seen='followers' AND EXISTS(SELECT 1 FROM follows f WHERE f.who=?1 AND f.whom=i.person AND f.ok=1))
  OR EXISTS(SELECT 1 FROM club_people c WHERE c.club=i.club AND c.person=?1 AND c.role!='asks')))";

impl Server {
    pub fn open(path: &Path, conf: Conf) -> rusqlite::Result<Server> {
        let db = if path.as_os_str().is_empty() { Connection::open_in_memory()? } else { Connection::open(path)? };
        Server::with(db, conf)
    }

    pub fn with(mut db: Connection, conf: Conf) -> rusqlite::Result<Server> {
        db::prepare(&mut db)?;
        Ok(Server {
            db: Mutex::new(db),
            conf,
            tries: Mutex::default(),
            #[cfg(test)]
            clock: 0.into(),
        })
    }

    fn now(&self) -> i64 {
        #[cfg(test)]
        {
            let set = self.clock.load(std::sync::atomic::Ordering::Relaxed);
            if set != 0 {
                return set;
            }
        }
        SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
    }

    /// Answers one question. Nothing of it stays when it is refused.
    pub fn call<C: Do>(&self, token: Option<&str>, call: C) -> Res<C::Answer> {
        self.with_ask(token, |ask| call.run(ask))
    }

    pub fn with_ask<T>(&self, token: Option<&str>, work: impl FnOnce(&Ask) -> Res<T>) -> Res<T> {
        let mut db = self.db.lock().unwrap_or_else(PoisonError::into_inner);
        let now = self.now();
        let tx = db.transaction().fine()?;
        let device = token.map(hashed).unwrap_or_default();
        let who = tx
            .query_row(
                "SELECT d.person FROM devices d JOIN people p ON p.id=d.person WHERE d.hash=? AND p.closed=0",
                [&device],
                |r| r.get(0),
            )
            .optional()
            .fine()?;
        if who.is_some() {
            tx.execute("UPDATE devices SET used=?2 WHERE hash=?1 AND used<?2-60000", params![device, now]).fine()?;
        }
        let answer = work(&Ask { db: &tx, conf: &self.conf, now, who, device, tries: &self.tries })?;
        tx.commit().fine()?;
        Ok(answer)
    }

    /// Takes away what is no longer needed: ended live positions, old invitations and finished events.
    pub fn tidy(&self) -> Res<()> {
        self.with_ask(None, |ask| {
            let day = 86_400_000;
            ask.db
                .execute("DELETE FROM lives WHERE until<? OR (ended=1 AND heard<?)", [ask.now - day, ask.now - day])
                .fine()?;
            ask.db.execute("DELETE FROM invites WHERE made<?", [ask.now - 30 * day]).fine()?;
            ask.db.execute("DELETE FROM devices WHERE used<?", [ask.now - 400 * day]).fine()?;
            Ok(())
        })
    }
}

impl Ask<'_> {
    pub fn me(&self) -> Res<i64> {
        self.who.map_or_else(|| no(Why::SignIn, "Sign in first."), Ok)
    }

    pub fn is_owner(&self) -> bool {
        self.who.is_some_and(|me| self.has("SELECT 1 FROM people WHERE id=? AND owner=1", params![me]).unwrap_or(false))
    }

    pub fn has(&self, sql: &str, with: impl rusqlite::Params) -> Res<bool> {
        self.db.prepare_cached(sql).and_then(|mut q| q.exists(with)).fine()
    }

    pub fn one<T: rusqlite::types::FromSql>(&self, sql: &str, with: impl rusqlite::Params) -> Res<T> {
        self.db.prepare_cached(sql).and_then(|mut q| q.query_row(with, |r| r.get(0))).fine()
    }

    pub fn all<T>(
        &self,
        sql: &str,
        with: impl rusqlite::Params,
        row: impl FnMut(&rusqlite::Row) -> rusqlite::Result<T>,
    ) -> Res<Vec<T>> {
        self.db.prepare_cached(sql).and_then(|mut q| q.query_map(with, row)?.collect()).fine()
    }

    pub fn put(&self, sql: &str, with: impl rusqlite::Params) -> Res<usize> {
        self.db.prepare_cached(sql).and_then(|mut q| q.execute(with)).fine()
    }

    /// Of somebody who has not blocked me. Those are simply not there.
    pub fn id_of(&self, name: &str) -> Res<i64> {
        let id = self.one("SELECT id FROM people WHERE name=? AND closed=0", [name])?;
        if self.who.is_some_and(|me| me != id)
            && self.has("SELECT 1 FROM blocks WHERE who=? AND whom=?", params![id, self.who])?
        {
            return no(Why::NotFound, "This is not there, or not for you.");
        }
        Ok(id)
    }

    pub fn follows(&self, who: i64, whom: i64) -> Res<Follow> {
        let ok: Option<bool> = self
            .db
            .prepare_cached("SELECT ok FROM follows WHERE who=? AND whom=?")
            .and_then(|mut q| q.query_row([who, whom], |r| r.get(0)).optional())
            .fine()?;
        Ok(match ok {
            None => Follow::No,
            Some(false) => Follow::Asked,
            Some(true) => Follow::Yes,
        })
    }

    pub fn blocked(&self, a: i64, b: i64) -> Res<bool> {
        self.has("SELECT 1 FROM blocks WHERE (who=?1 AND whom=?2) OR (who=?2 AND whom=?1)", [a, b])
    }

    /// Whether I may see what somebody shows to `seen` or to a club.
    pub fn may_see(&self, person: i64, seen: Seen, club: Option<&str>) -> Res<bool> {
        let me = self.who.unwrap_or(-1);
        if me == person {
            return Ok(true);
        }
        if self.blocked(me, person)? || self.has("SELECT 1 FROM people WHERE id=? AND closed=1", [person])? {
            return Ok(false);
        }
        Ok(seen == Seen::All
            || (seen == Seen::Followers && self.follows(me, person)? == Follow::Yes)
            || match club {
                Some(club) => self.role(club)?.is_some_and(|r| r != Role::Asks),
                None => false,
            })
    }

    pub fn role(&self, club: &str) -> Res<Option<Role>> {
        let role: Option<String> = self
            .db
            .prepare_cached("SELECT role FROM club_people WHERE club=? AND person=?")
            .and_then(|mut q| q.query_row(params![club, self.who], |r| r.get(0)).optional())
            .fine()?;
        Ok(role.map(|r| unword(&r)))
    }

    /// Only for those who are in it.
    pub fn member(&self, club: &str) -> Res<Role> {
        match self.role(club)? {
            Some(role) if role != Role::Asks => Ok(role),
            _ => no(Why::NotAllowed, "This is only for members of the club."),
        }
    }

    pub fn leads(&self, club: &str) -> Res<()> {
        if self.member(club)? < Role::Helper {
            return no(Why::NotAllowed, "This is for those who run the club.");
        }
        Ok(())
    }

    pub fn person(&self, id: i64) -> Res<Person> {
        let me = self.who.unwrap_or(-1);
        let mut person = self
            .db
            .prepare_cached("SELECT name, shown, text, picture IS NOT NULL, approves FROM people WHERE id=?")
            .and_then(|mut q| {
                q.query_row([id], |r| {
                    Ok(Person {
                        name: r.get(0)?,
                        shown: r.get(1)?,
                        text: r.get(2)?,
                        has_picture: r.get(3)?,
                        approves: r.get(4)?,
                        ..Person::default()
                    })
                })
            })
            .fine()?;
        person.me = id == me;
        if !person.me {
            person.follow = self.follows(me, id)?;
            person.follows_me = self.follows(id, me)? == Follow::Yes;
            person.blocked = self.has("SELECT 1 FROM blocks WHERE who=? AND whom=?", [me, id])?;
            person.muted = self.has("SELECT 1 FROM mutes WHERE who=? AND whom=?", [me, id])?;
        }
        Ok(person)
    }

    pub fn people(&self, ids: Vec<i64>) -> Res<Vec<Person>> {
        ids.into_iter().map(|id| self.person(id)).collect()
    }
}
