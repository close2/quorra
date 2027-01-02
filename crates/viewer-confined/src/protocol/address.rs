//! A table keyed by the addresses of this process's own objects, and the hasher it is given.
//!
//! **Why not the standard library's hasher.** `SipHash` with a random seed keeps somebody who chooses
//! the keys from making them collide. Nobody chooses these: a key is where this process's allocator
//! put an object of its own, never a number a document states or a message carries. What the seed
//! guards against cannot happen here, and it was the dearest thing a page left and come back to paid
//! for. Nothing reads such a table in its order, which is no order of the page's; what goes on the wire
//! is in the order of a list beside it.
//!
//! **What it buys**, in thousands of instructions of the worker's serving thread, as
//! `tests/confined_path.rs` counts them (ADR 11735):
//!
//! | | `SipHash` inlined | `SipHash` called | this |
//! |---|---|---|---|
//! | a turn back in `PDF20_AN001-BPC.pdf` | 406 | 429 | 374 |
//! | a turn onto its page read ahead | 2451 | 2766 | 1973 |
//! | a turn back in ISO 32000-2 | 711 | 761 | 629 |
//!
//! The first two columns are one source: whether the compiler inlined the hash moved with code
//! elsewhere in the program. **What it costs** is this file.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// A table keyed by the address of an object that outlives its entry.
pub(super) type ByAddress<V> = HashMap<usize, V, BuildHasherDefault<AddressHasher>>;

/// One multiplication, and its upper half folded into its lower.
///
/// `hashbrown` takes an entry's place from the low bits of a hash and tells entries apart by its
/// highest seven. An address's own low bits are all nought, because an allocation is aligned, and a
/// product's low bits are only its factor's: hence the fold, which brings down the half that every bit
/// of the address reached.
#[derive(Debug, Default)]
pub(super) struct AddressHasher(u64);

impl AddressHasher {
    /// An odd number near 2^64 divided by the golden ratio, whose multiples lie evenly.
    const MULTIPLIER: u64 = 0x9e37_79b9_7f4a_7c15;
}

impl Hasher for AddressHasher {
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }

    #[inline]
    fn write_usize(&mut self, address: usize) {
        let product = (self.0 ^ address as u64).wrapping_mul(Self::MULTIPLIER);
        self.0 = product ^ (product >> 32);
    }

    /// The trait asks for it; an address goes through [`Self::write_usize`].
    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.write_usize(usize::from(byte));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::hash::{BuildHasher as _, BuildHasherDefault};

    use super::AddressHasher;

    /// How many addresses each run has: more than the largest page of the corpus has outlines.
    const ADDRESSES: usize = 1 << 16;

    /// Addresses a fixed step apart, which is what an allocator hands out for objects of one size, lie
    /// spread over a table of twice as many places, and the seven bits that tell entries apart are all
    /// used. Keys thrown at random would put at most about eight in one place; twice that still finds
    /// an entry within one look at a group of sixteen.
    #[test]
    fn addresses_a_step_apart_are_spread() {
        let hashes = BuildHasherDefault::<AddressHasher>::default();
        for step in [16, 32, 48, 64, 112, 1024, 4096, 65_536] {
            let mut places = vec![0_u32; ADDRESSES * 2];
            let mut marks = [0_usize; 128];
            for at in 0..ADDRESSES {
                let hash = hashes.hash_one(0x7f3a_1c00_0010_usize + at * step);
                places[usize::try_from(hash).expect("64 bits") % (ADDRESSES * 2)] += 1;
                marks[usize::try_from(hash >> 57).expect("seven bits")] += 1;
            }
            let fullest = places.iter().max().expect("there are places");
            assert!(*fullest <= 16, "step {step}: {fullest} in one place");
            let rarest = marks.iter().min().expect("there are marks");
            assert!(
                *rarest >= ADDRESSES / 128 / 2,
                "step {step}: a mark {rarest} entries have"
            );
        }
    }
}
