//! Reads zip files: the programs that "setup" gets, and the tables of numbers of the Vietnamese voice.
//! No passwords, nothing above 4 GB; whatever it does not know is an error.
use crate::bad;
use std::io::{Read, Result, Seek, SeekFrom};

struct Entry {
    name: String,
    packed: bool,
    crc: u32,
    /// Bytes in the archive, and unpacked.
    inside: u32,
    long: u32,
    at: u32,
}

pub struct Archive<R> {
    from: R,
    all: Vec<Entry>,
}

fn two(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}
fn four(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

impl<R: Read + Seek> Archive<R> {
    pub fn open(mut from: R) -> Result<Self> {
        // the list of all files stands at the end, and behind it only where it begins and a remark
        let size = from.seek(SeekFrom::End(0))?;
        let tail = size.min(22 + 65_535);
        from.seek(SeekFrom::Start(size - tail))?;
        let mut b = vec![0u8; tail as usize];
        from.read_exact(&mut b)?;
        let end = (0..b.len().saturating_sub(21)).rev().find(|i| b[*i..].starts_with(b"PK\x05\x06") && *i + 22 + two(&b, i + 20) as usize <= b.len());
        let end = end.ok_or_else(|| bad("this is no zip file, or not all of it"))?;
        let (many, long, at) = (two(&b, end + 10), four(&b, end + 12), four(&b, end + 16));
        if many == u16::MAX || long == u32::MAX || at == u32::MAX || at as u64 + long as u64 > size {
            return Err(bad("this zip file is too large or broken"));
        }
        from.seek(SeekFrom::Start(at as u64))?;
        let mut b = vec![0u8; long as usize];
        from.read_exact(&mut b)?;
        let (mut all, mut i) = (vec![], 0);
        for _ in 0..many {
            let e = b.get(i..i + 46).filter(|e| e.starts_with(b"PK\x01\x02")).ok_or_else(|| bad("the list of the zip file is broken"))?;
            let name = b.get(i + 46..i + 46 + two(e, 28) as usize).ok_or_else(|| bad("the list of the zip file is broken"))?;
            let name = String::from_utf8_lossy(name).into_owned();
            let (secret, how) = (two(e, 8) & 1 != 0, two(e, 10));
            let (inside, unpacked, start) = (four(e, 20), four(e, 24), four(e, 42));
            if secret || !matches!(how, 0 | 8) || [inside, unpacked, start].contains(&u32::MAX) {
                return Err(bad(format!("'{name}' is kept in the zip file in a way that is not known here")));
            }
            all.push(Entry { name, packed: how == 8, crc: four(e, 16), inside, long: unpacked, at: start });
            i += 46 + (two(e, 28) + two(e, 30) + two(e, 32)) as usize;
        }
        Ok(Self { from, all })
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.all.iter().map(|e| e.name.as_str())
    }

    /// One file, unpacked and proved.
    pub fn read(&mut self, name: &str) -> Result<Vec<u8>> {
        let e = self.all.iter().find(|e| e.name == name).ok_or_else(|| bad(format!("'{name}' is not in the zip file")))?;
        // its own head says again how long the name is, and not always the same as the list
        let mut h = [0u8; 30];
        self.from.seek(SeekFrom::Start(e.at as u64))?;
        self.from.read_exact(&mut h)?;
        if !h.starts_with(b"PK\x03\x04") {
            return Err(bad(format!("'{name}' in the zip file is broken")));
        }
        self.from.seek_relative(two(&h, 26) as i64 + two(&h, 28) as i64)?;
        let part = (&mut self.from).take(e.inside as u64);
        let mut out = Vec::new();
        // one more than there may be: a small file that unpacks into something huge must not fill the memory
        let most = e.long as u64 + 1;
        if e.packed { flate2::read::DeflateDecoder::new(part).take(most).read_to_end(&mut out)? } else { part.take(most).read_to_end(&mut out)? };
        let mut crc = flate2::Crc::new();
        crc.update(&out);
        if out.len() != e.long as usize || crc.sum() != e.crc {
            return Err(bad(format!("'{name}' in the zip file is broken")));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};

    /// A small archive: (name, what is in it, packed).
    fn made(files: &[(&str, &[u8], bool)]) -> Vec<u8> {
        let (mut b, mut list) = (vec![], vec![]);
        for (name, data, packed) in files {
            let mut crc = flate2::Crc::new();
            crc.update(data);
            let body = if *packed {
                let mut w = flate2::write::DeflateEncoder::new(vec![], flate2::Compression::default());
                w.write_all(data).unwrap();
                w.finish().unwrap()
            } else {
                data.to_vec()
            };
            let mut same = vec![20, 0, 0, 0, if *packed { 8 } else { 0 }, 0, 0, 0, 0, 0];
            for n in [crc.sum(), body.len() as u32, data.len() as u32] {
                same.extend(n.to_le_bytes());
            }
            same.extend((name.len() as u16).to_le_bytes());
            let at = b.len() as u32;
            // only the head of the file itself has something extra, as NumPy writes it
            b.extend([b"PK\x03\x04".as_slice(), &same, &[4, 0], name.as_bytes(), b"more", &body].concat());
            list.extend([b"PK\x01\x02\x14\0".as_slice(), &same, &[0; 12], &at.to_le_bytes(), name.as_bytes()].concat());
        }
        let (n, at) = (files.len() as u16, b.len() as u32);
        b.extend(&list);
        b.extend([b"PK\x05\x06\0\0\0\0".as_slice(), &n.to_le_bytes(), &n.to_le_bytes(), &(list.len() as u32).to_le_bytes(), &at.to_le_bytes(), &[2, 0], b"hi"].concat());
        b
    }

    #[test]
    fn packed_or_not_everything_comes_out() {
        let long = b"the same again and again, ".repeat(500);
        let z = made(&[("a/plain.npy", b"numbers", false), ("a/packed.txt", &long, true), ("empty", b"", false)]);
        let mut a = Archive::open(Cursor::new(&z)).unwrap();
        assert_eq!(a.names().collect::<Vec<_>>(), ["a/plain.npy", "a/packed.txt", "empty"]);
        assert_eq!(a.read("a/packed.txt").unwrap(), long);
        assert_eq!(a.read("a/plain.npy").unwrap(), b"numbers");
        assert_eq!(a.read("empty").unwrap(), b"");
        assert!(a.read("nothing").is_err());
    }

    #[test]
    fn a_broken_archive_is_an_error_and_no_crash() {
        let z = made(&[("one", b"some words that count", false), ("two", &[7; 3000], true)]);
        for n in 0..z.len() {
            assert!(Archive::open(Cursor::new(&z[..n])).is_err(), "{n} of {} bytes", z.len());
        }
        // one wrong byte anywhere: never the wrong words
        for i in 0..z.len() {
            let mut z = z.clone();
            z[i] ^= 0x55;
            if let Ok(mut a) = Archive::open(Cursor::new(&z)) {
                assert!(a.read("one").is_ok_and(|b| b == b"some words that count") || a.read("one").is_err());
                assert!(a.read("two").is_ok_and(|b| b == [7; 3000]) || a.read("two").is_err());
            }
        }
    }
}
