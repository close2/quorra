//! §14.3.3's entries stated anew, in the information dictionary and in §14.3.2's metadata packet
//! together.
//!
//! A file can say its title twice. The dictionary is the old place and the packet the new one, and
//! a program that changes one of them leaves a file with two titles. So there is **one writer for
//! both**, and everything that sets such an entry comes through it: the command-line transforms,
//! the document shown as a folder, and an edit in a window (ADRs 1473, 10837). It answers objects
//! and no bytes, because an edit in a window is saved beside other edits in one update.
//!
//! [`super::Information`] is the reading of the dictionary alone and [`crate::xmp`] that of the
//! packet; [`both_places`] puts the two beside each other, for a person to be asked which is right.

use std::collections::BTreeMap;

use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};
use pdf_syntax::{Document, Version, text_string};

use crate::{pdfua, xmp};

/// One entry of §14.3.3's document information dictionary, as a caller states it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InfoEntry {
    /// Table 349's key: `Title`, `Author`, `Subject`, `Keywords`, `Creator`, `Producer`,
    /// `CreationDate`, `ModDate` or `Trapped`.
    pub key: String,
    /// The value, or `None` for an entry the document shall no longer state.
    pub value: Option<String>,
}

/// Table 349's keys, in the table's own order.
///
/// The closed list this edit accepts: a key the table does not define is refused rather than
/// written, because §14.3.3 permits such a key and says nothing about what it would mean here,
/// and a file-system face that let a typo become an entry would be inventing metadata.
pub const INFORMATION_KEYS: [&str; 9] = [
    "Title",
    "Author",
    "Subject",
    "Keywords",
    "Creator",
    "Producer",
    "CreationDate",
    "ModDate",
    "Trapped",
];

/// Table 349's three names for `/Trapped`, which §14.3.3's row states are names and not
/// booleans: "This shall be the name True , not the boolean value true ."
const TRAPPED: [&str; 3] = ["True", "False", "Unknown"];

/// Why an entry is not stated.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum StatingError {
    /// The key is none of [`INFORMATION_KEYS`].
    #[error("{0:?} is not one of §14.3.3's Table 349 keys ({keys})", keys = INFORMATION_KEYS.join(", "))]
    Key(String),
    /// Not one of `/Trapped`'s three names.
    #[error(
        "Table 349 makes /Trapped \"a name object\" that is True, False or Unknown, and {0:?} is none of them"
    )]
    Trapped(String),
    /// Not a date §7.9.4 defines.
    #[error(
        "§7.9.4 makes a date \"a text string value containing no white-space, of the form\" \
         D:YYYYMMDDHHmmSSOHH'mm, each field within the range the clause gives it, and one \"may be \
         present but only if all of their preceding fields are also present\"; {0:?} is not one"
    )]
    Date(String),
    /// Not a BCP 47 language tag.
    #[error(
        "{0:?} is not a language tag: §14.9.2.2 makes a language identifier a BCP 47 tag, subtags of \
         one to eight letters or digits joined by hyphens"
    )]
    Language(String),
    /// `/ModDate` was to go from a document that states `/PieceInfo`.
    #[error(
        "§14.3.3's Table 349 makes /ModDate \"( Required if PieceInfo is present in the document \
         catalog dictionary; otherwise optional; PDF 1.1 )\", and this document's catalog states \
         /PieceInfo, so the date is not removed"
    )]
    DateRequired,
    /// A metadata packet could not be begun for a document that has none.
    #[error("a fresh XMP packet: {0}")]
    FreshPacket(xmp::WriteError),
}

/// How a document's trailer states its information dictionary.
///
/// Table 15 printed `/Info` as "( Optional; shall be an indirect reference )", and Errata
/// Collection 3's Issue #106 (approved) struck "; shall be an indirect reference": a trailer that
/// states the dictionary directly is a valid file (ADR 3719).
#[derive(Debug, Clone, PartialEq)]
pub enum Holder {
    /// The object that is the dictionary, whatever chain of references the trailer reaches it by.
    Indirect(ObjectId),
    /// The dictionary itself, written in the trailer.
    Direct(Dictionary),
}

impl Holder {
    /// The dictionary, resolved.
    #[must_use]
    pub fn dictionary(&self, document: &Document) -> Dictionary {
        match self {
            // not a repair: `stated` names only an object it read as a dictionary.
            Self::Indirect(id) => document
                .value_of(*id)
                .as_dict()
                .cloned()
                .unwrap_or_default(),
            Self::Direct(dict) => dict.clone(),
        }
    }
}

/// The information dictionary `document`'s trailer states, direct or indirect; `None` where it
/// states none, or names an object that is not a dictionary (§7.3.10 makes a reference to a
/// missing object a null, and a null states no dictionary).
#[must_use]
pub fn stated(document: &Document) -> Option<Holder> {
    match document.trailer().get("Info")? {
        Object::Reference(id) => {
            let (place, held) = document.place_of(*id);
            held.as_dict().is_some().then_some(Holder::Indirect(place))
        }
        Object::Dictionary(dict) => Some(Holder::Direct(dict.clone())),
        _ => None,
    }
}

/// Table 349's nine entries as the document states them, in [`INFORMATION_KEYS`]' order.
///
/// Each from the dictionary where the file keeps it there, and otherwise — for every key but the
/// two dates — from its counterpart in §14.3.2's packet, under the property `TABLE_349` names.
/// §14.3.1 is why the second source is needed: in a PDF 2.0 file every entry but the dates belongs
/// in the packet, so a reading of the dictionary alone would report a title the file states as
/// absent. §14.3.4 is why the dictionary is asked first: where both sources speak, "it is at the
/// discretion of the PDF processor how to use this data", and this writer keeps what both sources
/// say the same, so the order matters only for a producer's file whose sources disagree. The dates
/// are the dictionary's in every version and their packet spelling is ISO 8601's rather than
/// §7.9.4's, so a date the dictionary does not state is reported as not stated (ADR 1473).
///
/// `None` is an entry stated nowhere; `/Trapped` is spelled as its name, and only a name states it.
#[must_use]
pub fn stated_information(document: &Document) -> Vec<InfoEntry> {
    let info = document.get_key(document.trailer(), "Info");
    let dictionary = info.as_dict();
    let packet = xmp::Xmp::document(document).and_then(Result::ok);
    INFORMATION_KEYS
        .iter()
        .map(|key| {
            let held = dictionary.and_then(|dict| match document.get_key(dict, key) {
                // Table 349 makes `/Trapped` "a name object" and says so twice — "This shall be
                // the name True , not the boolean value true ." — so a string there states nothing.
                Object::String(bytes) if *key != "Trapped" => Some(text_string(&bytes)),
                Object::Name(name) if *key == "Trapped" => {
                    Some(String::from_utf8_lossy(name.as_bytes()).into_owned())
                }
                _ => None,
            });
            let value = held.or_else(|| {
                if *key == "CreationDate" || *key == "ModDate" {
                    return None;
                }
                let (_, namespace, _, local, _) =
                    TABLE_349.iter().find(|(name, ..)| name == key)?;
                packet
                    .as_ref()
                    .and_then(|packet| packet.text(namespace, local))
                    .map(str::to_owned)
            });
            InfoEntry {
                key: (*key).to_owned(),
                value,
            }
        })
        .collect()
}

/// One entry as the two places say it: the dictionary, and the packet's counterpart that
/// [`TABLE_349`] names. An empty value states nothing, so it is `None` here.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BothPlaces {
    /// What the information dictionary says.
    pub dictionary: Option<String>,
    /// What the metadata packet says; the items of a list, such as several authors, joined by
    /// semicolons.
    pub packet: Option<String>,
}

impl BothPlaces {
    /// Whether both say something and not the same, so that a person is to be asked which is right.
    ///
    /// Names of authors are compared one by one, because the dictionary holds them in one string and
    /// the packet in a list, and producers join them with commas, semicolons or *and*.
    #[must_use]
    pub fn differ(&self) -> bool {
        let words = |text: &str| -> Vec<String> {
            text.replace(" and ", ";")
                .split([',', ';'])
                .map(|name| name.split_whitespace().collect::<Vec<_>>().join(" "))
                .filter(|name| !name.is_empty())
                .collect()
        };
        match (&self.dictionary, &self.packet) {
            (Some(one), Some(other)) => words(one) != words(other),
            _ => false,
        }
    }

    /// The one value a reader shows: the dictionary's, and the packet's where that says nothing
    /// ([`stated_information`]).
    #[must_use]
    pub fn shown(&self) -> Option<&str> {
        self.dictionary.as_deref().or(self.packet.as_deref())
    }
}

/// What both places say of `key`, one of [`INFORMATION_KEYS`] that is a text: the dictionary read
/// from `document`, and `packet` its metadata packet as [`xmp::Xmp::document`] read it.
#[must_use]
pub fn both_places(document: &Document, packet: Option<&xmp::Xmp>, key: &str) -> BothPlaces {
    let filled = |text: String| (!text.trim().is_empty()).then_some(text);
    let dictionary = stated(document).and_then(|holder| {
        match document.get_key(&holder.dictionary(document), key) {
            Object::String(bytes) => filled(text_string(&bytes)),
            _ => None,
        }
    });
    BothPlaces {
        dictionary,
        packet: packet.and_then(|packet| said_by_the_packet(packet, key)),
    }
}

/// What a metadata packet says of `key`, one of [`INFORMATION_KEYS`], the items of a list joined by
/// semicolons; `None` where it says nothing.
#[must_use]
pub fn said_by_the_packet(packet: &xmp::Xmp, key: &str) -> Option<String> {
    let (_, namespace, _, local, form) = TABLE_349.iter().find(|(name, ..)| *name == key)?;
    let said = match (form, packet.items(namespace, local)) {
        (xmp::Form::Ordered, Some(items)) => items.join("; "),
        _ => packet.text(namespace, local)?.to_owned(),
    };
    (!said.trim().is_empty()).then_some(said)
}

/// What is to be stated, and what is to go.
#[derive(Debug, Clone, Copy, Default)]
pub struct Wanted<'a> {
    /// One per key a caller states; no value removes the entry from both places. A key
    /// [`INFORMATION_KEYS`] does not hold may only be removed: §14.3.3 lets a file state one, and says
    /// nothing of what it would mean here.
    pub entries: &'a [InfoEntry],
    /// The language the values are written in, where the person named it.
    pub language: Option<&'a str>,
    /// Properties to take out of the packet that are no counterpart of an entry.
    pub taken_out: &'a [xmp::Name],
    /// Whether an entry both places state is written although it says what a reader is shown
    /// already: the answer of a person who was asked which of two is right. Without it, restating
    /// every entry one read changes nothing.
    pub settles: bool,
}

/// What a statement comes to beside the objects it replaced.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stated {
    /// The keys whose entries changed.
    pub changed: Vec<String>,
    /// What the update's own trailer has to name: `/Info`, where the dictionary became an object.
    pub additions: Dictionary,
    /// What the change does that keeps no PDF/UA claim ([`pdfua::settle_update`]).
    pub unshown: Vec<pdfua::Unshown>,
    /// What a caller is told.
    pub notes: Vec<Note>,
}

/// Something a caller is told of a statement that was made.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Note {
    /// The entry is in the packet and no longer in the dictionary.
    #[error(
        "§14.3.1 deprecates /{0} in a PDF 2.0 file's document information dictionary, so it is \
         written into §14.3.2's metadata packet alone"
    )]
    PacketAlone(String),
    /// The catalog names something that is no metadata stream.
    #[error(
        "the catalog's /Metadata names object {0}, which is not §14.3.2's stream, so §14.3.3's \
         entries are written into the dictionary alone"
    )]
    NoStream(u32),
    /// The packet's stream does not decode.
    #[error(
        "§14.3.2's metadata stream could not be decoded, so §14.3.3's entries are written into the \
         dictionary alone and the two may now disagree"
    )]
    Undecoded,
    /// The packet cannot be edited in place.
    #[error(
        "§14.3.2's metadata packet could not be edited in place ({0}), so §14.3.3's entries are \
         written into the dictionary alone and the two may now disagree"
    )]
    Uneditable(xmp::WriteError),
    /// No catalog to name a new packet in.
    #[error(
        "the trailer's /Root is not an indirect reference, so the catalog cannot be given §14.3.2's \
         metadata stream and §14.3.3's entries are written into the dictionary, which §14.3.1 \
         deprecates in PDF 2.0"
    )]
    NoRoot,
}

/// `wanted`, as objects for one of §7.5.6's updates: put into `replacements`, over what that update
/// already holds of the same objects, with each new object numbered from `next`.
///
/// Where each entry goes is [`deprecated_in`]'s answer: in a PDF 2.0 file everything but the two
/// dates goes into the packet alone and leaves the dictionary, and in an earlier one both state
/// it. §14.3.4 is why a packet the document already holds is restated whatever the version: "\[w]hen
/// writing the time and date of the most recent modification, typically when an existing document
/// has been modified, a PDF processor shall ensure that the data in the document information
/// dictionary and the document level metadata stream -if both are written -are fully equivalent",
/// and a packet still naming the old title beside a dictionary naming the new one is the same
/// disagreement about another entry (ADR 1473).
///
/// # Errors
///
/// [`StatingError`], before anything is replaced but for [`StatingError::FreshPacket`].
pub fn state(
    document: &Document,
    wanted: Wanted<'_>,
    next: &mut u32,
    replacements: &mut BTreeMap<ObjectId, Object>,
) -> Result<Stated, StatingError> {
    for entry in wanted.entries {
        if entry.value.is_some() || INFORMATION_KEYS.contains(&entry.key.as_str()) {
            validate(entry)?;
        }
    }
    if let Some(language) = wanted.language {
        language_tag(language)?;
    }
    keeps_the_required_date(document, wanted.entries)?;
    let version = document.version();
    let mut said = Stated::default();
    let changes = changes(document, wanted);
    if changes.is_empty() && wanted.taken_out.is_empty() {
        return Ok(said);
    }

    let packet_written = restate_metadata(
        document,
        (&changes, wanted),
        next,
        replacements,
        &mut said.notes,
    )?;

    // An entry PDF 2.0 deprecates leaves the dictionary where the packet now states it; where the
    // packet could not be written it stays, because a deprecated home is still a home and the
    // operator's value is not to be lost (the note above says which).
    let mut dictionary_entries: Vec<InfoEntry> = Vec::with_capacity(changes.len());
    for entry in &changes {
        if packet_written && deprecated_in(version, &entry.key) {
            if entry.value.is_some() {
                said.notes.push(Note::PacketAlone(entry.key.clone()));
            }
            dictionary_entries.push(InfoEntry {
                key: entry.key.clone(),
                value: None,
            });
        } else {
            dictionary_entries.push(entry.clone());
        }
    }
    if !dictionary_entries.is_empty() {
        state_in_the_dictionary(
            document,
            &dictionary_entries,
            next,
            replacements,
            &mut said.additions,
        );
    }

    // ISO 14289-1 section 7.1 and ISO 14289-2 section 8.11.1 require `dc:title`, and an entry
    // that states no title, or an empty one, removes it from the packet (`restated_packet`). The
    // title stays the person's to remove; the claim that needs it goes with it (2505-P05).
    let title = changes.iter().find(|entry| entry.key == "Title");
    let removed = |entry: &InfoEntry| {
        entry
            .value
            .as_deref()
            .is_none_or(|title| title.trim().is_empty())
    };
    // A title set where the catalog states no `/Lang` is text whose language nothing determines:
    // the packet writes it as `x-default`, and the person's words are in a language this program
    // cannot name (ISO 14289-1 section 7.2, ADR 4582) — unless the person named it, and then the
    // packet states it beside `x-default` (ADR 4603).
    match title.filter(|_| packet_written) {
        Some(title) if removed(title) => said.unshown.push(pdfua::Unshown::TitleRemoved),
        Some(_) if wanted.language.is_none() && pdfua::language_undetermined(document) => {
            said.unshown.push(pdfua::Unshown::LanguageUndetermined);
        }
        _ => {}
    }
    said.changed = changes.into_iter().map(|entry| entry.key).collect();
    Ok(said)
}

/// The entries of `wanted` that change what the document says.
///
/// Only an entry that does is an edit, read the way [`stated_information`] reads it: a value equal to
/// what is stated, or a removal of an entry stated nowhere, touches neither place — so a caller that
/// restates every entry it read (`pdf-vfs`'s `meta/info.json`, written whole) changes nothing. Where
/// the statement settles which of two is right, the value one place holds already is still an edit
/// while the other holds another.
fn changes(document: &Document, wanted: Wanted<'_>) -> Vec<InfoEntry> {
    let now = stated_information(document);
    let packet = wanted
        .settles
        .then(|| xmp::Xmp::document(document).and_then(Result::ok))
        .flatten();
    wanted
        .entries
        .iter()
        .filter(|entry| {
            if !INFORMATION_KEYS.contains(&entry.key.as_str()) {
                return stated(document)
                    .is_some_and(|holder| holder.dictionary(document).get(&entry.key).is_some());
            }
            let held = now
                .iter()
                .find(|stated| stated.key == entry.key)
                .and_then(|stated| stated.value.as_deref());
            // Table 349 gives `/Trapped` a "Default value: Unknown", so an absent entry and an
            // `Unknown` one say the same thing and moving between them is no edit.
            let trapped = entry.key == "Trapped";
            let value = entry.value.as_deref().or(trapped.then_some("Unknown"));
            value != held.or(trapped.then_some("Unknown"))
                || wanted.settles && both_places(document, packet.as_ref(), &entry.key).differ()
        })
        .cloned()
        .collect()
}

/// The document information dictionary with `entries` set, put into `replacements`.
///
/// An indirect dictionary is replaced in its own object. A direct one, which Table 15 allows
/// ([`Holder`]), and a dictionary the document did not have, become an object of their own named by
/// the update's own trailer: §7.5.6's update adds objects and a trailer, and that is the shape it has
/// for a changed dictionary that had no number (ADR 3719). A document that had none and whose entries
/// all went into the packet gets none.
fn state_in_the_dictionary(
    document: &Document,
    entries: &[InfoEntry],
    next: &mut u32,
    replacements: &mut BTreeMap<ObjectId, Object>,
    additions: &mut Dictionary,
) {
    let holder = stated(document);
    let existing = holder.as_ref().map(|holder| match holder {
        // not a repair: a dictionary the update has not touched is the file's own.
        Holder::Indirect(id) => replacements
            .get(id)
            .and_then(Object::as_dict)
            .cloned()
            .unwrap_or_else(|| holder.dictionary(document)),
        Holder::Direct(dict) => dict.clone(),
    });
    let had_dictionary = existing.is_some();
    // not a repair: a file without the dictionary is given one, which §14.3.3 makes optional.
    let dict = information_dictionary(existing.unwrap_or_default(), entries);
    if let Some(Holder::Indirect(id)) = holder {
        replacements.insert(id, Object::Dictionary(dict));
    } else if had_dictionary || !dict.is_empty() {
        let id = numbered(next);
        replacements.insert(id, Object::Dictionary(dict));
        additions.insert(Name::new(&b"Info"[..]), Object::Reference(id));
    }
}

/// The next new object's number, taken.
fn numbered(next: &mut u32) -> ObjectId {
    let id = ObjectId {
        number: *next,
        generation: 0,
    };
    *next = next.saturating_add(1);
    id
}

/// Refuses to remove `/ModDate` from a document whose catalog states `/PieceInfo`.
///
/// ISO 32000-2 §14.3.3's Table 349 makes the entry conditional on the catalog:
///
/// > ( Required if PieceInfo is present in the document catalog dictionary; otherwise optional;
/// > PDF 1.1 )
///
/// and §14.5 is why: a page-piece dictionary's `/LastModified` is compared with it to tell
/// whether the private data is still current. A removal would publish a file that breaks the
/// `shall`, so it is declined by name; setting the date to another valid one stays an edit.
fn keeps_the_required_date(document: &Document, entries: &[InfoEntry]) -> Result<(), StatingError> {
    let removes = entries
        .iter()
        .any(|entry| entry.key == "ModDate" && entry.value.is_none());
    if !removes {
        return Ok(());
    }
    // §7.3.7 makes an entry whose value is null the same as an absent one.
    let pieces = document
        .catalog()
        .is_ok_and(|catalog| document.get_key(&catalog, "PieceInfo") != Object::Null);
    if pieces {
        return Err(StatingError::DateRequired);
    }
    Ok(())
}

/// §14.3.2's document-level packet restated for `entries` and rid of what `wanted` takes out,
/// answering whether it was written.
///
/// A packet the catalog already names is edited in place, as the object it is. Where there is
/// none, one is created only if the file needs it — a PDF 2.0 file stating an entry its
/// dictionary may no longer carry — and the catalog is rewritten to name it. Anything that stops
/// the packet being written is a [`Note`] naming why, and the caller then keeps the entries in the
/// dictionary.
fn restate_metadata(
    document: &Document,
    (entries, wanted): (&[InfoEntry], Wanted<'_>),
    next: &mut u32,
    replacements: &mut BTreeMap<ObjectId, Object>,
    notes: &mut Vec<Note>,
) -> Result<bool, StatingError> {
    let root = document
        .trailer()
        .get("Root")
        .and_then(Object::as_reference)
        .map(|root| document.place_of(root).0);
    let Ok(catalog) = document.catalog() else {
        return Ok(false);
    };
    // The catalog as the update has it so far.
    // not a repair: a catalog the update has not touched is the file's own.
    let catalog = root
        .and_then(|root| replacements.get(&root))
        .and_then(Object::as_dict)
        .cloned()
        .unwrap_or(catalog);
    let held = catalog.get("Metadata").and_then(Object::as_reference);
    if let Some(id) = held {
        let (id, resolved) = document.place_of(id);
        let Some(stream) = resolved.as_stream() else {
            notes.push(Note::NoStream(id.number));
            return Ok(false);
        };
        let Some(packet) = document.decoded_stream_data(stream) else {
            notes.push(Note::Undecoded);
            return Ok(false);
        };
        let restated = restated_packet(&packet, entries, wanted.language)
            .and_then(|packet| xmp::remove(&packet, wanted.taken_out));
        return match restated {
            Ok(restated) => {
                replacements.insert(id, pdfua::metadata_stream(&stream.dict, restated));
                Ok(true)
            }
            Err(error) => {
                notes.push(Note::Uneditable(error));
                Ok(false)
            }
        };
    }
    let needed = entries.iter().any(|entry| {
        INFORMATION_KEYS.contains(&entry.key.as_str())
            && deprecated_in(document.version(), &entry.key)
    });
    if !needed {
        return Ok(false);
    }
    let Some(root) = root else {
        notes.push(Note::NoRoot);
        return Ok(false);
    };
    let packet = restated_packet(&xmp::empty_packet(), entries, wanted.language)
        .map_err(StatingError::FreshPacket)?;
    let id = numbered(next);
    replacements.insert(id, pdfua::metadata_stream(&Dictionary::new(), packet));
    let mut catalog = catalog;
    catalog.insert(Name::new(&b"Metadata"[..]), Object::Reference(id));
    replacements.insert(root, Object::Dictionary(catalog));
    Ok(true)
}

/// `base` with Table 349's entries set to what `entries` state, and its other keys untouched.
///
/// **The one reading of Table 349's types**, shared with `merge`, which states a merged
/// document's entries rather than editing a document's own (ADR 1212). Table 349's `/Trapped`
/// is "a name object", and the table says so twice over: "This shall be the name True , not the
/// boolean value true ." Everything else in the table is a text string, which §14.3.3 states as
/// a `shall` for every key but the two dates — "the value associated with any such key shall be
/// a text string" — and which §7.9.4 states for those two as well ("A date shall be a text
/// string value"). A key the caller gives no value is an entry the document no longer states.
#[must_use]
pub fn information_dictionary(mut base: Dictionary, entries: &[InfoEntry]) -> Dictionary {
    for entry in entries {
        let key = Name::new(entry.key.as_bytes());
        match &entry.value {
            Some(value) if entry.key == "Trapped" => {
                base.insert(key, Object::Name(Name::new(value.as_bytes())));
            }
            Some(value) => {
                base.insert(key, text(value));
            }
            None => {
                base.remove(entry.key.as_str());
            }
        }
    }
    base
}

/// §14.3.3's Table 349, key by key, with the XMP property its own NOTE names and the shape the
/// XMP Specification's schema gives that property.
///
/// The property is the standard's: NOTE 1 names `dc:title` for `/Title`, NOTE 2 `dc:creator` for
/// `/Author`, NOTE 3 `dc:description` for `/Subject`, NOTE 4 `pdf:Keywords`, NOTE 5
/// `xmp:CreatorTool`, NOTE 6 `pdf:Producer`, NOTE 7 `xmp:CreateDate`, NOTE 8 `xmp:ModifyDate` and
/// NOTE 10 `pdf:Trapped`. **The shape is not a choice either**: ISO 19005-2 section 6.6.2.3.1
/// requires a property to use its predefined schema *as defined*, so a `dc:title` written as a
/// simple value would fail `metadata/properties-use-known-schemas` on the archive converter's
/// output — which is what `pdf_archive`'s predefined-schema table records and what its fixture
/// proves. §14.3.3's own EXAMPLE prints both container shapes. One table for the three writers
/// that state these entries — `archive`, `update` and `merge` — so that none of them can name an
/// entry's counterpart differently from the others.
pub const TABLE_349: &[(&str, &str, &str, &str, xmp::Form)] = &[
    ("Title", xmp::DC, "dc", "title", xmp::Form::Alternative),
    ("Author", xmp::DC, "dc", "creator", xmp::Form::Ordered),
    (
        "Subject",
        xmp::DC,
        "dc",
        "description",
        xmp::Form::Alternative,
    ),
    ("Keywords", xmp::PDF, "pdf", "Keywords", xmp::Form::Simple),
    ("Creator", xmp::XMP, "xmp", "CreatorTool", xmp::Form::Simple),
    ("Producer", xmp::PDF, "pdf", "Producer", xmp::Form::Simple),
    (
        "CreationDate",
        xmp::XMP,
        "xmp",
        "CreateDate",
        xmp::Form::Simple,
    ),
    ("ModDate", xmp::XMP, "xmp", "ModifyDate", xmp::Form::Simple),
    ("Trapped", xmp::PDF, "pdf", "Trapped", xmp::Form::Simple),
];

/// Whether a file of this version keeps this Table 349 entry out of the dictionary.
///
/// ISO 32000-2 §14.3.1 states the rule for PDF 2.0:
///
/// > Except for the CreationDate and ModDate entries, the use of the document information
/// > dictionary for document metadata is deprecated in PDF 2.0.
///
/// and §3.15 defines the word as "a part of ISO 32000 that should not be written into a PDF 2.0
/// document". So in a file that states 2.0 or later every entry but the two dates goes into
/// §14.3.2's packet alone — the clause's own words, "\[m]etadata streams are the preferred method
/// in PDF 2.0" — while a file of an earlier version, for which the dictionary is not deprecated,
/// states both and keeps them the same (ADR 1473).
#[must_use]
pub fn deprecated_in(version: Option<Version>, key: &str) -> bool {
    version.is_some_and(|version| version >= Version { major: 2, minor: 0 })
        && key != "CreationDate"
        && key != "ModDate"
}

/// `packet` with every entry's Table 349 counterpart stating what the entry states.
///
/// **Removed, then supplemented**, and both halves are needed. [`xmp::supplement`] is additive by
/// design — §14.3.4's rule for a processor that has *not* been asked to change a value — so a
/// property the packet already states would survive it, and the dictionary and the packet would
/// then name two titles. What the operator states is the document's title now, so the packet's
/// old one is taken out first: the whole property, every language alternative of a `dc:title`
/// with it, since each of those is a rendering of the title being replaced. An entry stated with
/// no value is removed and nothing is written in its place. Every other byte of the packet
/// crosses unchanged, which is what both functions promise.
///
/// Every caller has held a date to §7.9.4 through [`validate`] first, so each one here is a date
/// [`pdf_syntax::date::Date`] reads. A value it could not read would leave the packet's property
/// exactly as it stands, neither removed nor replaced, because a packet that lost its date to a
/// value nobody could write is a loss nobody asked for.
///
/// # Errors
///
/// [`xmp::WriteError`] where the packet cannot be edited in place, every variant of which leaves
/// it untouched.
pub fn restated_packet(
    packet: &[u8],
    entries: &[InfoEntry],
    language: Option<&str>,
) -> Result<Vec<u8>, xmp::WriteError> {
    let mut stated: Vec<xmp::Name> = Vec::new();
    let mut supplements: Vec<xmp::Supplement<'static>> = Vec::new();
    for entry in entries {
        let Some(&(_, namespace, prefix, local, form)) =
            TABLE_349.iter().find(|(key, ..)| *key == entry.key)
        else {
            continue;
        };
        let name = xmp::Name {
            namespace: namespace.to_owned(),
            local: local.to_owned(),
        };
        let Some(value) = entry.value.as_deref() else {
            stated.push(name);
            continue;
        };
        let value = if entry.key == "CreationDate" || entry.key == "ModDate" {
            match pdf_syntax::date::Date::parse(value) {
                Some(date) => xmp::spelled_date(&date),
                None => continue,
            }
        } else {
            value.to_owned()
        };
        stated.push(name);
        supplements.push(xmp::Supplement {
            namespace,
            prefix,
            local,
            value,
            form,
            language: language
                .filter(|_| form == xmp::Form::Alternative)
                .map(str::to_owned),
        });
    }
    let cleared = xmp::remove(packet, &stated)?;
    xmp::supplement(&cleared, &supplements)
}

/// Refuses a language that is not §14.9.2.2's language identifier.
///
/// ISO 32000-2 §14.9.2.2 makes the identifier a language tag as BCP 47 defines it, and ISO
/// 14289-2 section 8.4.4 asks the same of every `/Lang`. What is checked is the tag's shape —
/// subtags of one to eight letters or digits joined by hyphens, the first all letters — which
/// is what lets the value be written into XML and a PDF string without being misread; whether
/// a well-formed tag names a registered language is the registry's question, not a writer's.
///
/// # Errors
///
/// [`StatingError::Language`].
pub fn language_tag(language: &str) -> Result<(), StatingError> {
    if pdfua::is_language_tag(language) {
        Ok(())
    } else {
        Err(StatingError::Language(language.to_owned()))
    }
}

/// One entry held to Table 349, refused by name where it is not.
///
/// # Errors
///
/// [`StatingError`], naming what is wrong with the entry.
pub fn validate(entry: &InfoEntry) -> Result<(), StatingError> {
    if !INFORMATION_KEYS.contains(&entry.key.as_str()) {
        return Err(StatingError::Key(entry.key.clone()));
    }
    let Some(value) = entry.value.as_deref() else {
        return Ok(());
    };
    if entry.key == "Trapped" && !TRAPPED.contains(&value) {
        return Err(StatingError::Trapped(value.to_owned()));
    }
    if (entry.key == "CreationDate" || entry.key == "ModDate")
        && pdf_syntax::date::Date::parse(value).is_none()
    {
        return Err(StatingError::Date(value.to_owned()));
    }
    Ok(())
}

/// §7.9.2.2's text string, in the encoding that carries the characters `value` holds.
fn text(value: &str) -> Object {
    Object::String(text_string::encode_text_string(value).into())
}
