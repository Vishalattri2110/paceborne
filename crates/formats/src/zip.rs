// SPDX-License-Identifier: Apache-2.0
//! Reads zip archives, also those of many gigabytes, and writes simple ones. After the public
//! description of the format (APPNOTE), with stored and deflated entries.

use crate::{damaged, Error, Result};
use flate2::{read::DeflateDecoder, write::DeflateEncoder, Compression, Crc};
use std::io::{BufReader, Read, Seek, SeekFrom, Write};

const LOCAL: u32 = 0x0403_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const END: u32 = 0x0605_4b50;
const END_64: u32 = 0x0606_4b50;
const LOCATOR_64: u32 = 0x0706_4b50;
const MOST_ENTRIES: u64 = 2_000_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// With `/` between the parts.
    pub name: String,
    /// Bytes when unpacked, as the archive says.
    pub size: u64,
    packed: u64,
    method: u16,
    at: u64,
}

pub struct Zip<R> {
    from: R,
    entries: Vec<Entry>,
}

/// Little-endian numbers from a slice; short slices give an error and no panic.
struct Bytes<'a>(&'a [u8]);

impl Bytes<'_> {
    fn number(&mut self, n: usize) -> Result<u64> {
        let part = self.0.get(..n).ok_or_else(|| damaged("the archive is cut off"))?;
        self.0 = &self.0[n..];
        Ok(part.iter().rev().fold(0, |v, b| v << 8 | u64::from(*b)))
    }

    fn skip(&mut self, n: usize) -> Result<()> {
        self.0 = self.0.get(n..).ok_or_else(|| damaged("the archive is cut off"))?;
        Ok(())
    }
}

impl<R: Read + Seek> Zip<R> {
    pub fn open(mut from: R) -> Result<Zip<R>> {
        let length = from.seek(SeekFrom::End(0))?;
        // The end record is 22 bytes long and may be followed by a comment.
        let tail = length.min(22 + 65_535);
        from.seek(SeekFrom::Start(length - tail))?;
        let mut data = Vec::new();
        (&mut from).take(tail).read_to_end(&mut data)?;
        let mark = END.to_le_bytes();
        let at = data.windows(4).rposition(|w| w == mark).ok_or(Error::NotA("zip"))?;
        let mut b = Bytes(&data[at + 4..]);
        b.skip(6)?;
        let (mut count, mut size, mut start) = (b.number(2)?, b.number(4)?, b.number(4)?);
        if count == 0xffff || size == 0xffff_ffff || start == 0xffff_ffff {
            let place = at.checked_sub(20).ok_or_else(|| damaged("the archive is cut off"))?;
            let mut b = Bytes(&data[place..]);
            if b.number(4)? == u64::from(LOCATOR_64) {
                b.skip(4)?;
                let head = read_at(&mut from, b.number(8)?, 56)?;
                let mut b = Bytes(&head);
                if b.number(4)? != u64::from(END_64) {
                    return Err(damaged("the list of the archive is not where it should be"));
                }
                b.skip(28)?;
                (count, size, start) = (b.number(8)?, b.number(8)?, b.number(8)?);
            }
        }
        if start.checked_add(size).is_none_or(|end| end > length) || count > MOST_ENTRIES {
            return Err(damaged("the list of the archive does not fit its size"));
        }
        let list = read_at(&mut from, start, size)?;
        let entries = entries(&list, count)?;
        Ok(Zip { from, entries })
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The content of an entry as a stream.
    pub fn read(&mut self, entry: &Entry) -> Result<Box<dyn Read + '_>> {
        let head = read_at(&mut self.from, entry.at, 30)?;
        let mut b = Bytes(&head);
        if b.number(4)? != u64::from(LOCAL) {
            return Err(damaged(format!("{} is not where it should be", entry.name)));
        }
        b.skip(22)?;
        let skip = b.number(2)? + b.number(2)?;
        self.from.seek(SeekFrom::Start(entry.at + 30 + skip))?;
        let packed = BufReader::with_capacity(1 << 16, &mut self.from).take(entry.packed);
        match entry.method {
            0 => Ok(Box::new(packed)),
            8 => Ok(Box::new(DeflateDecoder::new(packed))),
            _ => Err(damaged(format!("{} is packed or locked in a way that is not known here", entry.name))),
        }
    }

    /// The whole content, up to `most` bytes.
    pub fn bytes(&mut self, entry: &Entry, most: u64) -> Result<Vec<u8>> {
        let mut out = Vec::new();
        self.read(entry)?.take(most + 1).read_to_end(&mut out).map_err(damaged)?;
        if out.len() as u64 > most {
            return Err(damaged(format!("{} is too large", entry.name)));
        }
        Ok(out)
    }
}

fn read_at(from: &mut (impl Read + Seek), at: u64, length: u64) -> Result<Vec<u8>> {
    from.seek(SeekFrom::Start(at))?;
    let mut out = Vec::new();
    from.take(length).read_to_end(&mut out)?;
    if (out.len() as u64) < length {
        return Err(damaged("the archive is cut off"));
    }
    Ok(out)
}

fn entries(list: &[u8], count: u64) -> Result<Vec<Entry>> {
    let mut b = Bytes(list);
    let mut out = Vec::new();
    for _ in 0..count {
        if b.number(4)? != u64::from(CENTRAL) {
            return Err(damaged("the list of the archive is broken"));
        }
        b.skip(4)?;
        let flags = b.number(2)?;
        let method = b.number(2)? as u16;
        b.skip(8)?;
        let (mut packed, mut size) = (b.number(4)?, b.number(4)?);
        let (name, extra, comment) = (b.number(2)? as usize, b.number(2)? as usize, b.number(2)? as usize);
        b.skip(8)?;
        let mut at = b.number(4)?;
        let text = b.0.get(..name).ok_or_else(|| damaged("the archive is cut off"))?;
        let text = String::from_utf8_lossy(text).replace('\\', "/");
        b.skip(name)?;
        let more = b.0.get(..extra).ok_or_else(|| damaged("the archive is cut off"))?;
        large(more, &mut size, &mut packed, &mut at)?;
        b.skip(extra + comment)?;
        // Locked entries keep a method that nothing here can read.
        let method = if flags & 1 == 1 { u16::MAX } else { method };
        if !text.ends_with('/') {
            out.push(Entry { name: text, size, packed, method, at });
        }
    }
    Ok(out)
}

/// Numbers of more than four gigabytes stand in an extra field.
fn large(extra: &[u8], size: &mut u64, packed: &mut u64, at: &mut u64) -> Result<()> {
    let mut b = Bytes(extra);
    while b.0.len() >= 4 {
        let (id, length) = (b.number(2)?, b.number(2)? as usize);
        if id == 1 {
            for v in [size, packed, at] {
                if *v == 0xffff_ffff {
                    *v = b.number(8)?;
                }
            }
            return Ok(());
        }
        b.skip(length)?;
    }
    Ok(())
}

/// Writes an archive, into memory or a file. One file of it at a time is in memory.
#[derive(Default)]
pub struct ZipWriter<W = Vec<u8>> {
    out: W,
    at: u64,
    list: Vec<u8>,
    count: u16,
}

impl ZipWriter {
    pub fn new() -> ZipWriter {
        ZipWriter::default()
    }

    /// The archive, when it is in memory.
    pub fn finish(self) -> Vec<u8> {
        self.close().unwrap_or_default()
    }
}

impl<W: Write> ZipWriter<W> {
    pub fn to(out: W) -> ZipWriter<W> {
        ZipWriter { out, at: 0, list: Vec::new(), count: 0 }
    }

    fn put(&mut self, data: &[u8]) -> Result<()> {
        self.out.write_all(data)?;
        self.at += data.len() as u64;
        Ok(())
    }

    pub fn add(&mut self, name: &str, data: &[u8]) -> Result<()> {
        let mut crc = Crc::new();
        crc.update(data);
        let mut packer = DeflateEncoder::new(Vec::new(), Compression::default());
        packer.write_all(data)?;
        let packed = packer.finish()?;
        let at = self.at as usize;
        let fits = |n: usize| u32::try_from(n).map_err(|_| damaged("the archive is too large"));
        // Version, names in UTF-8, deflate, no time.
        let mut head = Vec::new();
        for v in [20u16, 0x0800, 8, 0, 0x0021] {
            head.extend(v.to_le_bytes());
        }
        for v in [crc.sum(), fits(packed.len())?, fits(data.len())?] {
            head.extend(v.to_le_bytes());
        }
        head.extend((name.len() as u16).to_le_bytes());
        head.extend([0, 0]);
        self.put(&LOCAL.to_le_bytes())?;
        self.put(&head)?;
        self.put(name.as_bytes())?;
        self.put(&packed)?;
        self.list.extend(CENTRAL.to_le_bytes());
        self.list.extend([20, 0]);
        self.list.extend(&head);
        self.list.extend([0; 10]);
        self.list.extend(fits(at)?.to_le_bytes());
        self.list.extend(name.as_bytes());
        self.count = self.count.checked_add(1).ok_or_else(|| damaged("too many files for one archive"))?;
        Ok(())
    }

    pub fn close(mut self) -> Result<W> {
        let at = u32::try_from(self.at).map_err(|_| damaged("the archive is too large"))?;
        let mut end = std::mem::take(&mut self.list);
        let size = end.len() as u32;
        end.extend(END.to_le_bytes());
        end.extend([0; 4]);
        end.extend(self.count.to_le_bytes());
        end.extend(self.count.to_le_bytes());
        end.extend(size.to_le_bytes());
        end.extend(at.to_le_bytes());
        end.extend([0; 2]);
        self.put(&end)?;
        self.out.flush()?;
        Ok(self.out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn archive() -> Vec<u8> {
        let mut w = ZipWriter::new();
        w.add("a/one.txt", b"one one one one one").unwrap();
        w.add("two \u{e9}.csv", &vec![7; 100_000]).unwrap();
        w.finish()
    }

    #[test]
    fn reads_what_it_writes() {
        let mut zip = Zip::open(Cursor::new(archive())).unwrap();
        let list = zip.entries().to_vec();
        assert_eq!(
            (list[0].name.as_str(), list[1].name.as_str(), list[1].size),
            ("a/one.txt", "two \u{e9}.csv", 100_000)
        );
        assert_eq!(zip.bytes(&list[0], 100).unwrap(), b"one one one one one");
        assert_eq!(zip.bytes(&list[1], 1 << 20).unwrap(), vec![7; 100_000]);
        assert!(zip.bytes(&list[1], 1000).is_err(), "larger than allowed");
    }

    #[test]
    fn damage_gives_errors() {
        let good = archive();
        assert!(matches!(Zip::open(Cursor::new(b"hello".to_vec())), Err(Error::NotA("zip"))));
        for cut in 0..good.len() {
            let _ = Zip::open(Cursor::new(good[..cut].to_vec()));
        }
        for i in 0..good.len() {
            for bit in [1, 0x80] {
                let mut bad = good.clone();
                bad[i] ^= bit;
                if let Ok(mut zip) = Zip::open(Cursor::new(bad)) {
                    for e in zip.entries().to_vec() {
                        let _ = zip.bytes(&e, 1 << 20);
                    }
                }
            }
        }
    }
}
