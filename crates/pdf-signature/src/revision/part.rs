//! What an admitted object names and cannot hold itself, admitted with it and by name.
//!
//! ISO 32000-2 has some entries of an admitted object be references: a signature field's `/Lock` and
//! `/SV` (Table 235), the stream of an attached file (Table 43's `/EF`) or of a sound (Table 188),
//! and §7.3.10 lets any other be one. The operation Table 257 permits is the same whether or not
//! the producer numbered what it wrote, so such an object is admitted where the one naming it is
//! (ADR 10434):
//!
//! - only an object the updates added, which the signed revision named nowhere;
//! - only one that is what the entry holds ([`Part::is`]), entry by entry, so that nothing else
//!   travels with it;
//! - standing as that part and as nothing else ([`super::claim::Claims::take_back`]).
//!
//! What an entry of an object names, and as what, is said once, by [`Place`]: the same answer places
//! the object here and takes it back there.

use std::collections::BTreeSet;

use pdf_syntax::{Dictionary, Object};

use super::claim::{Claim, Claims, Place, Stands, written};
use super::{
    Bucket, Evidence, Exercise, Kind, Operation, can_be_a_value, field_type, filling,
    is_another_annotation, name, named_in, steps,
};

/// What an entry holds that may be, or has to be, an object of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Part {
    /// A signature field lock dictionary (Table 236).
    Lock,
    /// A signature field seed value dictionary (Table 237).
    Seed,
    /// The value of a field that is no signature field: a name, a text string or stream, an array of
    /// strings (§12.7.5.2 to §12.7.5.4).
    Value,
    /// A text string or a text stream: a field's or an annotation's rich text (Tables 228 and
    /// 172), or a script (Table 221).
    Text,
    /// A file specification (Table 43).
    File,
    /// An embedded file stream (Table 44).
    FileData,
    /// A sound object (Table 305).
    Sound,
    /// An action dictionary (Table 196).
    Action,
    /// An annotation's additional-actions dictionary (Table 197).
    Triggers,
    /// Numbers, names, strings, and arrays and dictionaries of them.
    Plain,
}

/// Table 236's entries.
const LOCK: [&str; 4] = ["Type", "Action", "Fields", "P"];

/// Table 43's entries, but for `/Thumb`, which is a picture.
const FILE: [&str; 14] = [
    "Type",
    "FS",
    "F",
    "UF",
    "DOS",
    "Mac",
    "Unix",
    "ID",
    "V",
    "EF",
    "RF",
    "Desc",
    "CI",
    "AFRelationship",
];

/// Table 5's entries for a stream whose data is in it, and Table 44's.
const FILE_DATA: [&str; 7] = [
    "Type",
    "Subtype",
    "Params",
    "Length",
    "Filter",
    "DecodeParms",
    "DL",
];

/// Table 5's entries likewise, and Table 305's.
const SOUND: [&str; 11] = [
    "Type",
    "R",
    "C",
    "B",
    "E",
    "CO",
    "CP",
    "Length",
    "Filter",
    "DecodeParms",
    "DL",
];

/// Table 5's entries likewise.
const TEXT: [&str; 4] = ["Length", "Filter", "DecodeParms", "DL"];

/// The entries of such a stream that say how its data is read, and what an embedded file states of
/// itself: values, and no names a resource dictionary chose.
pub(super) const STREAM_ENTRIES: [&str; 5] = ["Length", "Filter", "DecodeParms", "DL", "Params"];

/// Table 197's triggers.
pub(super) const TRIGGERS: [&str; 10] = ["E", "X", "D", "U", "Fo", "Bl", "PO", "PC", "PV", "PI"];

/// The entries of an action that say what it acts on: a destination, another annotation or field, a
/// layer, an article, a page (Tables 202 to 222, 239 and 241).
pub(super) const WHAT_IS_ACTED_ON: [&str; 13] = [
    "D",
    "SD",
    "SE",
    "B",
    "T",
    "TA",
    "AN",
    "Annotation",
    "Fields",
    "State",
    "Dest",
    "P",
    "Parent",
];

impl Part {
    /// Whether `object` is this part: of its type, saying that it is nothing else, and stating the
    /// entries its table gives it and no other.
    ///
    /// Two tables let a dictionary hold more. §12.7.5.5 says that a seed value dictionary "may also
    /// include seed values for private entries belonging to multiple handlers", and the entries of an
    /// action are those of its type. What such an entry names is asked for itself, as
    /// [`Self::place`] has it.
    pub(super) fn is(self, object: &Object) -> bool {
        let states = |dict: &Dictionary, types: &[&str], entries: &[&str]| {
            says_it_is(dict, types)
                && dict
                    .iter()
                    .all(|(key, _)| named_in(entries, key.as_bytes()))
        };
        match (self, object) {
            (Self::Lock, Object::Dictionary(dict)) => {
                states(dict, &["SigFieldLock"], &LOCK) && dict.get("Action").is_some()
            }
            (Self::Seed, Object::Dictionary(dict)) => {
                says_it_is(dict, &["SV"]) && dict.get("Subtype").is_none()
            }
            (Self::Value, Object::Name(_) | Object::Array(_) | Object::String(_))
            | (Self::Text | Self::File, Object::String(_))
            | (
                Self::Plain,
                Object::Null
                | Object::Boolean(_)
                | Object::Integer(_)
                | Object::Real(_)
                | Object::Name(_)
                | Object::String(_)
                | Object::Array(_),
            ) => true,
            (Self::Value | Self::Text, Object::Stream(stream)) => states(&stream.dict, &[], &TEXT),
            (Self::File, Object::Dictionary(dict)) => {
                // "Filespec", and the name some producers write in its place.
                states(dict, &["Filespec", "F"], &FILE)
                    && ["F", "UF", "DOS", "Mac", "Unix"]
                        .iter()
                        .any(|named| dict.get(named).is_some())
            }
            (Self::FileData, Object::Stream(stream)) => {
                states(&stream.dict, &["EmbeddedFile"], &FILE_DATA)
            }
            (Self::Sound, Object::Stream(stream)) => {
                states(&stream.dict, &["Sound"], &SOUND) && stream.dict.get("R").is_some()
            }
            (Self::Action, Object::Dictionary(dict)) => {
                says_it_is(dict, &["Action"]) && name(dict, "S").is_some()
            }
            (Self::Triggers, Object::Dictionary(dict)) => states(dict, &[], &TRIGGERS),
            // A page is looked for by what it says, where a document's tree yields none (ADR 9957).
            (Self::Plain, Object::Dictionary(dict)) => {
                name(dict, "Type").as_deref() != Some("Page")
            }
            _ => false,
        }
    }

    /// The part that the entry `key` of an annotation holds (Tables 166, 172, 176, 187 and 188).
    pub(super) fn of_an_annotation(key: &[u8]) -> Option<Self> {
        match key {
            b"A" | b"PA" => Some(Self::Action),
            b"AA" => Some(Self::Triggers),
            b"RC" => Some(Self::Text),
            b"FS" | b"AF" => Some(Self::File),
            b"Sound" => Some(Self::Sound),
            _ => None,
        }
    }

    /// The part that the entry `key` of this part holds.
    pub(super) fn holds(self, key: &[u8]) -> Option<Self> {
        match self.place(key) {
            Place::Of(part) => Some(part),
            _ => None,
        }
    }

    /// Where an object stands that the entry `key` of a dictionary holding this part names.
    pub(super) fn place(self, key: &[u8]) -> Place {
        let plain = Place::Of(Self::Plain);
        match (self, key) {
            (Self::File, b"EF" | b"RF") => Place::Of(Self::FileData),
            (Self::Action, b"Next") | (Self::Triggers, _) => Place::Of(Self::Action),
            (Self::Action, b"JS") => Place::Of(Self::Text),
            (Self::Action, b"F") => Place::Of(Self::File),
            (Self::Action, b"Sound") => Place::Of(Self::Sound),
            (Self::Action, key) if named_in(&WHAT_IS_ACTED_ON, key) => Place::Beside,
            _ => plain,
        }
    }

    /// Where the references `value` holds stand, `value` being this part as an entry states it: a
    /// reference to the part, or the part or an array of them written there.
    pub(super) fn names(self, value: &Object, found: &mut Vec<(Place, Object)>) {
        steps::step();
        match value {
            Object::Reference(_) => found.push((Place::Of(self), value.clone())),
            Object::Array(several) => {
                for one in several.iter() {
                    self.names(one, found);
                }
            }
            Object::Dictionary(dict) => self.entries(dict, |_| true, found),
            _ => {}
        }
    }

    /// [`Self::names`] of the entries `asked` of `dict`, which holds this part.
    pub(super) fn entries(
        self,
        dict: &Dictionary,
        asked: impl Fn(&[u8]) -> bool,
        found: &mut Vec<(Place, Object)>,
    ) {
        for (key, value) in dict.iter().filter(|(key, _)| asked(key.as_bytes())) {
            match self.place(key.as_bytes()) {
                // `/EF` and `/RF` are dictionaries of the part, by the keys that name the file.
                Place::Of(Self::FileData) if self == Self::File => match value {
                    Object::Dictionary(files) => {
                        for (_, file) in files.iter() {
                            Self::FileData.names(file, found);
                        }
                    }
                    _ => found.push((Place::Elsewhere, value.clone())),
                },
                Place::Of(part) => part.names(value, found),
                place => found.push((place, value.clone())),
            }
        }
    }
}

/// Whether a `/Type`, where `dict` states one, is among `types`.
fn says_it_is(dict: &Dictionary, types: &[&str]) -> bool {
    match dict.get("Type") {
        None => true,
        Some(Object::Name(stated)) => named_in(types, stated.as_bytes()),
        Some(_) => false,
    }
}

/// How deep an appearance's streams lie: the `/AP` dictionary at 0, what one of its entries holds at
/// 1, and what an appearance subdictionary's does at 2 (§12.5.5).
const STREAMS: u8 = 2;

/// Whether `object`, `depth` levels into an `/AP` entry, is what §12.5.5 has there: a form
/// `XObject`, or above the last level a dictionary that holds nothing but such, by name.
///
/// Table 93 has a form's `/Type` optional and its `/Subtype` required; a stream that leaves out the
/// second is drawn by readers all the same, so only one that says it is something else is not one.
/// A null is an appearance that is not there (ADR 10440).
pub(super) fn is_an_appearance(object: &Object, depth: u8) -> bool {
    match object {
        Object::Null => true,
        Object::Stream(_) => depth > 0 && is_a_form(object),
        Object::Dictionary(entries) => {
            depth < STREAMS
                && entries.iter().all(|(_, entry)| {
                    steps::step();
                    match entry {
                        Object::Null | Object::Reference(_) => true,
                        Object::Dictionary(_) => is_an_appearance(entry, depth.saturating_add(1)),
                        _ => false,
                    }
                })
        }
        _ => false,
    }
}

/// Whether `object` is a form `XObject`, or a stream that does not say it is anything else.
pub(super) fn is_a_form(object: &Object) -> bool {
    let Object::Stream(stream) = object else {
        return false;
    };
    says_it_is(&stream.dict, &["XObject"])
        && match stream.dict.get("Subtype") {
            None => true,
            Some(stated) => matches!(stated, Object::Name(stated) if stated.as_bytes() == b"Form"),
        }
}

/// Places each unplaced object that the signed revision had as a [`Part`] of an annotation, or as a
/// field's value, and that an update wrote again as that or took away; and gives the fields whose
/// value it was.
///
/// Table 257's level 3 permits "annotation creation, deletion, and modification" and its level 2
/// "filling in forms", and neither is another operation where a producer numbered what the annotation
/// or the field holds (§7.3.10, ADR 10470). Every entry of the signed revision that names the object
/// has it be that part, so nothing else of the document changed with it. What an update names it by is
/// asked with every other name an update writes ([`Claims::take_back`]).
pub(super) fn place_what_stood(evidence: &Evidence<'_>, claims: &mut Claims) -> BTreeSet<u32> {
    let mut fields = BTreeSet::new();
    for number in claims.of_kind(Kind::Unclassified) {
        let (Some(&bucket), Some(ways)) = (evidence.buckets.get(&number), evidence.ways(number))
        else {
            continue;
        };
        let now = match bucket {
            Bucket::Removed => Object::Null,
            Bucket::Redefined if !evidence.is_out_of_reach(number) => evidence.after(number),
            _ => continue,
        };
        let is_a_value = ways.only_a_value();
        let of_a_value = if ways.says_the_value {
            Part::Plain
        } else {
            Part::Value
        };
        let Some(part) = ways.only_as_a_part().or(is_a_value.then_some(of_a_value)) else {
            continue;
        };
        if !part.is(&evidence.before(number)) || !(now.is_null() || part.is(&now)) {
            continue;
        }
        let holders = || evidence.reached.named_by(number);
        let (kind, operation) = if is_a_value {
            let is_filled = |field| {
                if part == Part::Plain {
                    says_the_value_of(evidence, number, field)
                } else {
                    can_be_a_value(evidence.current, &now)
                        && is_the_value_of(evidence, number, field)
                }
            };
            if !holders().all(is_filled) {
                continue;
            }
            fields.extend(holders());
            (Kind::FieldFilledIn, Operation::FormFilledIn)
        } else if bucket == Bucket::Removed
            && holders().all(|holder| evidence.buckets.get(&holder) == Some(&Bucket::Removed))
        {
            (Kind::Annotation, Operation::AnnotationDeleted)
        } else {
            (Kind::Annotation, Operation::AnnotationModified)
        };
        claims.place_object(
            number,
            Claim::standing(kind, Exercise::Did(operation), Stands::As(part)),
        );
    }
    fields
}

/// Whether object `number` is what the signed revision's object `field` states as its value, and that
/// one is a field and no signature field.
fn is_the_value_of(evidence: &Evidence<'_>, number: u32, field: u32) -> bool {
    steps::step();
    let Object::Dictionary(dict) = evidence.before(field) else {
        return false;
    };
    dict.get("V")
        .and_then(Object::as_reference)
        .is_some_and(|value| value.number == number)
        && !is_another_annotation(&dict)
        && field_type(evidence.signed, &dict).is_some_and(|kind| kind != "Sig")
}

/// Whether object `number` is what the signed revision's choice field `field` states as its `/I` or its
/// `/TI`, and either says of the value the field has now what filling it in writes there
/// ([`filling::is_filling`], ADR 11185).
fn says_the_value_of(evidence: &Evidence<'_>, number: u32, field: u32) -> bool {
    steps::step();
    let (Object::Dictionary(was), Object::Dictionary(now)) =
        (evidence.before(field), evidence.after(field))
    else {
        return false;
    };
    let names_it = |key: &&str| {
        was.get(key)
            .and_then(Object::as_reference)
            .is_some_and(|named| named.number == number)
    };
    let is_another_value =
        !evidence
            .fields_after
            .has_the_value_of(&now, &evidence.fields_before, &was);
    let moved = ["I", "TI"]
        .into_iter()
        .filter(names_it)
        .chain(is_another_value.then_some("V"))
        .map(str::as_bytes);
    !is_another_annotation(&was)
        && !is_another_annotation(&now)
        // An object that is the value as well is no index of an item.
        && !names_it(&"V")
        && field_type(evidence.signed, &was).as_deref() == Some("Ch")
        && filling::is_filling(evidence, "Ch", (&was, &now), moved)
}

/// Places each unplaced object that an admitted one names as a [`Part`] of itself, and what that
/// names in turn, as the change the naming one is.
///
/// Each object is entered once, from the first that names it; another use of it takes it back.
pub(super) fn place_the_parts(evidence: &Evidence<'_>, claims: &mut Claims) {
    let mut waiting: Vec<(u32, Claim)> = claims
        .objects()
        .filter(|(_, claim)| {
            matches!(claim.stands, Stands::InAList | Stands::As(_))
                && matches!(
                    claim.kind,
                    Kind::FieldFilledIn | Kind::Signing | Kind::Annotation
                )
        })
        .collect();
    let mut entered: BTreeSet<u32> = BTreeSet::new();
    while let Some((number, claim)) = waiting.pop() {
        for (place, value) in written(evidence, number, claim) {
            let (Place::Of(part), Object::Reference(id)) = (place, &value) else {
                continue;
            };
            let is_unplaced = claims
                .object(id.number)
                .is_some_and(|held| held.kind == Kind::Unclassified);
            if !is_unplaced
                || !evidence.is_new_to_the_document(id.number)
                || !part.is(&evidence.after(id.number))
                || !entered.insert(id.number)
            {
                continue;
            }
            let placed = Claim::standing(claim.kind, claim.exercise, Stands::As(part));
            claims.place_object(id.number, placed);
            waiting.push((id.number, placed));
        }
    }
}
