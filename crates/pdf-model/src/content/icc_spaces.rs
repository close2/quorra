//! The `ICCBased` spaces one interpretation's `cs` and `CS` operators name, each parsed once per
//! stream: [`Interpreter::icc_spaces`](super::Interpreter), which says what that is worth.
//!
//! **It holds a bounded number of bytes** (CLAUDE.md principle 3, ADR 10420). What a profile holds
//! can be many times its stream, since tags may overlap and each is copied and parsed for itself,
//! and a page may name as many profiles as its file has objects. A space past the bound is drawn as
//! any other and parsed again where it is next named.

use std::collections::BTreeMap;

use pdf_syntax::ObjectId;

use crate::colour::ColourSpace;

/// What a space is remembered by: the object that identifies it, and the profile identity of the
/// group it is read in.
pub(super) type Key = (ObjectId, Option<u128>);

/// The most bytes of profile one interpretation keeps, 64 MiB: what the document's own table of
/// profiles keeps, whose allocations these are wherever both hold one.
const MOST_HELD: usize = 64 << 20;

/// The spaces, and the bytes their profiles hold between them.
#[derive(Debug, Default)]
pub(super) struct IccSpaces {
    held: BTreeMap<Key, ColourSpace>,
    bytes: usize,
}

impl IccSpaces {
    /// The space kept under `key`.
    pub(super) fn get(&self, key: &Key) -> Option<&ColourSpace> {
        self.held.get(key)
    }

    /// Keeps `space` under `key` where its profile fits what is left of [`MOST_HELD`].
    pub(super) fn keep(&mut self, key: Key, space: ColourSpace) {
        let cost = match &space {
            ColourSpace::Icc { profile } => profile.held_bytes(),
            // An `/Alternate` holds no profile of its own stream's.
            _ => 0,
        };
        let bytes = self.bytes.saturating_add(cost);
        if bytes > MOST_HELD || self.held.contains_key(&key) {
            return;
        }
        self.bytes = bytes;
        self.held.insert(key, space);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{IccSpaces, MOST_HELD, ObjectId};
    use crate::colour::ColourSpace;

    /// A grey profile whose two intent tables are one megabyte each and overlap, so that it holds
    /// several times its own size.
    fn wide() -> ColourSpace {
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
        ColourSpace::Icc {
            profile: Arc::new(profile.with_source(Arc::from(data))),
        }
    }

    /// Review 2344's I10: a page naming thirty-two such profiles held them all, megabytes each.
    #[test]
    fn an_interpretation_keeps_a_bounded_number_of_bytes_of_profile() {
        let space = wide();
        let ColourSpace::Icc { profile } = &space else {
            panic!("the fixture is a profile");
        };
        let each = profile.held_bytes();
        assert!(each > 4 << 20, "each holds {each} bytes");
        let mut spaces = IccSpaces::default();
        for number in 1..=32 {
            spaces.keep((ObjectId::new(number, 0), None), space.clone());
        }
        assert_eq!(spaces.held.len(), MOST_HELD / each);
        assert!(spaces.bytes <= MOST_HELD);
        assert!(spaces.get(&(ObjectId::new(1, 0), None)).is_some());
        assert!(spaces.get(&(ObjectId::new(32, 0), None)).is_none());
    }
}
