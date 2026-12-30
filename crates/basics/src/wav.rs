//! Sound files: 16-bit numbers for people, 32-bit fractions for the cache of the voice.
use crate::bad;
use std::fs::File;
use std::io::{BufReader, Read, Result, Seek, SeekFrom};
use std::path::Path;

pub struct Wav {
    pub channels: usize,
    /// Samples a second.
    pub rate: u32,
    /// -1 to 1; the channels take turns.
    pub samples: Vec<f32>,
}

/// What stands before the sound.
struct Head {
    channels: usize,
    rate: u32,
    float: bool,
    /// Bytes of one sample.
    wide: usize,
    /// Bytes of all of them.
    long: u64,
}

fn head(f: &mut (impl Read + Seek), whole: u64) -> Result<Head> {
    let mut b = [0u8; 12];
    f.read_exact(&mut b)?;
    if &b[..4] != b"RIFF" || &b[8..] != b"WAVE" {
        return Err(bad("this is no WAV file"));
    }
    let mut known = None;
    loop {
        let mut b = [0u8; 8];
        f.read_exact(&mut b).map_err(|_| bad("this WAV file has no sound in it"))?;
        let long = u32::from_le_bytes([b[4], b[5], b[6], b[7]]) as u64;
        match &b[..4] {
            b"fmt " => {
                let mut b = vec![0u8; long.min(64) as usize];
                f.read_exact(&mut b)?;
                f.seek_relative(long as i64 - b.len() as i64 + (long & 1) as i64)?;
                if b.len() < 16 {
                    return Err(bad("this WAV file does not say what is in it"));
                }
                let n = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
                // 0xfffe: what it is stands further behind
                let kind = if n(0) == 0xfffe && b.len() >= 26 { n(24) } else { n(0) };
                let (float, bits) = (kind == 3, n(14));
                if !matches!((kind, bits), (1, 16) | (3, 32)) || n(2) == 0 {
                    return Err(bad(format!("a WAV file of the kind {kind} with {bits} bits is not known here")));
                }
                known = Some((n(2) as usize, u32::from_le_bytes([b[4], b[5], b[6], b[7]]), float, bits as usize / 8));
            }
            b"data" => {
                let (channels, rate, float, wide) = known.ok_or_else(|| bad("this WAV file does not say what is in it"))?;
                // a file that was not finished has a wrong length
                let long = long.min(whole.saturating_sub(f.stream_position()?));
                return Ok(Head { channels, rate, float, wide, long });
            }
            _ => drop(f.seek(SeekFrom::Current((long + (long & 1)) as i64))?),
        }
    }
}

pub fn read(file: impl AsRef<Path>) -> Result<Wav> {
    let f = File::open(file)?;
    let whole = f.metadata()?.len();
    let mut f = BufReader::new(f);
    let h = head(&mut f, whole)?;
    let mut b = vec![0u8; h.long as usize / h.wide * h.wide];
    f.read_exact(&mut b)?;
    let samples = if h.float {
        b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
    } else {
        b.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect()
    };
    Ok(Wav { channels: h.channels, rate: h.rate, samples })
}

/// How long it is in samples of one channel, without reading the sound.
pub fn frames(file: impl AsRef<Path>) -> Result<usize> {
    let f = File::open(file)?;
    let whole = f.metadata()?.len();
    let h = head(&mut BufReader::new(f), whole)?;
    Ok(h.long as usize / h.wide / h.channels)
}

fn write<const N: usize>(channels: usize, rate: u32, kind: u16, samples: impl ExactSizeIterator<Item = [u8; N]>) -> Vec<u8> {
    let long = (samples.len() * N) as u32;
    let mut b = Vec::with_capacity(44 + long as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + long).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt \x10\0\0\0");
    b.extend_from_slice(&kind.to_le_bytes());
    b.extend_from_slice(&(channels as u16).to_le_bytes());
    b.extend_from_slice(&rate.to_le_bytes());
    b.extend_from_slice(&(rate * (channels * N) as u32).to_le_bytes());
    b.extend_from_slice(&((channels * N) as u16).to_le_bytes());
    b.extend_from_slice(&(N as u16 * 8).to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&long.to_le_bytes());
    samples.for_each(|s| b.extend_from_slice(&s));
    b
}

/// A whole file with 16-bit numbers; what is louder than 1 is cut.
pub fn small(channels: usize, rate: u32, samples: &[f32]) -> Vec<u8> {
    write(channels, rate, 1, samples.iter().map(|s| ((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()))
}

/// A whole file with exactly these numbers.
pub fn exact(channels: usize, rate: u32, samples: &[f32]) -> Vec<u8> {
    write(channels, rate, 3, samples.iter().map(|s| s.to_le_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(name: &str, b: &[u8]) -> (std::path::PathBuf, Result<Wav>) {
        let f = std::env::temp_dir().join(format!("studio-wav-{}-{name}", std::process::id()));
        std::fs::write(&f, b).unwrap();
        let w = read(&f);
        (f, w)
    }

    #[test]
    fn what_was_written_comes_back() {
        let x: Vec<f32> = (0..200).map(|i| (i as f32 * 0.1).sin()).collect();
        let (f, w) = kept("exact", &exact(1, 24_000, &x));
        let w = w.unwrap();
        assert_eq!((w.channels, w.rate, w.samples, frames(&f).unwrap()), (1, 24_000, x.clone(), 200));
        std::fs::remove_file(f).unwrap();
        let (f, w) = kept("small", &small(2, 48_000, &x));
        let w = w.unwrap();
        assert_eq!((w.channels, w.rate, w.samples.len(), frames(&f).unwrap()), (2, 48_000, 200, 100));
        assert!(w.samples.iter().zip(&x).all(|(a, b)| (a - b).abs() < 1e-4));
        std::fs::remove_file(f).unwrap();
    }

    #[test]
    fn a_long_head_and_strange_parts_do_not_disturb() {
        // as other programs write it: the long form of "fmt ", and a remark with an odd length
        let plain = exact(1, 24_000, &[0.5, -0.25]);
        let mut b = plain[..12].to_vec();
        b.extend_from_slice(b"LIST\x03\0\0\0abc\0fmt \x28\0\0\0\xfe\xff");
        b.extend_from_slice(&plain[22..36]);
        b.extend_from_slice(b"\x16\0\x20\0\0\0\0\0\x03\0\0\0\0\0\x10\0\x80\0\0\xaa\0\x38\x9b\x71");
        b.extend_from_slice(&plain[36..]);
        let (f, w) = kept("long", &b);
        assert_eq!(w.unwrap().samples, [0.5, -0.25]);
        std::fs::remove_file(f).unwrap();
    }

    #[test]
    fn a_broken_file_is_an_error_and_no_crash() {
        let whole = small(1, 48_000, &[0.1; 50]);
        for n in [0, 3, 11, 12, 20, 30, 43] {
            let (f, w) = kept(&format!("cut{n}"), &whole[..n]);
            assert!(w.is_err(), "{n} bytes");
            std::fs::remove_file(f).unwrap();
        }
        // the sound itself stops early: what is there can be heard
        let (f, w) = kept("short", &whole[..64]);
        assert_eq!(w.unwrap().samples.len(), 10);
        std::fs::remove_file(f).unwrap();
    }
}
