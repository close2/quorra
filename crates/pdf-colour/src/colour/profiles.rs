//! An `ICCBased` space's profile, read once per stream for the document's life:
//! ISO 32000-2 §8.6.5.5, ADR 6245.
//!
//! # Why this exists, with the measurement that asked for it
//!
//! `GHOSTSCRIPT-696439-0.pdf` from the Tika issue-tracker corpus draws 1 905 images on one page,
//! each naming the same 2.6 MB CMYK profile through an inline `[/ICCBased 5 0 R]` array. Each draw
//! parsed the space twice and each parse inflated and read the profile again: the page ran past the
//! survey's 120-second wall with `zlib`'s inflation 43% and `icc::Profile::parse_reporting` and its
//! `mft` tables 18% of the samples. The decoded-stream memo does not reach it, because the images'
//! own decodes push a profile that large out of its budget, and the parse is above the memo anyway.
//!
//! The shading cache (`shading::Cache::spaces`, ADR 0069) answers the same shape for shadings and
//! is keyed by the *space's* object; an image's space is usually an inline array, which has no
//! identity. The object every such array shares is the profile's stream, so that is the key here.
//!
//! # Why it is exact
//!
//! What the profile branch of [`super::ColourSpace::parse_icc_based`] reads is the stream's bytes
//! and its own dictionary's `/Range` — no resources, no graphics state, no [`super::Reading`] — and
//! one reference resolves to one object of one immutable document, which is what
//! [`pdf_syntax::Document::derived`] is held beside (ADR 2448). So the profile a key names is the
//! profile a second parse would make, and a stream that gave no profile gives none again: both
//! answers are kept. A cut the first parse recorded is in the document's repair log already, which
//! is document-wide, so a hit owes it nothing; a hit still tells the page it is made for.
//!
//! # What it holds
//!
//! At most [`MOST_HELD`] bytes of profile, counted as each profile's decoded bytes and what it can
//! parse them into ([`Profile::held_bytes`]); past that a profile is parsed and not kept, as
//! `shading`'s parsed functions are past theirs.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use pdf_syntax::{ObjectId, RepairClass};

use crate::icc::{Overrun, Profile};

/// What one `ICCBased` stream's bytes make of its profile, kept whole so that a hit does what the
/// first reading did: records the cut and, where the profile was refused, says so.
#[derive(Debug, Clone)]
pub(super) struct ProfileRead {
    /// The profile with its `/Range` applied, or `None` where the stream gives none.
    pub(super) profile: Option<Arc<Profile>>,
    /// The first of this reader's bounds the reading reached.
    pub(super) over: Option<Overrun>,
    /// Where the stream departs from the specification, whether its profile is used or not.
    pub(super) repaired: Vec<&'static RepairClass>,
}

/// The most bytes of profile one document keeps: 64 MiB, four times what the largest profile's
/// stream may be. A press profile of a few megabytes with a table for every intent holds a few times
/// its own size, so a page that names a handful keeps them, and a file that names thousands does not.
const MOST_HELD: usize = 4 * crate::icc::MAX_PROFILE;

/// The profiles one document's `ICCBased` streams were read as, by the stream's object.
#[derive(Debug, Default)]
pub(super) struct Profiles {
    /// The table and what it holds, under one lock.
    held: Mutex<Held>,
}

/// [`Profiles`]' contents.
#[derive(Debug, Default)]
struct Held {
    /// Each stream's answer.
    read: HashMap<ObjectId, ProfileRead>,
    /// The bytes the profiles in [`Self::read`] carry between them.
    bytes: usize,
}

impl Profiles {
    /// The answer kept for `stream`, if one is.
    ///
    /// A lock a panicking reader poisoned answers nothing, and the caller reads the stream itself.
    pub(super) fn get(&self, stream: ObjectId) -> Option<ProfileRead> {
        self.held.lock().ok()?.read.get(&stream).cloned()
    }

    /// Keeps `answer` for `stream` where it fits [`MOST_HELD`].
    pub(super) fn keep(&self, stream: ObjectId, answer: &ProfileRead) {
        let Ok(mut held) = self.held.lock() else {
            return;
        };
        let cost = answer.profile.as_deref().map_or(0, Profile::held_bytes);
        let bytes = held.bytes.saturating_add(cost);
        if bytes > MOST_HELD {
            return;
        }
        held.bytes = bytes;
        held.read.insert(stream, answer.clone());
    }
}

#[cfg(test)]
mod tests {
    //! Two inline `[/ICCBased 5 0 R]` arrays name one profile stream, and the second parse is
    //! answered from what the first read: `GHOSTSCRIPT-696439-0.pdf`'s 1 905 images reduced to two
    //! (ADR 6245).

    use std::sync::Arc;

    use pdf_syntax::{Dictionary, Document, Object, ObjectId};

    use super::super::{ColourSpace, srgb_grey_profile};

    /// A one-page PDF whose object 5 is a one-component profile stream and whose objects 6 and 7
    /// are two distinct arrays naming it.
    fn two_arrays_over_one_profile() -> Document {
        let profile = srgb_grey_profile();
        let mut stream = format!("<< /N 1 /Length {} >>\nstream\n", profile.len()).into_bytes();
        stream.extend_from_slice(&profile);
        stream.extend_from_slice(b"\nendstream");
        let objects = [
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 4 0 R >>".to_vec(),
            b"<< /Length 0 >>\nstream\n\nendstream".to_vec(),
            stream,
            b"[/ICCBased 5 0 R]".to_vec(),
            b"[/ICCBased 5 0 R]".to_vec(),
        ];
        let mut pdf = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (index, object) in (1_u32..).zip(&objects) {
            offsets.push(pdf.len());
            pdf.extend_from_slice(format!("{index} 0 obj\n").as_bytes());
            pdf.extend_from_slice(object);
            pdf.extend_from_slice(b"\nendobj\n");
        }
        let xref = pdf.len();
        let size = offsets.len().saturating_add(1);
        pdf.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
        for offset in &offsets {
            pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        pdf.extend_from_slice(
            format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n")
                .as_bytes(),
        );
        Document::open(pdf).expect("the fixture opens")
    }

    /// The profile one of the arrays parses to.
    fn profile_of(document: &Document, array: u32) -> Arc<crate::icc::Profile> {
        let space = ColourSpace::parse(
            document,
            &Object::Reference(ObjectId::new(array, 0)),
            &Dictionary::new(),
        );
        match space {
            Some(ColourSpace::Icc { profile }) => profile,
            other => panic!("object {array} parsed to {other:?}, not the stream's profile"),
        }
    }

    /// Review 2344's I10: what a profile is parsed into is held as well as its bytes, and counted.
    #[test]
    fn a_kept_profile_is_charged_what_it_holds() {
        let source: Arc<[u8]> = Arc::from(srgb_grey_profile());
        let profile = crate::icc::Profile::parse(&source).expect("the fixture parses");
        let profile = Arc::new(profile.with_source(Arc::clone(&source)));
        assert!(profile.held_bytes() > source.len());
        let profiles = super::Profiles::default();
        let answer = super::ProfileRead {
            profile: Some(Arc::clone(&profile)),
            over: None,
            repaired: Vec::new(),
        };
        profiles.keep(ObjectId::new(5, 0), &answer);
        let held = profiles.held.lock().expect("not poisoned");
        assert_eq!(held.bytes, profile.held_bytes());
    }

    #[test]
    fn two_arrays_naming_one_stream_share_one_reading_of_it() {
        let document = two_arrays_over_one_profile();
        let first = profile_of(&document, 6);
        let second = profile_of(&document, 7);
        assert!(
            Arc::ptr_eq(&first, &second),
            "the second array's profile was read again rather than kept from the first"
        );
    }
}
