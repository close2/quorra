//! A shared-memory object mapped by the two processes of a stream's ring: the host reads it, the
//! confined worker writes it, and neither ever holds a reference the other can invalidate.
//!
//! `confined_transport::ring` creates the object as a sealed `memfd`, passes it to the worker once
//! with `SCM_RIGHTS`, and says who may touch which slot when (ADR 3513). This module is the part of
//! that which `unsafe` is needed for, and nothing else: mapping is a safe call (`memmap2`'s raw
//! mappings hand out pointers, never slices), and **reading or writing through the pointer is the
//! `unsafe`**, so it is here, in the one crate the tree's sweep names for a confined helper's
//! `unsafe` (ADRs 3361, 3515; `doc/questions/A979`).
//!
//! **The two halves are not symmetric, and the asymmetry is the soundness argument.**
//!
//! - The **host** maps the object read-only ([`Reader`]) and copies a slot out into memory it owns.
//!   The worker is the untrusted side and can write any byte of the object at any moment, contract
//!   or no contract, so the host never forms a `&[u8]` into the mapping — a reference whose bytes
//!   another process changes under it is exactly what Rust's aliasing rules forbid — and reads it
//!   only by relaxed atomic loads, a word at a time and a byte at each unaligned end. A plain copy
//!   of memory another party writes at the same moment is a data race as Rust's abstract machine
//!   defines one, whatever the element type, and a data race is undefined behaviour; a race
//!   between atomic accesses is defined, and each load returns some value the memory held. No
//!   ordering is asked of the loads: what orders the worker's writing of a slot before the host's
//!   copy is the pipe, whose item announces the slot, and what the bytes say is validated after
//!   they arrive, so the worst a racing worker can do is tear the frame it is sending, which it
//!   could have sent torn (ADR 8213).
//! - The **worker** maps the object read-write ([`Writer`]) and is handed `&mut [u8]` slots. That is
//!   sound because the only other mapping is the host's, which is read-only, and the host writes the
//!   object through no other route: nothing else writes the memory the reference covers.
//!
//! The object's size is fixed by its seals before either maps it (`F_SEAL_SHRINK`), so neither
//! mapping can find its pages gone from under it; a mapping past the object's end would fault on
//! access, and the lengths here are the ones the host sealed.

use std::io;
use std::os::fd::{AsRawFd, BorrowedFd, RawFd};
use std::sync::atomic::{AtomicU8, Ordering};

/// The word [`Reader::copy_out`] loads the aligned middle of a range in: `AtomicU64` on every
/// 64-bit target, the targets this tree builds for.
///
/// Sized to the pointer because the mapping is read-only, and `std::sync::atomic` defines an atomic
/// load of read-only memory only for a relaxed load no wider than a limit it states per target —
/// eight bytes on `x86_64` and `aarch64`, four on their 32-bit relatives — and a wider one may be
/// carried out by an instruction that writes (ADR 8213).
#[cfg(target_pointer_width = "64")]
type Word = std::sync::atomic::AtomicU64;
/// [`Word`] on a 32-bit target, whose limit for a load of read-only memory is four bytes.
#[cfg(not(target_pointer_width = "64"))]
type Word = std::sync::atomic::AtomicU32;

/// The bytes in a [`Word`].
const WORD: usize = size_of::<Word>();

/// The host's mapping: read-only, read by copying.
#[derive(Debug)]
pub struct Reader {
    map: memmap2::MmapRaw,
}

impl Reader {
    /// Maps the first `length` bytes of `object` shared and read-only.
    ///
    /// # Errors
    ///
    /// The kernel's, where the mapping is refused.
    pub fn map(object: BorrowedFd<'_>, length: usize) -> io::Result<Self> {
        let map = memmap2::MmapOptions::new()
            .len(length)
            .map_raw_read_only(object.as_raw_fd())?;
        Ok(Self { map })
    }

    /// [`Self::map`], with every page of the mapping faulted in by the kernel before this returns
    /// (`MAP_POPULATE`), for a mapping read whole at once: one walk of the object's pages in the
    /// kernel instead of a fault a page as the copy reaches it (ADR 4502).
    ///
    /// # Errors
    ///
    /// The kernel's, where the mapping is refused.
    pub fn map_populated(object: BorrowedFd<'_>, length: usize) -> io::Result<Self> {
        let map = memmap2::MmapOptions::new()
            .len(length)
            .populate()
            .map_raw_read_only(object.as_raw_fd())?;
        Ok(Self { map })
    }

    /// The mapping's length in bytes.
    #[must_use]
    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// Whether the mapping is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.map.len() == 0
    }

    /// Copies `into.len()` bytes from `offset` into `into`, or answers `false` and copies nothing
    /// where that range is not inside the mapping.
    ///
    /// Every byte is read by a relaxed atomic load: one word load (`AtomicU64` on a 64-bit target)
    /// for each aligned word of the range, and one [`AtomicU8`] load for each byte before the first
    /// aligned word and after the last, so that a write the worker makes during the copy races only
    /// with atomic accesses on this side (ADR 8213).
    #[expect(
        unsafe_code,
        reason = "views memory another process may be writing as atomics, through a pointer and \
                  never a plain reference (ADRs 3515, 8213)"
    )]
    #[must_use]
    pub fn copy_out(&self, offset: usize, into: &mut [u8]) -> bool {
        let length = into.len();
        let Some(end) = offset.checked_add(length) else {
            return false;
        };
        if end > self.map.len() {
            return false;
        }
        let source = self.map.as_ptr().wrapping_add(offset);
        // The bytes from `source` to the next multiple of a word: the mapping starts on a page, so
        // this is where the range's first aligned word begins.
        let to_aligned = source.addr().wrapping_neg() % WORD;
        let (into_head, into_rest) = into.split_at_mut(to_aligned.min(length));
        let (into_words, into_tail) = into_rest.as_chunks_mut::<WORD>();
        let words = into_words.len();
        let tail_length = into_tail.len();
        // Computed without `add`'s in-bounds promise: where the range ends before the first
        // aligned word, `middle_start` is past it, and only its alignment is used.
        let middle_start = source.wrapping_add(to_aligned).cast::<Word>();
        let tail_start = source
            .wrapping_add(length.saturating_sub(tail_length))
            .cast::<AtomicU8>();
        let head: &[AtomicU8];
        let middle: &[Word];
        let tail: &[AtomicU8];
        // SAFETY: `offset..end` is inside the mapping, checked above, and the mapping is alive for
        // `&self`. The three spans cover that range exactly and in order: `head` is its first
        // `into_head.len()` bytes, `middle` the `words` whole words after them and `tail` its last
        // `tail_length` bytes, the three lengths summing to `length` because they are the lengths
        // `into` was split into (so `length - tail_length` does not saturate). Where `words` is not
        // zero the head is all `to_aligned` bytes, so `middle_start` is inside the range, and it is
        // a multiple of `WORD` past the page the mapping starts on; an atomic integer's alignment is
        // its size, so every `Word` of `middle` is aligned. Where the range ends before that point,
        // `middle` is empty and its pointer is still aligned and non-null, all an empty slice asks.
        // `AtomicU8` and `Word` have the size and bit validity of their integers, every bit pattern
        // is a valid integer, and whatever the worker wrote is therefore a value. A shared
        // reference to an atomic admits concurrent modification, so the worker's writes do not
        // invalidate these slices, and the host makes only atomic loads through them: no access on
        // this side is a non-atomic one in a race. The mapping is read-only, and
        // `std::sync::atomic`'s rule for read-only memory admits exactly this — relaxed loads no
        // wider than the target's limit, which `Word` is sized to, and no other operation (ADR
        // 8213).
        unsafe {
            head = std::slice::from_raw_parts(source.cast::<AtomicU8>(), into_head.len());
            middle = std::slice::from_raw_parts(middle_start, words);
            tail = std::slice::from_raw_parts(tail_start, tail_length);
        }
        for (to, from) in into_head.iter_mut().zip(head) {
            *to = from.load(Ordering::Relaxed);
        }
        for (to, from) in into_words.iter_mut().zip(middle) {
            *to = from.load(Ordering::Relaxed).to_ne_bytes();
        }
        for (to, from) in into_tail.iter_mut().zip(tail) {
            *to = from.load(Ordering::Relaxed);
        }
        true
    }
}

/// The worker's mapping: read-write, written through a slice.
#[derive(Debug)]
pub struct Writer {
    map: memmap2::MmapRaw,
}

impl Writer {
    /// Maps the first `length` bytes of the object open as `object` shared and read-write.
    ///
    /// A raw descriptor rather than a borrowed one, because the worker gives up ownership of the
    /// descriptor before it maps (`confined_transport::ring`): closing it is a system call its
    /// profile does not admit, and the descriptor it keeps is what holds the one slot its
    /// descriptor ceiling leaves.
    ///
    /// # Errors
    ///
    /// The kernel's, where the mapping is refused.
    pub fn map(object: RawFd, length: usize) -> io::Result<Self> {
        let map = memmap2::MmapOptions::new().len(length).map_raw(object)?;
        Ok(Self { map })
    }

    /// [`Self::map`], with every page of the mapping allocated and faulted in by the kernel before
    /// this returns (`MAP_POPULATE`), for a mapping written whole at once (ADR 4502).
    ///
    /// # Errors
    ///
    /// The kernel's, where the mapping is refused.
    pub fn map_populated(object: RawFd, length: usize) -> io::Result<Self> {
        let map = memmap2::MmapOptions::new()
            .len(length)
            .populate()
            .map_raw(object)?;
        Ok(Self { map })
    }

    /// The mapping's length in bytes.
    #[must_use]
    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// Whether the mapping is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.map.len() == 0
    }

    /// The `length` bytes from `offset`, to write into, or `None` where that range is not inside
    /// the mapping.
    #[expect(
        unsafe_code,
        reason = "a slice of a shared mapping no other process writes (ADR 3515)"
    )]
    pub fn region_mut(&mut self, offset: usize, length: usize) -> Option<&mut [u8]> {
        let end = offset.checked_add(length)?;
        if end > self.map.len() {
            return None;
        }
        // SAFETY: `offset..end` is inside the mapping, checked above, and the slice borrows `self`
        // mutably, so this process makes no second reference to it while it lives. No other process
        // writes it: the only other mapping is the host's, made read-only by `Reader::map`, and the
        // host writes the object by no other route — the module's argument.
        Some(unsafe { std::slice::from_raw_parts_mut(self.map.as_mut_ptr().add(offset), length) })
    }
}

#[cfg(test)]
mod tests {
    use std::os::fd::AsFd as _;

    use super::{AsRawFd as _, Reader, Writer};

    /// Three pages of a `tmpfs` file, the same kind of shared page a `memfd` is, written through a
    /// [`Writer`] with a pattern whose every byte names its offset modulo a prime, and mapped
    /// through a [`Reader`].
    fn mapped(name: &str) -> (std::fs::File, Writer, Reader) {
        const LENGTH: usize = 3 * 4096;
        let path = std::path::Path::new("/dev/shm")
            .join(format!("shared-mapping-{name}-{}", std::process::id()));
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&path)
            .expect("a file in /dev/shm");
        std::fs::remove_file(&path).expect("the name, once open");
        file.set_len(LENGTH as u64).expect("the file's length");
        let mut writer = Writer::map(file.as_raw_fd(), LENGTH).expect("the writer's mapping");
        for (at, byte) in writer
            .region_mut(0, LENGTH)
            .expect("the whole mapping")
            .iter_mut()
            .enumerate()
        {
            *byte = u8::try_from(at % 251).expect("below 251");
        }
        let reader = Reader::map(file.as_fd(), LENGTH).expect("the reader's mapping");
        (file, writer, reader)
    }

    #[test]
    fn every_head_word_and_tail_split_copies_byte_for_byte() {
        let (_file, _writer, reader) = mapped("splits");
        let page_crossing = [(4096 - 13, 29), (4096 - 3, 4096 + 7)];
        let small = [0, 1, 7, 8, 9];
        let cases = small
            .iter()
            .flat_map(|&offset| small.iter().map(move |&length| (offset, length)))
            .chain(page_crossing);
        for (offset, length) in cases {
            let mut into = vec![0xAA; length];
            assert!(reader.copy_out(offset, &mut into), "{offset}+{length}");
            let expected: Vec<u8> = (offset..offset + length)
                .map(|at| u8::try_from(at % 251).expect("below 251"))
                .collect();
            assert_eq!(into, expected, "{offset}+{length}");
        }
    }

    #[test]
    fn a_range_past_the_mapping_copies_nothing() {
        let (_file, _writer, reader) = mapped("past");
        let mut into = vec![0xAA; 9];
        assert!(!reader.copy_out(reader.len() - 8, &mut into));
        assert!(
            !reader.copy_out(usize::MAX - 3, &mut into),
            "an end that overflows"
        );
        assert_eq!(into, vec![0xAA; 9], "nothing is copied");
        assert!(
            reader.copy_out(reader.len(), &mut []),
            "an empty range at the end"
        );
    }
}
