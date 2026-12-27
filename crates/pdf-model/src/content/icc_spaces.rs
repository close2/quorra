//! The `ICCBased` spaces one interpretation's `cs` and `CS` operators name, each parsed once per
//! stream: [`Interpreter::icc_spaces`](super::Interpreter), which says what that is worth.
//!
//! **It holds a bounded number of bytes** (CLAUDE.md principle 3, ADR 10420). What a profile holds
//! can be many times its stream, since tags may overlap and each is copied and parsed for itself,
//! and a page may name as many profiles as its file has objects. A profile several streams share
//! has one set of tables (`ColourSpace::read_profile_stream`) and is counted once. Past the bound everything
//! held is let go, as `named_spaces` does, and what is named after that is kept (ADR 10475).
//!
//! **What was said of a space is kept beside it** and said again by each reading, because the space
//! may have been read first where nothing was drawn yet, or in a run the page then took back
//! (ADR 10476).

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::ObjectId;

use crate::colour::ColourSpace;
use crate::refusal::Told;

/// What a space is remembered by: the object that identifies it, and the profile identity of the
/// group it is read in.
pub(super) type Key = (ObjectId, Option<u128>);

/// The most bytes of profile one interpretation keeps, 64 MiB: what the document's own table of
/// profiles keeps, whose allocations these are wherever both hold one.
const MOST_HELD: usize = 64 << 20;

/// A space, and what reading it had to say.
#[derive(Debug, Clone)]
pub(super) struct Heard {
    pub(super) space: ColourSpace,
    pub(super) told: Vec<Told>,
}

/// The spaces, and the bytes their profiles hold between them.
#[derive(Debug, Default)]
pub(super) struct IccSpaces {
    held: BTreeMap<Key, Heard>,
    /// The address of the tables of each profile counted in [`Self::bytes`], which an entry of [`Self::held`]
    /// keeps from being another's.
    counted: BTreeSet<usize>,
    bytes: usize,
}

impl IccSpaces {
    /// The space kept under `key`.
    pub(super) fn get(&self, key: &Key) -> Option<&Heard> {
        self.held.get(key)
    }

    /// Keeps `heard` under `key`, where its profile fits [`MOST_HELD`] by itself.
    pub(super) fn keep(&mut self, key: Key, heard: Heard) {
        // An `/Alternate` holds no profile of its own stream's.
        if let ColourSpace::Icc { profile } = &heard.space {
            let at = profile.tables_at();
            if !self.counted.contains(&at) {
                let cost = profile.held_bytes();
                if cost > MOST_HELD {
                    return;
                }
                if self.bytes.saturating_add(cost) > MOST_HELD {
                    *self = Self::default();
                }
                self.bytes = self.bytes.saturating_add(cost);
                self.counted.insert(at);
            }
        }
        self.held.entry(key).or_insert(heard);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{Heard, IccSpaces, MOST_HELD, ObjectId};
    use crate::colour::ColourSpace;

    /// A grey profile whose two intent tables are one megabyte each and overlap, so that it holds
    /// several times its own size.
    fn wide() -> Heard {
        let table = 1_usize << 20;
        let mut data = vec![0_u8; 128];
        data[8] = 2;
        data[12..16].copy_from_slice(b"mntr");
        data[16..20].copy_from_slice(b"GRAY");
        data[20..24].copy_from_slice(b"XYZ ");
        data[36..40].copy_from_slice(b"acsp");
        data.extend(3_u32.to_be_bytes());
        // The table, 168 bytes in, begins twice, twelve bytes apart.
        for (name, at, length) in [
            (b"kTRC", 168, 12),
            (b"A2B0", 180, table),
            (b"A2B2", 192, table),
        ] {
            data.extend(name);
            data.extend(u32::try_from(at).expect("small").to_be_bytes());
            data.extend(u32::try_from(length).expect("small").to_be_bytes());
        }
        data.extend(b"curv\0\0\0\0\0\0\0\0");
        for _ in 0..2 {
            data.extend(b"mft1\0\0\0\0\x01\x03\x02\0");
        }
        data.resize(table.saturating_add(192), 0);
        let profile = crate::icc::Profile::parse(&data).expect("the grey curve is whole");
        Heard {
            space: ColourSpace::Icc {
                profile: Arc::new(profile.with_source(Arc::from(data))),
            },
            told: Vec::new(),
        }
    }

    /// Review 2344's I10: a page naming thirty-two such profiles held them all, megabytes each.
    /// Review 3384's C03: what was kept was the first of them, and never one named later.
    #[test]
    fn an_interpretation_keeps_a_bounded_number_of_bytes_of_profile() {
        let ColourSpace::Icc { profile } = wide().space else {
            panic!("the fixture is a profile");
        };
        let each = profile.held_bytes();
        assert!(each > 4 << 20, "each holds {each} bytes");
        let mut spaces = IccSpaces::default();
        for number in 1..=32 {
            let key = (ObjectId::new(number, 0), None);
            spaces.keep(key, wide());
            assert!(spaces.bytes <= MOST_HELD);
            assert!(spaces.get(&key).is_some(), "the one just named, {number}");
        }
        assert!(spaces.held.len() <= MOST_HELD / each);
    }

    /// Thirty-two streams of one profile share its tables: all are kept, and it is counted once.
    #[test]
    fn a_profile_many_streams_share_is_counted_once() {
        let space = wide();
        let ColourSpace::Icc { profile } = &space.space else {
            panic!("the fixture is a profile");
        };
        let mut spaces = IccSpaces::default();
        for number in 1..=32 {
            spaces.keep((ObjectId::new(number, 0), None), space.clone());
        }
        assert_eq!(spaces.held.len(), 32);
        assert_eq!(spaces.bytes, profile.held_bytes());
    }
}
