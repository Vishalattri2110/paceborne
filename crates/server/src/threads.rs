// SPDX-License-Identifier: Apache-2.0
use crate::*;
use paceborne_social::*;

impl Ask<'_> {
    fn in_thread(&self, thread: &str) -> Res<i64> {
        let me = self.me()?;
        if !self.has("SELECT 1 FROM thread_people WHERE thread=? AND person=?", params![thread, me])? {
            return no(Why::NotFound, "This is not there, or not for you.");
        }
        Ok(me)
    }

    fn thread(&self, id: &str) -> Res<Thread> {
        let me = self.in_thread(id)?;
        let others =
            self.all("SELECT person FROM thread_people WHERE thread=? AND person!=?", params![id, me], |r| r.get(0))?;
        let last = self
            .db
            .query_row("SELECT text, at FROM messages WHERE thread=? ORDER BY at DESC, id DESC LIMIT 1", [id], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()
            .fine()?;
        let (last, last_ms) = last.unwrap_or_default();
        Ok(Thread {
            id: id.into(),
            title: self.one("SELECT title FROM threads WHERE id=?", [id])?,
            people: self.people(others)?,
            last,
            last_ms,
            unread: self.one(
                "SELECT COUNT(*) FROM messages m JOIN thread_people t ON t.thread=m.thread AND t.person=?2
                 WHERE m.thread=?1 AND m.at>t.read AND m.person!=?2",
                params![id, me],
            )?,
        })
    }
}

impl Do for Threads {
    fn run(self, ask: &Ask) -> Res<Vec<Thread>> {
        let ids = ask.all("SELECT thread FROM thread_people WHERE person=?", [ask.me()?], |r| r.get::<_, String>(0))?;
        let mut all = ids.iter().map(|id| ask.thread(id)).collect::<Res<Vec<_>>>()?;
        all.sort_by_key(|t| std::cmp::Reverse(t.last_ms));
        Ok(all)
    }
}

impl Do for NewThread {
    fn run(self, ask: &Ask) -> Res<Thread> {
        let me = ask.me()?;
        let mut people = vec![me];
        for name in &self.names {
            let id = ask.id_of(name)?;
            // Nobody gets messages from strangers.
            let known = ask.follows(id, me)? == Follow::Yes
                || ask.has("SELECT 1 FROM club_people a JOIN club_people b ON a.club=b.club WHERE a.person=? AND b.person=? AND a.role!='asks' AND b.role!='asks'", [me, id])?;
            if id != me && (!known || ask.blocked(me, id)?) {
                return no(Why::NotAllowed, "You can write to people who follow you or are in a club with you.");
            }
            if !people.contains(&id) {
                people.push(id);
            }
        }
        if people.len() < 2 || people.len() > 50 {
            return no(Why::Wrong, "Choose between one and 49 people.");
        }
        let two = (people.len() == 2 && self.title.trim().is_empty())
            .then(|| format!("{}-{}", people[0].min(people[1]), people[0].max(people[1])));
        let known: Option<String> =
            ask.db.query_row("SELECT id FROM threads WHERE two=?", [&two], |r| r.get(0)).optional().fine()?;
        let id = match known {
            Some(id) => id,
            None => {
                let id = new_id();
                ask.put(
                    "INSERT INTO threads(id, title, two) VALUES(?,?,?)",
                    params![id, text(&self.title, SHORT)?, two],
                )?;
                id
            }
        };
        for person in people {
            ask.put("INSERT OR IGNORE INTO thread_people(thread, person) VALUES(?,?)", params![id, person])?;
        }
        ask.thread(&id)
    }
}

impl Do for Read {
    fn run(self, ask: &Ask) -> Res<Vec<Message>> {
        let me = ask.in_thread(&self.thread)?;
        ask.put("UPDATE thread_people SET read=?3 WHERE thread=?1 AND person=?2", params![self.thread, me, ask.now])?;
        let rows = ask.all(
            "SELECT id, person, at, text, item FROM messages WHERE thread=? AND at<? ORDER BY at DESC, id DESC LIMIT 60",
            params![self.thread, self.before_ms.unwrap_or(i64::MAX)],
            |r| {
                let message = Message { id: r.get(0)?, at_ms: r.get(2)?, text: r.get(3)?, ..Message::default() };
                Ok((r.get::<_, i64>(1)?, r.get::<_, Option<String>>(4)?, message))
            },
        )?;
        // The oldest first.
        rows.into_iter()
            .rev()
            .map(|(by, item, m)| Ok(Message { by: ask.person(by)?, item: item.and_then(|id| ask.item(&id).ok()), ..m }))
            .collect()
    }
}

impl Do for Write {
    fn run(self, ask: &Ask) -> Res<Message> {
        let me = ask.in_thread(&self.thread)?;
        let others =
            ask.all("SELECT person FROM thread_people WHERE thread=? AND person!=?", params![self.thread, me], |r| {
                r.get::<_, i64>(0)
            })?;
        if let [other] = others.as_slice() {
            if ask.blocked(me, *other)? {
                return no(Why::NotAllowed, "This person cannot be reached.");
            }
        }
        let item = self.item.map(|id| ask.item(&id)).transpose()?;
        let words = if item.is_some() { text(&self.text, LONG)? } else { needed(&self.text, LONG)? };
        let id = new_id();
        ask.put(
            "INSERT INTO messages(id, thread, person, at, text, item) VALUES(?,?,?,?,?,?)",
            params![id, self.thread, me, ask.now, words, item.as_ref().map(|i| &i.id)],
        )?;
        ask.put("UPDATE thread_people SET read=?3 WHERE thread=?1 AND person=?2", params![self.thread, me, ask.now])?;
        Ok(Message { id, by: ask.person(me)?, at_ms: ask.now, text: words, item })
    }
}

impl Do for LeaveThread {
    fn run(self, ask: &Ask) -> Res<()> {
        let me = ask.in_thread(&self.thread)?;
        ask.put("DELETE FROM thread_people WHERE thread=? AND person=?", params![self.thread, me])?;
        ask.put(
            "DELETE FROM threads WHERE id=?1 AND NOT EXISTS(SELECT 1 FROM thread_people WHERE thread=?1)",
            [&self.thread],
        )
        .map(|_| ())
    }
}
