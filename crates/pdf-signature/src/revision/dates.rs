//! Whether an update said no more of the document than when it was last changed.
//!
//! A program that saves a filled form dates it: ISO 32000-2 §14.3.3 calls `/ModDate` "The date and
//! time the document was most recently modified", and Table 257 names no such change. The owner
//! admits the dates alone at levels 2 and 3 (`doc/questions/A2770`), so what else the information
//! dictionary and the document's metadata stream say is compared entry by entry and property by
//! property, and one that reads otherwise leaves the whole object what it was, a change no level
//! permits (ADR 10342).

use std::collections::BTreeSet;

use pdf_syntax::{Date, Dictionary, Document, Object, ObjectId, Stream};

use super::packet::{MOST_OCTETS, Packet};
use super::reach::Ways;
use super::{Bucket, Evidence, changed_keys, named_in, restated};

/// The entries of a stream's dictionary that say how its data is written, which is compared decoded
/// (Table 5).
const HOW_IT_IS_WRITTEN: [&str; 4] = ["Length", "Filter", "DecodeParms", "DL"];

/// What of the updates is a new date of the last change and nothing else.
#[derive(Debug, Default)]
pub(super) struct Dates {
    /// The changed objects that are the information dictionary or the document's metadata stream,
    /// and the object a new such stream's length is written in.
    pub(super) objects: BTreeSet<u32>,
    /// Whether the object the trailer's `/Info` now names is one of them.
    pub(super) information: bool,
    /// The stream the catalog's `/Metadata` now names, where it is one of them.
    pub(super) metadata: Option<u32>,
}

impl Dates {
    /// Judges both. Neither where the document now names one object as both: §14.3.2 has the metadata
    /// be a stream and Table 349's information is a dictionary, so whichever of them the object is,
    /// the other is gone with all it said (ADR 10356).
    pub(super) fn of(evidence: &Evidence<'_>) -> Self {
        let mut found = Self::default();
        let number = |id: ObjectId| id.number;
        let information_now = information_of(evidence.current).map(number);
        if information_now.is_some() && information_now == metadata_of(evidence.current).map(number)
        {
            return found;
        }
        if let Some(number) = information(evidence) {
            found.information = true;
            found.objects.insert(number);
        }
        if let Some((number, length)) = metadata(evidence) {
            found.metadata = Some(number);
            found.objects.insert(number);
            found.objects.extend(length);
        }
        found
    }
}

/// The object the trailer of `document` names as its information dictionary (Table 15).
fn information_of(document: &Document) -> Option<ObjectId> {
    document.trailer().get("Info")?.as_reference()
}

/// The object the catalog of `document` names as its metadata (Table 29).
fn metadata_of(document: &Document) -> Option<ObjectId> {
    document.catalog().ok()?.get("Metadata")?.as_reference()
}

/// Whether an update wrote the object `id` names, and neither state has any other use for it than
/// to say what the document is.
fn is_written_for_this(evidence: &Evidence<'_>, id: ObjectId) -> bool {
    let number = id.number;
    let is_written = matches!(
        evidence.buckets.get(&number),
        Some(Bucket::Added | Bucket::Redefined)
    );
    is_written
        && evidence.ways(number).is_none_or(Ways::only_the_properties)
        && !evidence.carries_the_update(number)
        && !evidence.named.elsewhere.contains(&number)
        && !evidence.named.in_the_store.contains(&number)
        && !evidence.named.arrays.contains_key(&number)
}

/// The information dictionary the trailer now names (Table 15), where an update wrote it and it says
/// what the signed revision's said but for `/ModDate`.
///
/// A signed revision that had none said nothing, and the first an update writes may then say a date
/// and nothing else.
fn information(evidence: &Evidence<'_>) -> Option<u32> {
    let before = evidence.signed.trailer().get("Info");
    let id = information_of(evidence.current)?;
    if !is_written_for_this(evidence, id) {
        return None;
    }
    let was = match before {
        None | Some(Object::Null) => Dictionary::default(),
        Some(Object::Reference(before)) => match evidence.signed.get(*before) {
            Object::Null => Dictionary::default(),
            Object::Dictionary(was) => was,
            _ => return None,
        },
        Some(_) => return None,
    };
    let Object::Dictionary(now) = evidence.current.get(id) else {
        return None;
    };
    let moved = changed_keys(&was, &now);
    if moved.is_empty() && before.and_then(Object::as_reference) == Some(id) {
        // Written again as it stood, which is no change at any level.
        return None;
    }
    let is_dated = moved.is_empty()
        || matches!(now.get("ModDate"), Some(Object::String(date)) if is_a_date(date));
    (is_dated && moved.iter().all(|key| named_in(&["ModDate"], key))).then_some(id.number)
}

/// Whether a string is §7.9.4's date and nothing besides, in the characters the clause spells one in.
fn is_a_date(string: &[u8]) -> bool {
    std::str::from_utf8(string).is_ok_and(|text| Date::parse(text).is_some())
}

/// The metadata stream the catalog now names (Table 29), where an update wrote it and it states what
/// the signed revision's stated but for the dates of the last change; and the object its length is
/// written in, where the update added one.
///
/// A signed revision that had none is no packet to compare with.
fn metadata(evidence: &Evidence<'_>) -> Option<(u32, Option<u32>)> {
    let (signed, current) = (evidence.signed, evidence.current);
    let (before, id) = (metadata_of(signed)?, metadata_of(current)?);
    if !is_written_for_this(evidence, id) {
        return None;
    }
    let (was, now) = (signed.get(before), current.get(id));
    if before == id && restated(&was, &now) {
        return None;
    }
    let (Object::Stream(was), Object::Stream(now)) = (&was, &now) else {
        return None;
    };
    let is_the_same_stream = changed_keys(&was.dict, &now.dict)
        .iter()
        .all(|key| named_in(&HOW_IT_IS_WRITTEN, key));
    if !is_the_same_stream || !packet(signed, was)?.is_dated_alone(&packet(current, now)?) {
        return None;
    }
    // An object nothing in the signed revision names, so that whatever else names it was written by
    // an update too and is judged where it stands.
    let length = now
        .dict
        .get("Length")
        .and_then(Object::as_reference)
        .map(|length| length.number)
        .filter(|&length| {
            evidence.buckets.get(&length) == Some(&Bucket::Added)
                && evidence.ways(length).is_none()
                && matches!(evidence.after(length), Object::Integer(_))
        });
    Some((id.number, length))
}

/// The packet a stream of `document` holds; `None` where its data is in another file, was not all
/// decoded, or is no packet this follows.
fn packet(document: &Document, stream: &Stream) -> Option<Packet> {
    if stream.decryption_failed || stream.dict.get("F").is_some() {
        return None;
    }
    let decoded = document.decoded_within(stream, MOST_OCTETS).ok()?;
    if decoded.damage.is_some() {
        return None;
    }
    Packet::read(&decoded.data)
}
