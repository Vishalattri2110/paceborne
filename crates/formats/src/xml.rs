// SPDX-License-Identifier: Apache-2.0
//! Walks through an XML file without keeping it in memory. Name spaces are left out, because the
//! programs that write these files do not agree on them.

use crate::{damaged, Result};
use quick_xml::{
    escape::{escape, resolve_predefined_entity},
    events::{BytesStart, Event},
    Reader,
};
use std::io::BufRead;

const DEEPEST: usize = 64;

#[derive(Clone, Debug, Default)]
pub struct Attrs(Vec<(String, String)>);

impl Attrs {
    pub fn get(&self, name: &str) -> Option<&str> {
        self.0.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }

    pub fn number(&self, name: &str) -> Option<f64> {
        number(self.get(name)?)
    }
}

/// `path` ends with the name of the element itself.
pub trait Visit {
    fn open(&mut self, path: &[String], attrs: &Attrs) -> Result<()>;
    fn close(&mut self, path: &[String], text: &str) -> Result<()>;
}

fn local(name: &str) -> String {
    name.rsplit(':').next().unwrap_or(name).to_string()
}

fn attrs(tag: &BytesStart) -> Result<Attrs> {
    let mut out = Vec::new();
    for a in tag.attributes().with_checks(false) {
        let a = a.map_err(damaged)?;
        out.push((local(a.key.as_ref()), a.normalized_value(Default::default()).map_err(damaged)?.into_owned()));
    }
    Ok(Attrs(out))
}

pub fn walk(from: impl BufRead, visit: &mut impl Visit) -> Result<()> {
    let mut reader = Reader::from_reader(from);
    let mut buffer = Vec::new();
    let mut path: Vec<String> = Vec::new();
    let mut text = String::new();
    loop {
        buffer.clear();
        let at = reader.buffer_position();
        let event = reader.read_event_into(&mut buffer).map_err(|e| damaged(format!("{e}, at byte {at}")))?;
        match event {
            Event::Start(tag) => {
                if path.len() >= DEEPEST {
                    return Err(damaged("too many levels"));
                }
                path.push(local(tag.name().as_ref()));
                text.clear();
                visit.open(&path, &attrs(&tag)?)?;
            }
            Event::Empty(tag) => {
                path.push(local(tag.name().as_ref()));
                visit.open(&path, &attrs(&tag)?)?;
                visit.close(&path, "")?;
                path.pop();
                text.clear();
            }
            Event::End(_) => {
                visit.close(&path, text.trim())?;
                path.pop();
                text.clear();
            }
            Event::Text(t) => text.push_str(&t.xml10_content()),
            Event::CData(t) => text.push_str(&t.xml10_content()),
            Event::GeneralRef(r) => match r.resolve_char_ref().map_err(damaged)? {
                Some(c) => text.push(c),
                None => text.push_str(resolve_predefined_entity(&r.xml10_content()).unwrap_or("")),
            },
            Event::Eof if path.is_empty() => return Ok(()),
            Event::Eof => return Err(damaged(format!("it ends in the middle of <{}>", path[path.len() - 1]))),
            _ => {}
        }
    }
}

/// A finite number; some programs write a comma.
pub fn number(text: &str) -> Option<f64> {
    let text = text.trim();
    text.parse::<f64>().or_else(|_| text.replace(',', ".").parse()).ok().filter(|v| v.is_finite())
}

/// Writes elements one after the other, each on its own line.
#[derive(Default)]
pub struct Writer {
    out: String,
    open: Vec<&'static str>,
}

impl Writer {
    pub fn new() -> Writer {
        Writer { out: "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n".into(), open: Vec::new() }
    }

    fn indent(&mut self) {
        for _ in 0..self.open.len() {
            self.out.push(' ');
        }
    }

    pub fn open(&mut self, name: &'static str, attrs: &[(&str, &str)]) {
        self.indent();
        self.out.push('<');
        self.out.push_str(name);
        for (k, v) in attrs {
            self.out.push_str(&format!(" {k}=\"{}\"", escape(clean(v))));
        }
        self.out.push_str(">\n");
        self.open.push(name);
    }

    pub fn close(&mut self) {
        if let Some(name) = self.open.pop() {
            self.indent();
            self.out.push_str(&format!("</{name}>\n"));
        }
    }

    pub fn text(&mut self, name: &str, value: impl ToString) {
        self.indent();
        self.out.push_str(&format!("<{name}>{}</{name}>\n", escape(clean(&value.to_string()))));
    }

    pub fn maybe(&mut self, name: &str, value: Option<impl ToString>) {
        if let Some(v) = value {
            self.text(name, v);
        }
    }

    pub fn finish(mut self) -> String {
        while !self.open.is_empty() {
            self.close();
        }
        self.out
    }
}

/// XML cannot hold most control characters, not even escaped.
fn clean(text: &str) -> String {
    text.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Log(Vec<String>);

    impl Visit for Log {
        fn open(&mut self, path: &[String], attrs: &Attrs) -> Result<()> {
            self.0.push(format!("+{} {}", path.join("/"), attrs.get("k").unwrap_or("")));
            Ok(())
        }

        fn close(&mut self, path: &[String], text: &str) -> Result<()> {
            self.0.push(format!("-{} {text}", path.join("/")));
            Ok(())
        }
    }

    fn log(text: &str) -> Result<Vec<String>> {
        let mut log = Log::default();
        walk(text.as_bytes(), &mut log)?;
        Ok(log.0)
    }

    #[test]
    fn walks() {
        let text = "\u{feff}  <?xml version='1.0'?><a:x k='1 &amp; 2'><y> Tom &amp; J&#233;r&lt; </y><z/><w><![CDATA[<b>]]></w></a:x>";
        let want = ["+x 1 & 2", "+x/y ", "-x/y Tom & J\u{e9}r<", "+x/z ", "-x/z ", "+x/w ", "-x/w <b>", "-x "];
        assert_eq!(log(text).unwrap(), want);
        assert!(log("<a><b></b>").is_err());
        assert!(log("<a></b>").is_err());
        assert!(log(&"<a>".repeat(100)).is_err());
    }

    #[test]
    fn writes_what_it_reads() {
        let mut w = Writer::new();
        w.open("x", &[("k", "\"<&'")]);
        w.text("y", "a < b & c\u{1}");
        w.maybe("no", None::<u8>);
        assert_eq!(log(&w.finish()).unwrap(), ["+x \"<&'", "+x/y ", "-x/y a < b & c", "-x "]);
    }

    #[test]
    fn numbers() {
        assert_eq!((number(" 1.5 "), number("1,5"), number("NaN"), number("x")), (Some(1.5), Some(1.5), None, None));
    }
}
