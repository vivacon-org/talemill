//! SHA-256 (FIPS 180-4), to know whether a large file is the right one. The chips of a Mac and of an ARM
//! server have instructions for it, which are several times as quick: that counts with 8 GB of models.
use std::fmt::Write;

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

pub struct Sha256 {
    h: [u32; 8],
    /// What does not fill a block yet.
    rest: [u8; 64],
    full: usize,
    bytes: u64,
}

impl Default for Sha256 {
    fn default() -> Self {
        Self { h: [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19], rest: [0; 64], full: 0, bytes: 0 }
    }
}

impl Sha256 {
    pub fn add(&mut self, mut data: &[u8]) {
        self.bytes += data.len() as u64;
        if self.full > 0 {
            let n = data.len().min(64 - self.full);
            self.rest[self.full..self.full + n].copy_from_slice(&data[..n]);
            self.full += n;
            data = &data[n..];
            if self.full < 64 {
                return;
            }
            blocks(&mut self.h, &self.rest);
            self.full = 0;
        }
        let whole = data.len() / 64 * 64;
        blocks(&mut self.h, &data[..whole]);
        self.full = data.len() - whole;
        self.rest[..self.full].copy_from_slice(&data[whole..]);
    }

    /// The sum in the usual 64 letters.
    pub fn done(mut self) -> String {
        let bits = self.bytes * 8;
        let mut end = [0u8; 72];
        end[0] = 0x80;
        // up to the last eight bytes of a block
        let zeros = (119 - self.full) % 64 + 1;
        self.add(&end[..zeros]);
        self.add(&bits.to_be_bytes());
        self.h.iter().fold(String::with_capacity(64), |mut s, w| {
            let _ = write!(s, "{w:08x}");
            s
        })
    }
}

/// "data" is a number of whole blocks.
fn blocks(h: &mut [u32; 8], data: &[u8]) {
    #[cfg(target_arch = "aarch64")]
    if std::arch::is_aarch64_feature_detected!("sha2") {
        // SAFETY: the chip has just said that it knows these instructions
        return unsafe { by_chip(h, data) };
    }
    by_hand(h, data)
}

fn by_hand(h: &mut [u32; 8], data: &[u8]) {
    for block in data.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (w, b) in w.iter_mut().zip(block.chunks_exact(4)) {
            *w = u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
        }
        for i in 16..64 {
            let (a, b) = (w[i - 15], w[i - 2]);
            let (a, b) = (a.rotate_right(7) ^ a.rotate_right(18) ^ a >> 3, b.rotate_right(17) ^ b.rotate_right(19) ^ b >> 10);
            w[i] = w[i - 16].wrapping_add(a).wrapping_add(w[i - 7]).wrapping_add(b);
        }
        let mut s = *h;
        for i in 0..64 {
            let [a, b, c, d, e, f, g, last] = s;
            let one = last.wrapping_add(e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25)).wrapping_add(e & f ^ !e & g).wrapping_add(K[i]).wrapping_add(w[i]);
            let two = (a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22)).wrapping_add(a & b ^ a & c ^ b & c);
            s = [one.wrapping_add(two), a, b, c, d.wrapping_add(one), e, f, g];
        }
        for (h, s) in h.iter_mut().zip(s) {
            *h = h.wrapping_add(s);
        }
    }
}

#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon,sha2")]
unsafe fn by_chip(h: &mut [u32; 8], data: &[u8]) {
    use std::arch::aarch64::*;
    // SAFETY: every load and store below is inside "h", "K" or the 64 bytes of a block
    unsafe {
        let (mut abcd, mut efgh) = (vld1q_u32(h.as_ptr()), vld1q_u32(h.as_ptr().add(4)));
        for block in data.chunks_exact(64) {
            let old = (abcd, efgh);
            let mut w = [0, 16, 32, 48].map(|i| vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(block.as_ptr().add(i)))));
            for i in 0..16 {
                let now = w[i % 4];
                let k = vaddq_u32(now, vld1q_u32(K.as_ptr().add(i * 4)));
                let before = abcd;
                abcd = vsha256hq_u32(abcd, efgh, k);
                efgh = vsha256h2q_u32(efgh, before, k);
                // the words for four rounds later
                if i < 12 {
                    w[i % 4] = vsha256su1q_u32(vsha256su0q_u32(now, w[(i + 1) % 4]), w[(i + 2) % 4], w[(i + 3) % 4]);
                }
            }
            (abcd, efgh) = (vaddq_u32(abcd, old.0), vaddq_u32(efgh, old.1));
        }
        vst1q_u32(h.as_mut_ptr(), abcd);
        vst1q_u32(h.as_mut_ptr().add(4), efgh);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sum(b: &[u8]) -> String {
        let mut s = Sha256::default();
        s.add(b);
        s.done()
    }

    #[test]
    fn the_examples_of_the_standard() {
        assert_eq!(sum(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(sum(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(sum(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"), "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1");
        assert_eq!(sum(&vec![b'a'; 1_000_000]), "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0");
    }

    #[test]
    fn it_does_not_matter_in_which_pieces_it_comes_or_who_works_it_out() {
        let data: Vec<u8> = (0..1000u32).map(|i| (i * 7 + i / 13) as u8).collect();
        for long in [0, 1, 55, 56, 57, 63, 64, 65, 119, 120, 128, 1000] {
            for piece in [1, 3, 64, 65, 200] {
                let mut s = Sha256::default();
                data[..long].chunks(piece).for_each(|p| s.add(p));
                assert_eq!(s.done(), sum(&data[..long]), "{long} bytes in pieces of {piece}");
            }
        }
        let (mut a, mut b) = (Sha256::default().h, Sha256::default().h);
        by_hand(&mut a, &data[..960]);
        blocks(&mut b, &data[..960]);
        assert_eq!(a, b);
    }
}
