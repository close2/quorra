//! What a later save took out of §12.8.4.3's document security store after the document was signed.
//!
//! A save may add to the store, and §12.8.2.2.2 has that be no change to the document. One that takes
//! something out adds nothing, yet honest programs do it: they put a newer revocation list in the place
//! of an older one. So a loss is counted and said, and nothing ranks it (the owner's
//! `doc/questions/A2855`, ADR 10710).

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::{Document, Location, Object};
use sha2::Digest as _;

use super::{MAX_STORE_BYTES, MAX_STORE_REFERENCES};
use crate::der;

/// What a store held after a signature and the current one does not, counted by what it was.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StoreLosses {
    /// Entries of `/Certs` (Table 261).
    pub certificates: usize,
    /// Entries of `/CRLs`.
    pub revocation_lists: usize,
    /// Entries of `/OCSPs`.
    pub ocsp_responses: usize,
    /// Entries of `/VRI` that are gone, or that no longer say one of the kinds of thing they said.
    pub validation_information: usize,
    /// Whether an earlier store holds more than was read, so that more may be lost.
    pub cut: bool,
    /// Whether the current store holds more than was read. What is lost is then not known and nothing
    /// is counted: an entry that was not met may be among the rest.
    pub current_was_cut: bool,
}

impl StoreLosses {
    /// How many entries are lost, over the four kinds.
    #[must_use]
    pub const fn count(&self) -> usize {
        self.certificates
            .saturating_add(self.revocation_lists)
            .saturating_add(self.ocsp_responses)
            .saturating_add(self.validation_information)
    }
}

/// Table 261's three arrays, in the order [`StoreLosses`] counts them.
const ARRAYS: [&str; 3] = ["Certs", "CRLs", "OCSPs"];

/// How many octets of the file the stores of all revisions may be parsed from. A store written once is
/// parsed again for every revision that names it, so its size and the number of saves multiply.
const MAX_STORE_PARSED: usize = 1 << 28;

/// The SHA-256 of what one stream decodes to: two streams of one value are one entry, wherever each
/// stands, so a store written again with the same material loses nothing.
type Value = [u8; 32];

/// What the reading of several stores has cost.
#[derive(Debug, Default)]
struct Spent {
    references: usize,
    decoded: usize,
    parsed: usize,
}

impl Spent {
    const fn is_past_a_bound(&self) -> bool {
        self.references >= MAX_STORE_REFERENCES
            || self.decoded >= MAX_STORE_BYTES
            || self.parsed >= MAX_STORE_PARSED
    }
}

/// One stream a store names, and where the file has it.
struct Entry {
    /// Where the object the entry names stands, which says without decoding it that it is one read
    /// before.
    at: usize,
    value: Object,
}

/// One revision's store, its streams not decoded.
#[derive(Default)]
struct Held {
    streams: [Vec<Entry>; 3],
    /// Which kinds of thing each `/VRI` entry says, by its key in upper case (Table 261), so that a key
    /// written again in the right case is the same entry.
    records: BTreeMap<Vec<u8>, u8>,
    /// Whether the store names more than was read.
    cut: bool,
}

/// Reads the store of `document`, charging `spent`.
fn held(document: &Document, spent: &mut Spent) -> Held {
    let mut found = Held::default();
    if spent.is_past_a_bound() {
        found.cut = true;
        return found;
    }
    let parsed = || {
        document
            .bytes_parsed()
            .saturating_add(document.bytes_expanded())
    };
    let before = parsed();
    let Ok(catalog) = document.catalog() else {
        return found;
    };
    let store = document.get_key(&catalog, "DSS");
    if let Some(store) = store.as_dict() {
        for (key, streams) in ARRAYS.iter().zip(&mut found.streams) {
            let array = document.get_key(store, key);
            for entry in array.as_array().unwrap_or_default() {
                if spent.references >= MAX_STORE_REFERENCES {
                    found.cut = true;
                    break;
                }
                spent.references = spent.references.saturating_add(1);
                // Table 261: "indirect references to streams". What is no reference is no entry.
                if let Some(id) = entry.as_reference()
                    && let Some(Location::Offset(at)) = document.xref().location(id.number)
                {
                    let value = entry.clone();
                    streams.push(Entry { at, value });
                }
            }
        }
        let records = document.get_key(store, "VRI");
        for (key, record) in records
            .as_dict()
            .into_iter()
            .flat_map(pdf_syntax::Dictionary::iter)
        {
            if spent.references >= MAX_STORE_REFERENCES {
                found.cut = true;
                break;
            }
            spent.references = spent.references.saturating_add(1);
            let says = said_by(document, record);
            *found
                .records
                .entry(key.as_bytes().to_ascii_uppercase())
                .or_default() |= says;
        }
    }
    spent.parsed = spent.parsed.saturating_add(parsed().saturating_sub(before));
    found
}

/// Which of Table 262's entries `record` holds anything under, one bit each; `/TU` and `/TS` both say
/// when the record was made, and are one.
fn said_by(document: &Document, record: &Object) -> u8 {
    let record = document.resolve(record);
    let Some(record) = record.as_dict() else {
        return 0;
    };
    [("Cert", 1), ("CRL", 2), ("OCSP", 4), ("TU", 8), ("TS", 8)]
        .into_iter()
        .filter(|(key, _)| match document.get_key(record, key) {
            Object::Null => false,
            Object::Array(members) => !members.is_empty(),
            _ => true,
        })
        .fold(0, |says, (_, bit)| says | bit)
}

/// What `entry` of `document`'s store decodes to, or `None` where it is no stream this reader takes: a
/// certificate nobody here could read is not one that was lost.
fn value_of(document: &Document, entry: &Object, spent: &mut Spent) -> Option<Value> {
    let resolved = document.resolve(entry);
    let stream = resolved.as_stream()?;
    // not a repair: the store's own reading names a stream that will not decode.
    let decoded = document.decoded_within(stream, der::MAX_VALUE).ok()?;
    spent.decoded = spent.decoded.saturating_add(decoded.data.len());
    Some(sha2::Sha256::digest(&decoded.data).into())
}

/// The stores of a file's signed revisions beside the one it has now.
pub(super) struct Stores<'d> {
    current: &'d Document,
    /// The current store and what it cost, read once a signed revision with a store is met.
    now: Option<(Held, Spent)>,
    /// Where each stream looked at stands, so that one named in every revision is decoded once.
    looked_at: [BTreeSet<usize>; 3],
    /// What earlier stores held that the current one does not name where they had it.
    values: [BTreeSet<Value>; 3],
    records: BTreeMap<Vec<u8>, u8>,
    spent: Spent,
    cut: bool,
}

impl<'d> Stores<'d> {
    pub(super) fn beside(current: &'d Document) -> Self {
        Self {
            current,
            now: None,
            looked_at: Default::default(),
            values: Default::default(),
            records: BTreeMap::new(),
            spent: Spent::default(),
            cut: false,
        }
    }

    /// Takes in what the store of `revision` holds, a revision that is signed or stands after one that
    /// is.
    pub(super) fn look(&mut self, revision: &Document) {
        let was = held(revision, &mut self.spent);
        self.cut |= was.cut;
        if was.records.is_empty() && was.streams.iter().all(Vec::is_empty) {
            return;
        }
        let (now, _) = self.now.get_or_insert_with(|| {
            let mut spent = Spent::default();
            let mut now = held(self.current, &mut spent);
            for (streams, looked_at) in now.streams.iter_mut().zip(&mut self.looked_at) {
                looked_at.extend(streams.iter().map(|entry| entry.at));
                streams.sort_unstable_by_key(|entry| entry.at);
                streams.dedup_by_key(|entry| entry.at);
            }
            (now, spent)
        });
        for (key, says) in was.records {
            let says = says & !now.records.get(&key).copied().unwrap_or(0);
            if says != 0 {
                *self.records.entry(key).or_default() |= says;
            }
        }
        for ((streams, looked_at), values) in was
            .streams
            .iter()
            .zip(&mut self.looked_at)
            .zip(&mut self.values)
        {
            for entry in streams {
                if !looked_at.insert(entry.at) {
                    continue;
                }
                if self.spent.is_past_a_bound() {
                    self.cut = true;
                    return;
                }
                values.extend(value_of(revision, &entry.value, &mut self.spent));
            }
        }
    }

    /// What is lost. The current store is decoded only where an earlier one named something it does not
    /// name in the same place.
    pub(super) fn losses(mut self) -> StoreLosses {
        let lost = StoreLosses {
            cut: self.cut,
            ..StoreLosses::default()
        };
        let Some((now, mut spent)) = self.now else {
            return lost;
        };
        let mut is_cut = now.cut;
        for (streams, values) in now.streams.iter().zip(&mut self.values) {
            for entry in streams {
                if values.is_empty() {
                    break;
                }
                if spent.decoded >= MAX_STORE_BYTES {
                    is_cut = true;
                    break;
                }
                if let Some(value) = value_of(self.current, &entry.value, &mut spent) {
                    values.remove(&value);
                }
            }
        }
        let [certificates, revocation_lists, ocsp_responses] =
            self.values.map(|values| values.len());
        if is_cut {
            // The last revision is the current one, so what cut it cut that reading too.
            return StoreLosses {
                current_was_cut: true,
                ..StoreLosses::default()
            };
        }
        StoreLosses {
            certificates,
            revocation_lists,
            ocsp_responses,
            validation_information: self.records.len(),
            ..lost
        }
    }
}
