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
//! # Equal bytes are one profile
//!
//! A producer that writes each page by itself writes the same profile once a page, each in a stream
//! of its own. Such a copy is decoded, because nothing else says what it holds, and there it stops:
//! its bytes are compared with what is kept, and the profile already parsed is the answer and is
//! charged once ([`Profiles::same`], ADR 10475).
//!
//! # What it holds
//!
//! At most [`MOST_HELD`] bytes of profile, counted as each profile's decoded bytes and what it can
//! parse them into ([`Profile::held_bytes`]). Past that the profile asked for longest ago leaves with
//! every stream that shares it, and is read again if it is named again.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use pdf_syntax::{ObjectId, RepairClass};

use crate::icc::{Overrun, Profile};

/// What one ICC profile stream was read as, kept whole so that a hit does what the first reading
/// did: records the cut and, where the stream departs from the standard, says so.
#[derive(Debug, Clone)]
pub struct ProfileRead {
    /// The profile with its `/Range` applied, or `None` where the stream gives none.
    pub profile: Option<Arc<Profile>>,
    /// The first of this reader's bounds the reading reached.
    pub over: Option<Overrun>,
    /// Where the stream departs from the specification, whether its profile is used or not.
    pub repaired: Vec<&'static RepairClass>,
    /// Whether the stream's filters read the data to its end and reported an error over it
    /// ([`pdf_syntax::Damage::questions_the_bytes`]): a check value that is not the bytes', say. The
    /// profile is then what the bytes read as, and whoever asked decides whether to use it.
    pub doubted: bool,
}

impl ProfileRead {
    /// The answer for a reader that uses no profile over doubted bytes, which is an `ICCBased`
    /// space's: Table 65 states what to draw in its place (§8.6.5.5; ADR 10522).
    pub(super) fn undoubted(self) -> Self {
        if !self.doubted {
            return self;
        }
        Self {
            profile: None,
            over: None,
            repaired: vec![&crate::repair::ICC_PROFILE_UNUSABLE],
            doubted: true,
        }
    }
}

/// The most bytes of profile one document keeps: 64 MiB, four times what the largest profile's
/// stream may be. A press profile of a few megabytes with a table for every intent holds a few times
/// its own size, so a page that names a handful keeps them, and a file that names thousands does not.
const MOST_HELD: usize = 4 * crate::icc::MAX_PROFILE;

/// The profiles one document's ICC profile streams were read as, by the stream's object.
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
    /// Each profile an answer carries, by the address of the tables its copies share, which no other
    /// profile can take while the entry holds it.
    kept: HashMap<usize, Kept>,
    /// The addresses of [`Self::kept`] by when each was last asked for: what leaves first is first.
    order: BTreeMap<u64, usize>,
    /// The bytes the profiles in [`Self::kept`] hold between them.
    bytes: usize,
    /// Counts the questions, for [`Self::order`].
    clock: u64,
}

/// One profile, and who shares it.
#[derive(Debug)]
struct Kept {
    /// What its bytes were read as, before anything the stream's own dictionary adds.
    of_the_bytes: ProfileRead,
    /// Table 65's `/Range` it was read under, which is part of what the profile is.
    range: Vec<(f32, f32)>,
    /// The streams whose answer it is.
    streams: Vec<ObjectId>,
    /// Its place in [`Held::order`].
    used: u64,
}

impl Kept {
    fn bytes(&self) -> usize {
        let profile = self.of_the_bytes.profile.as_deref();
        profile.map_or(0, Profile::held_bytes)
    }
}

impl Held {
    /// Marks the profile at `at` as the one asked for last.
    fn used(&mut self, at: usize) {
        self.clock = self.clock.saturating_add(1);
        if let Some(kept) = self.kept.get_mut(&at) {
            self.order.remove(&kept.used);
            kept.used = self.clock;
            self.order.insert(self.clock, at);
        }
    }

    /// Lets profiles go, the one asked for longest ago first, until `bytes` more fit.
    fn make_room(&mut self, bytes: usize) {
        while self.bytes.saturating_add(bytes) > MOST_HELD {
            let Some((_, at)) = self.order.pop_first() else {
                return;
            };
            if let Some(gone) = self.kept.remove(&at) {
                self.bytes = self.bytes.saturating_sub(gone.bytes());
                for stream in gone.streams {
                    self.read.remove(&stream);
                }
            }
        }
    }
}

impl Profiles {
    /// The answer kept for `stream`, if one is.
    ///
    /// A lock a panicking reader poisoned answers nothing, and the caller reads the stream itself.
    pub(super) fn get(&self, stream: ObjectId) -> Option<ProfileRead> {
        // not a repair: a lock of this reader's own, not a value the file states.
        let mut held = self.held.lock().ok()?;
        let answer = held.read.get(&stream).cloned()?;
        if let Some(profile) = &answer.profile {
            held.used(profile.tables_at());
        }
        Some(answer)
    }

    /// What `data` was read as under `range` when another stream held the same bytes.
    ///
    /// The bytes themselves are compared: profiles of one length are few, and two that differ
    /// mostly differ in their headers, so the comparison ends there.
    pub(super) fn same(&self, data: &[u8], range: &[(f32, f32)]) -> Option<ProfileRead> {
        // not a repair: a lock of this reader's own, not a value the file states.
        let held = self.held.lock().ok()?;
        let holds = |kept: &&Kept| {
            let profile = kept.of_the_bytes.profile.as_deref();
            kept.range == range
                && profile
                    .and_then(Profile::source)
                    .is_some_and(|source| source.as_ref() == data)
        };
        let found = held.kept.values().find(holds)?;
        let mut same = found.of_the_bytes.clone();
        // The tables are shared and the profile is this stream's own, as `Profile::of_its_own` says.
        same.profile = same.profile.map(|profile| profile.of_its_own());
        Some(same)
    }

    /// Keeps `answer` for `stream`, whose bytes alone were read as `of_the_bytes` under `range`.
    ///
    /// An answer without a profile holds no bytes and is always kept, one a stream.
    pub(super) fn keep(
        &self,
        stream: ObjectId,
        answer: &ProfileRead,
        (of_the_bytes, range): (&ProfileRead, &[(f32, f32)]),
    ) {
        let Ok(mut held) = self.held.lock() else {
            return;
        };
        // Another thread may have read the same stream meanwhile; its answer is this one.
        if held.read.contains_key(&stream) {
            return;
        }
        if let Some(profile) = &answer.profile {
            let at = profile.tables_at();
            if !held.kept.contains_key(&at) {
                let bytes = profile.held_bytes();
                if bytes > MOST_HELD {
                    return;
                }
                held.make_room(bytes);
                held.bytes = held.bytes.saturating_add(bytes);
                let kept = Kept {
                    of_the_bytes: of_the_bytes.clone(),
                    range: range.to_vec(),
                    streams: Vec::new(),
                    used: 0,
                };
                held.kept.insert(at, kept);
            }
            held.used(at);
            if let Some(kept) = held.kept.get_mut(&at) {
                kept.streams.push(stream);
            }
        }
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
    use super::{ProfileRead, Profiles};

    /// The first object number [`file`] gives what it is handed.
    const FIRST: u32 = 5;

    /// A stream object of `data` with `entries` in its dictionary.
    fn stream(entries: &str, data: &[u8]) -> Vec<u8> {
        let mut stream = format!("<< {entries} /Length {} >>\nstream\n", data.len()).into_bytes();
        stream.extend_from_slice(data);
        stream.extend_from_slice(b"\nendstream");
        stream
    }

    /// The stream of a one-component profile.
    fn profile_stream(data: &[u8]) -> Vec<u8> {
        stream("/N 1", data)
    }

    /// A one-page PDF with `rest` as its objects from [`FIRST`] on.
    fn file(rest: &[Vec<u8>]) -> Document {
        let mut objects = vec![
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 4 0 R >>".to_vec(),
            b"<< /Length 0 >>\nstream\n\nendstream".to_vec(),
        ];
        objects.extend_from_slice(rest);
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

    /// The profile `space` parses to.
    fn read_as(document: &Document, space: &Object) -> Arc<crate::icc::Profile> {
        match ColourSpace::parse(document, space, &Dictionary::new()) {
            Some(ColourSpace::Icc { profile }) => profile,
            other => panic!("{space:?} parsed to {other:?}, not the stream's profile"),
        }
    }

    /// The profile of `[/ICCBased stream 0 R]`.
    fn profile_of(document: &Document, stream: u32) -> Arc<crate::icc::Profile> {
        let family = Object::Name(pdf_syntax::Name::new(b"ICCBased".to_vec()));
        let stream = Object::Reference(ObjectId::new(stream, 0));
        read_as(document, &Object::Array(vec![family, stream].into()))
    }

    /// Review 2344's I10: what a profile is parsed into is held as well as its bytes, and counted.
    #[test]
    fn a_kept_profile_is_charged_what_it_holds() {
        let source: Arc<[u8]> = Arc::from(srgb_grey_profile());
        let profile = read(&source);
        let held_bytes = profile.profile.as_ref().expect("it parses").held_bytes();
        assert!(held_bytes > source.len());
        let profiles = Profiles::default();
        profiles.keep(ObjectId::new(5, 0), &profile, (&profile, &[]));
        assert_eq!(held(&profiles).bytes, held_bytes);
    }

    /// `source` read by itself, as a stream of it is.
    fn read(source: &Arc<[u8]>) -> ProfileRead {
        let profile = crate::icc::Profile::parse(source).expect("the fixture parses");
        ProfileRead {
            doubted: false,
            profile: Some(Arc::new(profile.with_source(Arc::clone(source)))),
            over: None,
            repaired: Vec::new(),
        }
    }

    fn held(profiles: &Profiles) -> std::sync::MutexGuard<'_, super::Held> {
        profiles.held.lock().expect("not poisoned")
    }

    /// The shipped grey profile with `padding` bytes no tag names after it, so that each padding is
    /// another profile and holds that many bytes more.
    fn padded(padding: usize) -> Vec<u8> {
        let mut data = srgb_grey_profile();
        data.resize(data.len().saturating_add(padding), 0);
        data
    }

    /// **Review 3384's C03.** Past the bound the profile asked for longest ago leaves, and what was
    /// read last is kept: the sixth of six profiles of 11 MiB was read again at every use, and the
    /// first was kept for ever.
    #[test]
    fn a_later_profile_puts_out_the_one_asked_for_longest_ago() {
        let profiles = Profiles::default();
        let each = 11 << 20;
        for number in 1..=6 {
            let source = Arc::from(padded(each + number as usize));
            let answer = read(&source);
            profiles.keep(ObjectId::new(number, 0), &answer, (&answer, &[]));
            assert!(held(&profiles).bytes <= super::MOST_HELD);
            // The first is asked for each time, so it is never the oldest.
            assert!(profiles.get(ObjectId::new(1, 0)).is_some(), "{number}");
        }
        let kept: Vec<u32> = (1..=6)
            .filter(|number| profiles.get(ObjectId::new(*number, 0)).is_some())
            .collect();
        assert_eq!(kept, [1, 3, 4, 5, 6]);
        assert_eq!(held(&profiles).kept.len(), 5);
        assert_eq!(held(&profiles).order.len(), 5);
    }

    /// **Review 3384's C03, the ordinary file.** Forty pages each carry their own copy of one
    /// profile: every copy's answer is the one profile, held and charged once.
    #[test]
    fn copies_of_one_profile_are_read_once_and_charged_once() {
        let pages = 40_u32;
        let data = srgb_grey_profile();
        let mut objects = Vec::new();
        for _ in 0..pages {
            objects.push(profile_stream(&data));
        }
        let document = file(&objects);
        let spaces: Vec<_> = (1..=pages)
            .map(|page| profile_of(&document, FIRST + page - 1))
            .collect();
        for space in &spaces {
            assert!(
                space.tables_at() == spaces[0].tables_at(),
                "a copy of the profile was read into one of its own"
            );
        }
        assert!(
            !Arc::ptr_eq(&spaces[1], &spaces[0]),
            "two streams' profiles are told apart by their allocations"
        );
        let profiles = document.derived::<Profiles>();
        let held = held(&profiles);
        assert_eq!(held.read.len(), pages as usize);
        assert_eq!(held.kept.len(), 1);
        assert_eq!(held.bytes, spaces[0].held_bytes());
    }

    /// Equal bytes under another `/Range` are another space, and an `/N` that is wrong is said of the
    /// stream that states it and of no other.
    #[test]
    fn what_a_streams_own_dictionary_says_is_not_shared() {
        let data = srgb_grey_profile();
        let document = file(&[
            profile_stream(&data),
            stream("/N 1 /Range [0 0.5]", &data),
            stream("/N 3", &data),
        ]);
        let plain = profile_of(&document, FIRST);
        let narrower = profile_of(&document, FIRST + 1);
        assert_ne!(plain.tables_at(), narrower.tables_at());
        assert_eq!(document.repairs().len(), 0);
        let miscounted = profile_of(&document, FIRST + 2);
        assert_eq!(plain.tables_at(), miscounted.tables_at());
        let logged: Vec<_> = document
            .repairs()
            .into_iter()
            .map(|repair| (repair.class.name, repair.at))
            .collect();
        let third = pdf_syntax::Site::Object(ObjectId::new(FIRST + 2, 0));
        assert_eq!(logged, [("colour/icc-components-mismatched", third)]);
    }

    #[test]
    fn two_arrays_naming_one_stream_share_one_reading_of_it() {
        let array = format!("[/ICCBased {FIRST} 0 R]").into_bytes();
        let document = file(&[profile_stream(&srgb_grey_profile()), array.clone(), array]);
        let named = |number| Object::Reference(ObjectId::new(number, 0));
        let first = read_as(&document, &named(FIRST + 1));
        let second = read_as(&document, &named(FIRST + 2));
        assert!(
            Arc::ptr_eq(&first, &second),
            "the second array's profile was read again rather than kept from the first"
        );
    }
}
