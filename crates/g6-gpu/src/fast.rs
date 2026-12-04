//! A quick hasher for the maps every draw goes through, whose keys are our
//! own addresses and indices and the title's descriptor words: never text
//! from outside. The standard library's guards against chosen keys, which
//! these are not, and takes several times as long.

use std::hash::{BuildHasherDefault, Hasher};

/// Both halves of the 128-bit product, folded: every bit of either factor
/// reaches the high and the low bits, which maps take their bits from.
fn fold(a: u64, b: u64) -> u64 {
    let product = u128::from(a) * u128::from(b);
    (product as u64) ^ ((product >> 64) as u64)
}

const MIX: u64 = 0x2d35_8dcc_aa6c_78a5;
const SPREAD: u64 = 0x9e37_79b9_7f4a_7c15;

#[derive(Default, Clone, Copy)]
pub(crate) struct Fold(u64);

impl Hasher for Fold {
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }

    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        let mut words = bytes.chunks_exact(8);
        for word in &mut words {
            self.write_u64(u64::from_le_bytes(word.try_into().expect("eight bytes")));
        }
        let rest = words.remainder();
        if !rest.is_empty() {
            let mut word = [0u8; 8];
            word[..rest.len()].copy_from_slice(rest);
            self.write_u64(u64::from_le_bytes(word) ^ ((rest.len() as u64) << 59));
        }
    }

    #[inline]
    fn write_u64(&mut self, value: u64) {
        self.0 = fold(self.0 ^ value ^ MIX, SPREAD);
    }

    #[inline]
    fn write_u8(&mut self, value: u8) {
        self.write_u64(u64::from(value));
    }

    #[inline]
    fn write_u32(&mut self, value: u32) {
        self.write_u64(u64::from(value));
    }

    #[inline]
    fn write_usize(&mut self, value: usize) {
        self.write_u64(value as u64);
    }
}

pub(crate) type Quick = BuildHasherDefault<Fold>;

/// Odd words with many bits of both kinds (see `CREDITS.md`).
const KEYS: [u64; 8] = [
    0xa076_1d64_78bd_642f,
    0xe703_7ed1_a0b4_28db,
    0x8ebc_6af0_9c88_c6e3,
    0x5899_65cc_7537_4cc3,
    0x1d8e_4e27_c47d_124f,
    0xeb44_accb_5d7c_6bb5,
    0x2d35_8dcc_aa6c_78a5,
    0x8bb8_4b93_962e_acc9,
];

/// What a block of title memory read as, to tell at the next check whether it
/// changed: 128 bits over every byte and the length, at the pace of the
/// memory. Not a hash against anyone who chooses the bytes (the cache keys
/// stay BLAKE3).
pub(crate) fn mark(bytes: &[u8]) -> [u64; 2] {
    let mut lanes = [KEYS[0] ^ bytes.len() as u64, KEYS[1], KEYS[2], KEYS[3]];
    let mut stripes = bytes.chunks_exact(64);
    for stripe in &mut stripes {
        take(&mut lanes, stripe.try_into().expect("64 bytes"));
    }
    let rest = stripes.remainder();
    if !rest.is_empty() {
        let mut last = [0u8; 64];
        last[..rest.len()].copy_from_slice(rest);
        take(&mut lanes, &last);
    }
    let [a, b, c, d] = lanes;
    [
        fold(a ^ KEYS[4], b ^ KEYS[5]).wrapping_add(fold(c ^ KEYS[6], d ^ KEYS[7])),
        fold(a ^ KEYS[7], c ^ KEYS[4]).wrapping_add(fold(b ^ KEYS[5], d ^ KEYS[6])),
    ]
}

/// Four lanes side by side, 16 bytes each: the processor works on all four at
/// once. What a lane held stays in it, turned, whatever the product is.
#[inline]
fn take(lanes: &mut [u64; 4], stripe: &[u8; 64]) {
    for (n, lane) in lanes.iter_mut().enumerate() {
        let word = |at: usize| u64::from_le_bytes(stripe[at..at + 8].try_into().expect("eight bytes"));
        *lane = lane
            .rotate_left(29)
            .wrapping_add(fold(word(n * 16) ^ KEYS[4 + n], word(n * 16 + 8) ^ *lane));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::hash::BuildHasher;

    /// Keys a few bytes apart, as addresses and slot numbers are, come out
    /// apart both in the low bits and in the high ones.
    #[test]
    fn neighbours_are_spread() {
        let quick = Quick::default();
        let hashes: Vec<u64> = (0..4096u64).map(|i| quick.hash_one((0x1d7_8487_0000usize + i as usize * 16, 16usize))).collect();
        assert_eq!(hashes.iter().collect::<HashSet<_>>().len(), 4096);
        for shift in [0, 57] {
            let seen: HashSet<u64> = hashes.iter().map(|h| (h >> shift) & 0x7f).collect();
            assert_eq!(seen.len(), 128, "bits at {shift}");
        }
    }

    /// Every bit counts, wherever it lies, and so does the length.
    #[test]
    fn a_mark_changes_with_any_bit_and_with_the_length() {
        for size in [0usize, 1, 63, 64, 65, 4096, 4099] {
            let mut bytes: Vec<u8> = (0..size).map(|i| (i * 31 + 7) as u8).collect();
            let plain = mark(&bytes);
            assert_eq!(plain, mark(&bytes));
            for bit in 0..size * 8 {
                bytes[bit / 8] ^= 1 << (bit % 8);
                assert_ne!(mark(&bytes), plain, "{size} bytes, bit {bit}");
                bytes[bit / 8] ^= 1 << (bit % 8);
            }
        }
        let zeros = [0u8; 256];
        let marks: HashSet<[u64; 2]> = (0..=256).map(|n| mark(&zeros[..n])).collect();
        assert_eq!(marks.len(), 257);
    }

    /// Blocks that trade places read as a change.
    #[test]
    fn a_mark_changes_with_the_order() {
        let mut bytes: Vec<u8> = (0..1024u32).flat_map(|i| i.to_le_bytes()).collect();
        let plain = mark(&bytes);
        for apart in [8usize, 16, 64, 128] {
            let mut other = bytes.clone();
            for k in 0..apart {
                other.swap(k, apart + k);
            }
            assert_ne!(mark(&other), plain, "{apart}");
        }
        bytes.truncate(1023);
        assert_ne!(mark(&bytes), plain);
    }

    /// `cargo test --release -p g6-gpu -- --ignored --nocapture mark_speed`
    #[test]
    #[ignore = "benchmark"]
    fn mark_speed() {
        let bytes: Vec<u8> = (0..18usize << 20).map(|i| (i * 31 + 7) as u8).collect();
        for _ in 0..2 {
            let t = std::time::Instant::now();
            std::hint::black_box(mark(std::hint::black_box(&bytes)));
            let ours = t.elapsed();
            let t = std::time::Instant::now();
            std::hint::black_box(blake3::hash(std::hint::black_box(&bytes)));
            println!("18 MiB: mark {ours:?}, BLAKE3 {:?}", t.elapsed());
        }
    }

    #[test]
    fn the_order_of_words_counts() {
        let mut a = Fold::default();
        a.write_u64(1);
        a.write_u64(2);
        let mut b = Fold::default();
        b.write_u64(2);
        b.write_u64(1);
        assert_ne!(a.finish(), b.finish());
    }
}
