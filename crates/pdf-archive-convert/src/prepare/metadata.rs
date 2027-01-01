//! The metadata family of the preparations: the XMP packets a conversion edits, replaces or
//! writes fresh, the identification schema, the extension schemas that describe a property, the
//! document information dictionary moved into the packet, and the deprecated attributes cut out
//! of a packet's header.
//!
//! They are one family because each edits the same bytes, the document's XMP, in a fixed order —
//! the header cut first, then the properties, then the packet written — so a writer that runs
//! later starts from what the earlier ones left. Most of the rows they serve are
//! `decision/metadata`'s, section 6 of `doc/pdfa-blocking-issues.md`; the document information
//! dictionary's are `file-structure/` rows whose remedy is that packet.

use super::super::config::{UNMAPPED_NEEDS_A_NAMESPACE, Unmapped};
use super::super::decision::Because;
use super::super::sites;
use super::text_bytes::{self, LeftOff};
use super::{
    Cleaned, Fresh, NO_CATALOG, NO_SPARE_OBJECT, NOT_A_PACKET, NOT_ASKED_FOR, SCHEMA_REQUIREMENT,
    Spare, same_value,
};
use pdf_archive::{Flavour, Level, Target};
use pdf_archive::{MisusedProperty, Outcome};
use pdf_model::xmp::{self, Name as XmpName, Schema};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};
use pdf_transform::json::Value;
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

// §14.3.3's Table 349, key by key, shared with the `update` and `merge` verbs so that the three
// writers cannot name an entry's XMP counterpart two ways.
use pdf_transform::update::TABLE_349;

mod named_types;
use named_types::NamedType;

/// The action this conversion records in `xmpMM:History` when it writes the `/DefaultCMYK`.
///
/// `doc/questions/A48` allows the construction on two conditions, and this is the second of them:
/// the clause is named in the file's own provenance, so that a later reader knows precisely which
/// approximation was applied and can undo the interpretation. ISO 19005-2 section 6.6.6 asks a
/// recorded action for what was done, with what, and when; ISO 19005-4 section 6.7.5 asks for two
/// of the three. All three are written, which answers both.
pub(crate) const DEFAULT_CMYK_ACTION: &str = "converted";

/// The action this conversion records in `xmpMM:History` when it removes a property.
///
/// `doc/pdf-a-conversion-limits.md` section 4.2: every **Ask** writes one entry, and the entry is
/// the audit trail that makes the Asks defensible. A removed property is the one loss in this
/// verb that a reader of the output cannot see the shape of — a deleted key leaves no hole — so
/// the provenance is where the file itself says what it lost.
pub(crate) const REMOVED_PROPERTIES_ACTION: &str = "converted";

/// The action this conversion records in `xmpMM:History` when it departs from a requirement.
///
/// `doc/rfc/0007` section 4.7.3: a departure is recorded in the file itself, so the archive carries
/// the fact that it goes against the standard on purpose. The word is `converted`, like the other
/// recorded actions — ISO 19005-4 section 6.7.5's history records what a converter did — and the
/// parameters name the requirement, the predicate that narrowed the departure, and the operator's
/// stated reason, which section 4.7.2 requires and which is the whole of what makes a departure
/// something a reader of the archive can understand two years on.
pub(crate) const DEPARTED_ACTION: &str = "converted";

/// The action this conversion records in `xmpMM:History` when a tool derived an artefact.
///
/// `doc/questions/A55` makes the record one of the four terms the mode is offered on: the *archive*
/// carries the fact that part of it is derived rather than original, instead of that fact living
/// only in a report somebody may not have kept. The word is `converted`, like every other recorded
/// action here — ISO 19005-4 section 6.7.5's history records what a converter did — and the
/// parameters carry the owner's own sentence, *this is derived, not original*, with what was
/// derived, from what, and by which tool.
pub(crate) const DERIVED_ACTION: &str = "converted";

/// The action this conversion records in `xmpMM:History` for a fact the operator supplied.
///
/// `doc/rfc/0007` section 5b.1's obligation, which `supply` carries and the other four remedy kinds
/// do not: it is the one kind the converter cannot get wrong and the person can, so the file itself
/// records that a human rather than the document is the value's source.
pub(crate) const SUPPLIED_ACTION: &str = "converted";

/// The action this conversion records in `xmpMM:History` for a stream an operator's tool fetched.
///
/// `doc/adr/1209`. The rewrite writes the fetched bytes where the stream's own were, so nothing in
/// the file says afterwards that they came from outside it — which is exactly the fact a reader of
/// an archive is entitled to find in the archive. The word is `converted`, like every other
/// recorded action here.
pub(crate) const RESOLVED_ACTION: &str = "converted";

/// The action this conversion records in `xmpMM:History` when a page preserves content.
///
/// `doc/adr/1014` section 5's fifth bullet, which the amendment makes a condition of the
/// permission rather than a nicety: a page appended to keep content the target would otherwise
/// lose is a change to the document a reader of the archive is entitled to find in the archive.
/// The word is `converted`, like every other recorded action here.
pub(crate) const PRESERVED_ACTION: &str = "converted";

/// The action this conversion records in `xmpMM:History` when a file keeps content.
///
/// The other `preserve` mechanism's own entry, and the reason is `doc/rfc/0007` section 2.1's
/// rather than a permission's: the bytes are in the archive under a §7.9.6 name nothing else in
/// the document states, and a reader who has only the file is entitled to find that out from the
/// file. **Not a condition of the remedy**, which is where it differs from the page: nothing is
/// composed and nothing is invented, so there is no permission an unwritten record would void
/// (`doc/adr/1270`). The word is `converted`, like every other recorded action here.
pub(crate) const ATTACHED_ACTION: &str = "converted";

/// The action this conversion records in `xmpMM:History` when it removes a source's encryption.
///
/// `doc/pdf-a-mitigations.md` section 2's `preserve` beside the `discard`, and `doc/adr/1187` the
/// argument: an unencrypted archive cannot enforce §7.6.4.2's Table 22 flags, so what the producer
/// asserted about its reader goes into the file itself before the enforcement goes. The word is
/// `converted`, like every other recorded action here.
pub(crate) const DECRYPTED_ACTION: &str = "converted";

/// The action this conversion records in `xmpMM:History` when it removes the source's signatures
/// and the profile asked what each stated recorded there (ADR 9134). The word is
/// `converted`, like every other recorded action here.
pub(crate) const SIGNATURES_RECORDED_ACTION: &str = "converted";

/// The action this conversion records in `xmpMM:History` when it writes the structure it recovered.
///
/// `doc/adr/2502`: the source stated no page tree this program writes, the output states one, and
/// the file's own provenance says so rather than leaving the report the only place it is said.
/// The word is `converted`, like every other recorded action here.
pub(crate) const RECOVERED_ACTION: &str = "converted";

/// The action this conversion records in `xmpMM:History` when it writes the target's header over a
/// source whose header stated no version (`doc/adr/2558`).
pub(crate) const HEADER_ACTION: &str = "converted";

/// The action this conversion records in `xmpMM:History` when it embeds a substitute face.
///
/// ISO 19005-2 section 6.6.6's NOTE 1 and ISO 19005-4 section 6.7.5's NOTE both give font
/// substitution as an example of a converter action that changes a document's appearance and is
/// therefore to be recorded — which is `doc/pdf-a-conversion-limits.md` section 4.9's third
/// argument for the act being contemplated by the standard rather than merely not forbidden.
pub(crate) const SUBSTITUTED_FONTS_ACTION: &str = "converted";

/// The action this conversion records in `xmpMM:History` when it removes a transfer function.
///
/// `doc/adr/1964`: §10.5's function is data, so what the producer specified goes into the file
/// before the archive stops applying it. The word is `converted`, like every other recorded
/// action here.
pub(crate) const TRANSFER_REMOVED_ACTION: &str = "converted";

/// The action this conversion records in `xmpMM:History` when it writes `/Interpolate` false.
///
/// `doc/adr/2498`: the loss `image-smoothing` is named in the file as well as in the report. The
/// word is `converted`, like every other recorded action here.
pub(crate) const SMOOTHING_OFF_ACTION: &str = "converted";

/// The action this conversion records in `xmpMM:History` when it rebuilds the parent tree.
///
/// `doc/adr/2674`: the entries are the structure tree read backwards, and the history says how
/// many were written. The word is `converted`, like every other recorded action here.
pub(crate) const PARENT_TREE_REBUILT_ACTION: &str = "converted";

/// The action this conversion records in `xmpMM:History` when it restates a TrueType font's `cmap`.
///
/// `doc/adr/2520`: the route this reader took is the file's statement from now on, and
/// `doc/questions/A48` makes the entry naming the clause the condition of that. The word is
/// `converted`, like every other recorded action here.
pub(crate) const CMAP_RESTATED_ACTION: &str = "converted";

/// The action this conversion records in `xmpMM:History` when it writes an absent
/// `/CIDToGIDMap` as `Identity`.
///
/// `doc/questions/A48`: an interpretation the standard defines is stated on condition that the
/// file's own history names the clause, and the entry says which of ADR 2246's default and ADR
/// 7157's reading of a silence it is. The word is `converted`, like every other recorded action
/// here.
pub(crate) const CID_TO_GID_IDENTITY_ACTION: &str = "converted";

/// The action this conversion records in `xmpMM:History` when it writes a font's maps as this
/// reader read them.
///
/// ADR 3570's restatement under `doc/questions/A48`'s condition: the entry names the clauses and
/// the objects written. The word is `converted`, like every other recorded action here.
pub(crate) const FONT_MAPS_AS_READ_ACTION: &str = "converted";

/// `stEvt:action` for the value types an extension schema container names after the property they
/// type (ADR 7030): the packet is converted, and the names are this converter's.
pub(crate) const NAMED_TYPES_ACTION: &str = "converted";

/// Why a packet's properties could not be removed from it.
const PACKET_NOT_CUTTABLE: &str = "this document states a metadata property in a predefined \
     schema that does not define it, and the packet it is in cannot be edited in place — so the \
     property cannot be removed without rewriting metadata its producer wrote. \
     doc/pdf-a-conversion-limits.md section 3.9 is the reading";

/// Why a property that survived the cut refuses the document.
const PROPERTY_NOT_CUT: &str = "a metadata property this conversion removed is still in the \
     packet afterwards, so the packet is half-edited rather than corrected, and a half-edited \
     packet is not written at all — doc/pdf-a-conversion-limits.md section 3.9";

/// Why a packet whose prefixes cannot be moved refuses the document.
const PACKET_NOT_RESPELLABLE: &str = "this document spells an extension schema container field \
     with a prefix other than the one ISO 19005-2 section 6.6.2.3.3's table requires, and the \
     packet it is in cannot be respelled in place: it is not one this tree can edit, or the \
     required prefix already means another namespace in the same packet, where taking it over \
     would change what names spelled with it mean";

/// Why a field still spelled or valued wrongly afterwards refuses the document.
const PREFIX_NOT_RESPELLED: &str = "an extension schema container field this conversion respelled \
     or restated is still reported afterwards, so the packet is half-edited rather than \
     corrected — and a half-edited packet is not written at all, which is the rule the property \
     removal beside it already follows";

/// The two spellings the two parts print for the identification schema's namespace.
///
/// ISO 19005-2 section 6.6.4 gives it with an `http` scheme and ISO 19005-4 section 6.7.3 with an
/// `https` one, which erratum #123 corrects to `http` (`pdf_archive::errata`). A conversion writes
/// the first for every target and **removes both**, because a property left behind under the other
/// spelling would be a second claim standing beside the one just written (`doc/adr/2051`).
const IDENTIFICATION_URIS: [&str; 2] = [
    "http://www.aiim.org/pdfa/ns/id/",
    "https://www.aiim.org/pdfa/ns/id/",
];

/// The prefix both parts make required for every property of the identification schema.
const IDENTIFICATION_PREFIX: &str = "pdfaid";

/// The publication year ISO 19005-4's own revision property names.
const REVISION_YEAR: &str = "2020";

/// A metadata stream's packet, as the bytes this module's editors start from.
///
/// They are the producer's bytes, except that a packet serialised in UTF-16 or UTF-32 is restated
/// in UTF-8 first. ISO 16684-1 section 7.1 names those three encodings as the ones a packet is
/// serialised in, so they spell one text, and restating it changes no property, value or
/// character. The file a conversion writes is one this converter produced, and ISO 32000-2
/// §14.3.2, as Errata Collection 3's Issue #296 corrects it, asks a producer to encode all XMP
/// metadata in PDF as UTF-8 (paraphrased, since the erratum's text is not in `doc/md/`;
/// `doc/adr/1004` holds its words). The editors in `pdf_model::xmp` change a packet's own bytes
/// and take UTF-8 only, which is why the restatement comes before every one of them.
///
/// The encoding is the one a leading byte-order mark names, read in the order `pdf_model::xmp`'s
/// reader reads it, so the text edited here is the text the validator judged. The mark is the
/// stream's signature rather than a character of the packet, and UTF-8 needs none, so it is not
/// carried; the header's `begin` attribute keeps its U+FEFF, which then signals UTF-8. An XML
/// declaration naming the encoding the mark names is respelled to name UTF-8 with the bytes, so it
/// stays true of them (ADR 6407). Bytes no such mark leads, that do not decode as their mark says,
/// or whose XML declaration names another encoding than their mark does, are returned as they are,
/// and an editor's own refusal is what meets them.
///
/// A header whose `begin` value is one NUL is then given U+FEFF there ([`begin_respelled`]), which
/// changes nothing of the data model either; a packet that is malformed for that one reason is
/// carried rather than replaced, and [`prepare_fresh_packets`] is where that is decided (ADR 6429).
pub(crate) fn producers_packet(document: &Document, stream: &Stream) -> Option<Vec<u8>> {
    let bytes = document.decoded_stream_data(stream)?;
    let restated = restated_in_utf8(&bytes).unwrap_or_else(|| bytes.to_vec());
    Some(begin_respelled(&restated).unwrap_or(restated))
}

/// `packet` with U+FEFF in UTF-8 as its `<?xpacket` header's `begin` value, where that value is
/// one NUL; `None` where the header states any other value or there is no header.
///
/// XML 1.0 admits no NUL anywhere in a document (its section 2.2), so such a packet is not
/// well-formed. The header is a processing instruction, which XML 1.0 section 2.6 passes to the
/// application rather than making it part of the document's character data, and ISO 16684-1
/// section 7.2 lets one stand wherever RDF/XML allows: no property, value or character of the
/// data model is in it, so the respelling changes none. U+FEFF is the value ISO 32000-2
/// §14.3.2's EXAMPLE writes, and it says what the bytes are: these are UTF-8, because the
/// restatement before this one leaves no packet in another encoding, and a NUL names none.
fn begin_respelled(packet: &[u8]) -> Option<Vec<u8>> {
    let window = packet.get(..HEADER_SCAN.min(packet.len()))?;
    let start = find(window, b"<?xpacket")?;
    let end = start.checked_add(find(window.get(start..)?, b"?>")?)?;
    let header = packet.get(start..end)?;
    // The attribute's range ends at its closing quotation mark, and the value runs from the first
    // mark after the equals sign to the next of the same kind, so a value that is one NUL is the
    // last three bytes of the range: a mark, the NUL and the same mark.
    let (_, after) = attribute_span(header, b"begin")?;
    let value = after.checked_sub(3)?;
    let &[opening, 0, closing] = header.get(value..after)? else {
        return None;
    };
    if opening != closing {
        return None;
    }
    let nul = start.checked_add(value)?.checked_add(1)?;
    let mut respelled = packet.get(..nul)?.to_vec();
    respelled.extend_from_slice("\u{feff}".as_bytes());
    respelled.extend_from_slice(packet.get(nul.checked_add(1)?..)?);
    Some(respelled)
}

/// Whether a packet's bytes break none of the three packet rules once [`producers_packet`] has
/// respelled its header's `begin` value, which is the condition the respelling answers them on.
///
/// Judged by `pdf_archive::packet_faults`, the rows' own judgement, so that a packet carried
/// respelled is one those rows pass; one the respelling would leave malformed or breaking the data
/// model is not passed over for it.
fn answered_by_respelling(bytes: &[u8]) -> bool {
    let restated = restated_in_utf8(bytes).unwrap_or_else(|| bytes.to_vec());
    begin_respelled(&restated).is_some_and(|packet| pdf_archive::packet_faults(&packet).is_empty())
}

/// [`producers_packet`]'s restatement: a packet in UTF-16 or UTF-32, by its mark, as UTF-8 bytes,
/// or `None` where no such mark leads, the code units do not decode, or the text opens with an XML
/// declaration naming another encoding than the mark's or UTF-8.
///
/// XML 1.0 makes it a fatal error for a document to be in another encoding than the one its
/// declaration names (its section 4.3.3), so the declaration describes the bytes: one naming the
/// mark's encoding is respelled to name UTF-8 with them, and is true of the restated packet as it
/// was of the producer's. The declaration is the document's prolog, which ISO 16684-1 section 7.1
/// leaves outside the serialisation, so no property, value or character changes. One naming yet
/// another encoding is false of the producer's bytes already, and respelling it would repair the
/// packet rather than restate it. Encoding names compare without regard to case, as section 4.3.3
/// says they do (ADR 6407).
fn restated_in_utf8(bytes: &[u8]) -> Option<Vec<u8>> {
    // UTF-32's little-endian mark begins with UTF-16's, so the four-byte marks are asked first.
    let (mut text, marked) = match bytes {
        [0xFF, 0xFE, 0x00, 0x00, rest @ ..] => (utf32(rest, u32::from_le_bytes)?, "UTF-32"),
        [0x00, 0x00, 0xFE, 0xFF, rest @ ..] => (utf32(rest, u32::from_be_bytes)?, "UTF-32"),
        [0xFF, 0xFE, rest @ ..] => (utf16(rest, u16::from_le_bytes)?, "UTF-16"),
        [0xFE, 0xFF, rest @ ..] => (utf16(rest, u16::from_be_bytes)?, "UTF-16"),
        _ => return None,
    };
    if let Some(name) = declared_encoding(&text) {
        let declared = text.get(name.clone())?;
        if declared.eq_ignore_ascii_case(marked) {
            text.replace_range(name, "UTF-8");
        } else if !declared.eq_ignore_ascii_case("UTF-8") {
            return None;
        }
    }
    Some(text.into_bytes())
}

/// Where the encoding declaration of the XML declaration `text` opens with names its encoding: the
/// name's byte range, between its quotes.
///
/// XML 1.0 puts the declaration first in a document. `<?xml-stylesheet` and the like are
/// processing instructions rather than the declaration, which is why white space has to follow
/// the target.
fn declared_encoding(text: &str) -> Option<std::ops::Range<usize>> {
    let opening = "<?xml";
    let (declaration, _) = text
        .strip_prefix(opening)
        .filter(|rest| rest.starts_with(|c: char| c.is_ascii_whitespace()))?
        .split_once("?>")?;
    let keyword = "encoding";
    let after = declaration.find(keyword)?.checked_add(keyword.len())?;
    let value = declaration
        .get(after..)?
        .trim_start()
        .strip_prefix('=')?
        .trim_start();
    let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let name = value.get(1..)?.split(quote).next()?;
    // `value` ends where the declaration does, so it starts its own length before that end; the
    // name starts after its quote. Every sum is an index into `text`, so none of them overflows.
    let start = opening
        .len()
        .checked_add(declaration.len())?
        .checked_sub(value.len())?
        .checked_add(1)?;
    Some(start..start.checked_add(name.len())?)
}

/// UTF-16 code units in one byte order, surrogate pairs joined.
fn utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> Option<String> {
    let (units, rest) = bytes.as_chunks::<2>();
    if !rest.is_empty() {
        return None;
    }
    char::decode_utf16(units.iter().copied().map(unit))
        .collect::<Result<String, _>>()
        .ok()
}

/// UTF-32 code units in one byte order.
fn utf32(bytes: &[u8], unit: fn([u8; 4]) -> u32) -> Option<String> {
    let (units, rest) = bytes.as_chunks::<4>();
    if !rest.is_empty() {
        return None;
    }
    units
        .iter()
        .map(|&quad| char::from_u32(unit(quad)))
        .collect()
}

/// Why a producer's XMP packet could not be given the identification schema.
const PACKET_NOT_EDITABLE: &str = "this document's XMP packet cannot be edited in place, so what \
     this conversion has to write there goes into a fresh packet, and the metadata its producer \
     wrote is kept or lost as the packet rows' own remedy says (metadata-packet)";

/// Whether the packet was refused because nothing can be written into the producer's own bytes,
/// which a fresh packet answers.
pub(super) fn not_editable(because: &Because) -> bool {
    because.sentence() == PACKET_NOT_EDITABLE
}

/// The row a packet no entry can be written into is answered at (ADR 9854): the replacement, the
/// page or the file that keeps the producer's packet and the loss of it are that row's.
pub(super) const PACKET_ROW: &str = "metadata/xmp-packets-well-formed";

/// The properties the identification schema states for one target.
///
/// ISO 19005-2 section 6.6.4 asks for a part number of 2 and a conformance level of A, B or U;
/// ISO 19005-4 section 6.7.3 asks for a part number of 4 and a revision year, and reserves a
/// conformance property for the two annexes — a file that is neither PDF/A-4e nor PDF/A-4f states
/// none at all. Part 4's printed table spells that property `pdfa:conformance` and erratum #123
/// corrects it to `pdfaid:conformance`, the prefix the subclause makes required and the one
/// `metadata/identification-schema-prefix` holds a file to — so `pdfaid` is what this writes.
fn identification_properties(target: Target) -> Vec<(&'static str, String)> {
    match target {
        Target::Two(level) => vec![
            ("part", "2".to_owned()),
            (
                "conformance",
                match level {
                    Level::A => "A",
                    Level::B => "B",
                    Level::U => "U",
                }
                .to_owned(),
            ),
        ],
        Target::Four(flavour) => {
            let mut out = vec![("part", "4".to_owned()), ("rev", REVISION_YEAR.to_owned())];
            match flavour {
                Flavour::Plain => {}
                Flavour::E => out.push(("conformance", "E".to_owned())),
                Flavour::F => out.push(("conformance", "F".to_owned())),
            }
            out
        }
    }
}

/// The namespace URI the target's own part states for the identification schema.
///
/// The same for both parts once erratum #123 is read: part 4's printed `https` is the error it
/// corrects, and the note it adds permits a reader to accept that spelling, not a writer to
/// produce it (`doc/adr/2051`).
const fn identification_uri(target: Target) -> &'static str {
    match target.part() {
        pdf_archive::Part::Two | pdf_archive::Part::Four => IDENTIFICATION_URIS[0],
    }
}

/// The packets a conversion is in a position to respell a container's prefixes in.
///
/// ISO 19005-2 section 6.6.2.3.3's four tables each name the prefix their fields are required to
/// be spelled with, and section 6.6.2.2 makes that the one place in an XMP packet where a prefix
/// is part of what is required rather than a convenience. So a field stated in the right namespace
/// with the wrong prefix is a *spelling* this converter can correct out of what the file already
/// holds — which is what separates it from the fields nothing in the file states.
#[derive(Debug)]
pub(crate) struct Respelled {
    /// The packet each metadata stream is to carry in place of the one it holds.
    pub(crate) packets: BTreeMap<ObjectId, Vec<u8>>,
    /// How many fields were respelled, for the report to count places by.
    pub(crate) fields: usize,
    /// The properties that went with a container missing a field the file states nowhere, where
    /// the catalogue's `discard` was prepared (`super::super::extension_container`).
    pub(crate) removed: Vec<MisusedProperty>,
    /// How many containers were discarded, each missing a field the file states nowhere.
    pub(crate) discarded: usize,
}

/// The metadata stream a conversion is in a position to write.
pub(crate) struct Metadata {
    /// The object the packet goes in, in the *source's* numbering.
    pub(crate) at: ObjectId,
    /// The stream this conversion adds, where the document had no packet to edit.
    pub(crate) written: Option<Object>,
    /// The packet, for the stream that carries it.
    pub(crate) packet: Vec<u8>,
}

/// Every metadata stream one metadata requirement was found to fail at.
///
/// The validator's own findings rather than a walk of this converter's, for
/// [`unicode_fonts`](super::font_rewrites::unicode_fonts)'s reason: which properties a predefined schema defines is `pdf_archive`'s
/// reading. **The list it names is capped**, so where the requirement failed at more places than
/// the list kept, the population is every metadata stream the validator walks
/// (`pdf_archive::metadata_streams`) — each caller asks `pdf_archive` about each packet again and
/// passes over one with nothing to do, so the wider population changes nothing but which packets
/// are reached (ADR 2295).
pub(super) fn schema_packets(
    document: &Document,
    input: &pdf_archive::Report,
    requirement: &str,
) -> Vec<ObjectId> {
    let failed: Vec<_> = input
        .failures()
        .filter(|judgement| judgement.id == requirement)
        .filter_map(|judgement| match &judgement.outcome {
            Outcome::Failed { places, total } => Some((places, *total)),
            _ => None,
        })
        .collect();
    if failed.iter().any(|(places, total)| *total > places.len()) {
        // A stream that does not decode is a fault of another row's (section 6.6.2.1's), which
        // the callers would refuse on as though this row had named it.
        return pdf_archive::metadata_streams(document)
            .into_iter()
            .filter(|id| match document.get(*id) {
                Object::Stream(stream) => document.decoded_stream_data(&stream).is_some(),
                _ => false,
            })
            .collect();
    }
    let mut out: Vec<ObjectId> = failed
        .into_iter()
        .flat_map(|(places, _)| places)
        .filter_map(|finding| finding.place.object)
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Takes every property a predefined schema does not define, and every property stated outside
/// the form its extension schema's description gives it, out of the packets that state them.
///
/// **Nothing is judged here.** `pdf_archive::properties_outside_their_schema` and
/// `properties_outside_their_description` are the same reading the requirement's own row is,
/// asked of one packet's bytes, so a property this cuts is exactly a property that row reported. What this decides is only whether the cut can be made at all — and
/// a packet left holding one afterwards refuses the document rather than leaving it half-edited,
/// which is `doc/pdf-a-conversion-limits.md` section 3.9's line.
#[expect(
    clippy::too_many_lines,
    reason = "one pass over each packet's misused properties, each restatement a guard and a \
              continue in the order they are tried; splitting it would scatter that order"
)]
pub(super) fn prepare_properties(
    document: &Document,
    input: &pdf_archive::Report,
    headers: Option<&Headers>,
    fresh: Option<&Fresh>,
) -> Result<Cleaned, Because> {
    // Section 6.6.2.3.2 lets the catalog's packet describe a schema for every stream, so its
    // descriptions type a property here as well, read as the header cut left them.
    let catalog_packet = document.catalog().ok().and_then(|catalog| {
        let at = catalog.get("Metadata").and_then(Object::as_reference)?;
        let Object::Stream(stream) = document.get(at) else {
            return None;
        };
        headers
            .and_then(|headers| headers.packet(at).cloned())
            .or_else(|| producers_packet(document, &stream))
    });
    let catalog = catalog_packet.as_deref();
    let mut packets = BTreeMap::new();
    let mut removed = Vec::new();
    let mut restated = Vec::new();
    let mut unordered = Vec::new();
    let mut dates = Vec::new();
    let mut pdf_dates = Vec::new();
    let mut spellings = Vec::new();
    let mut unwrapped = Vec::new();
    let mut replaced: usize = 0;
    for at in schema_packets(document, input, SCHEMA_REQUIREMENT) {
        // The fresh packet states no property at all, so there is nothing here to cut out of it
        // and the producer's own bytes are not what this stream will carry.
        if fresh.is_some_and(|fresh| fresh.packet(at).is_some()) {
            replaced = replaced.saturating_add(1);
            continue;
        }
        let Object::Stream(stream) = document.get(at) else {
            return Err(Because::NotBuiltYet(NOT_A_PACKET));
        };
        let Some(bytes) = producers_packet(document, &stream) else {
            return Err(Because::NotBuiltYet(NOT_A_PACKET));
        };
        // The header cut edited this packet already where it edited any, so the properties come
        // out of what that left rather than out of the producer's original.
        let bytes = headers
            .and_then(|headers| headers.packet(at).cloned())
            .unwrap_or(bytes);
        let misused = outside_their_schemas(&bytes, catalog_packet.as_deref());
        if misused.is_empty() {
            continue;
        }
        // An unordered array of one item where the schema defines an ordered one is the same
        // value written the other way, so it is restated rather than cut (ADR 4610); each
        // restatement is kept only where the property is no longer outside its schema after it.
        let mut bytes = bytes;
        for property in misused {
            let candidate = xmp::one_item_bag_as_seq(&bytes, &property.name)
                .map_err(|error| Because::not_built_yet_from(PACKET_NOT_CUTTABLE, error))?;
            if answers(&candidate, &bytes, &property.name, catalog) {
                bytes = candidate;
                restated.push(property);
                continue;
            }
            // The same restatement the other way (ADR 6029): an ordered array of at most one
            // item, where the schema defines an unordered one, has no order to lose, and ISO
            // 16684-1 section 6.3 gives an unordered array's order no meaning. Every statement of
            // the property is read first, because the rename reaches every `rdf:Seq` it holds.
            if holds_only_short_sequences(&bytes, &property.name) {
                let candidate = xmp::seq_as_bag(&bytes, &property.name)
                    .map_err(|error| Because::not_built_yet_from(PACKET_NOT_CUTTABLE, error))?;
                if answers(&candidate, &bytes, &property.name, catalog) {
                    bytes = candidate;
                    unordered.push(property);
                    continue;
                }
            }
            // An array of exactly one simple item, where the schema defines a simple value, is
            // that item's text in the form the schema defines (`doc/questions/A2229`, ADR 6197).
            if let Some(candidate) = one_item_as_its_item(&bytes, &property.name)?
                && answers(&candidate, &bytes, &property.name, catalog)
            {
                bytes = candidate;
                unwrapped.push(property);
                continue;
            }
            // A date whose difference from UTC alone is written in basic format beside an
            // extended date and time is the same instant with a colon between the difference's
            // hours and minutes (ADR 4717); an integer written `8.0`, or a truth value written
            // `false`, names one of its type's values in another spelling, as a simple value or as
            // an array's item (ADRs 6077 and 6374); a date in §7.9.4's grammar names the instant
            // that clause defines, written in ISO 8601 (ADR 6341).
            let zone = pdf_archive::iso_8601::zone_in_the_expressions_format;
            if let Some(candidate) = simple_value_restated(&bytes, &property.name, zone, catalog)? {
                bytes = candidate;
                dates.push(property);
            } else if let Some(candidate) = simple_value_restated(
                &bytes,
                &property.name,
                same_value::date_in_the_pdf_grammar,
                catalog,
            )? {
                bytes = candidate;
                pdf_dates.push(property);
            } else if let Some(candidate) = simple_value_restated(
                &bytes,
                &property.name,
                same_value::in_its_types_spelling,
                catalog,
            )? {
                bytes = candidate;
                spellings.push(property);
            } else if let Some(candidate) = array_items_restated(
                &bytes,
                &property.name,
                same_value::in_its_types_spelling,
                catalog,
            )? {
                bytes = candidate;
                spellings.push(property);
            }
        }
        let misused = outside_their_schemas(&bytes, catalog_packet.as_deref());
        if misused.is_empty() {
            packets.insert(at, bytes);
            continue;
        }
        let names: Vec<XmpName> = misused
            .iter()
            .map(|property| property.name.clone())
            .collect();
        let cut = xmp::remove(&bytes, &names)
            .map_err(|error| Because::not_built_yet_from(PACKET_NOT_CUTTABLE, error))?;
        // Read back rather than trusted: the writer says what it cut and the packet says what it
        // holds, and only the second of those is what a validator will see.
        if !outside_their_schemas(&cut, catalog_packet.as_deref()).is_empty() {
            return Err(Because::NotBuiltYet(PROPERTY_NOT_CUT));
        }
        packets.insert(at, cut);
        removed.extend(misused);
    }
    Ok(Cleaned {
        packets,
        removed,
        restated,
        unordered,
        dates,
        pdf_dates,
        spellings,
        unwrapped,
        replaced,
    })
}

/// `packet` with every simple value of `name` restated by `restate`, where that puts the property
/// inside its schema; nothing where it does not, so the property keeps the removal.
fn simple_value_restated(
    packet: &[u8],
    name: &XmpName,
    restate: fn(&str) -> Option<String>,
    catalog_packet: Option<&[u8]>,
) -> Result<Option<Vec<u8>>, Because> {
    let candidate = xmp::restate_simple_value(packet, name, restate)
        .map_err(|error| Because::not_built_yet_from(PACKET_NOT_CUTTABLE, error))?;
    Ok(answers(&candidate, packet, name, catalog_packet).then_some(candidate))
}

/// `packet` with every simple item of the array `name` holds restated by `restate`, where that
/// puts the property inside its schema; nothing where it does not. [`simple_value_restated`]'s
/// rule one level down: an array's items are values of the item type its schema gives them
/// (ADR 6374).
fn array_items_restated(
    packet: &[u8],
    name: &XmpName,
    restate: fn(&str) -> Option<String>,
    catalog_packet: Option<&[u8]>,
) -> Result<Option<Vec<u8>>, Because> {
    let candidate = xmp::restate_array_items(packet, name, restate)
        .map_err(|error| Because::not_built_yet_from(PACKET_NOT_CUTTABLE, error))?;
    Ok(answers(&candidate, packet, name, catalog_packet).then_some(candidate))
}

/// Whether a restated packet answers the requirement at `name`: it differs from the packet before
/// the restatement, and the read-back no longer finds that property outside its schema.
fn answers(candidate: &[u8], before: &[u8], name: &XmpName, catalog_packet: Option<&[u8]>) -> bool {
    candidate != before
        && !outside_their_schemas(candidate, catalog_packet)
            .iter()
            .any(|still| still.name == *name)
}

/// Whether every statement of `name` in `packet` is an ordered array of simple values holding one
/// item or none, which is what [`xmp::seq_as_bag`] may rename without dropping an order its
/// producer stated (ADR 6029).
///
/// A packet this cannot read answers no, and the property keeps the route every other misused
/// property takes.
fn holds_only_short_sequences(packet: &[u8], name: &XmpName) -> bool {
    let Ok(properties) = xmp::Xmp::parse_detail(packet) else {
        return false;
    };
    let mut statements = properties
        .iter()
        .filter(|property| property.name == *name)
        .peekable();
    statements.peek().is_some()
        && statements.all(|property| match &property.value {
            xmp::Detail::Seq(items) => {
                items.len() <= 1 && items.iter().all(|item| item.text().is_some())
            }
            _ => false,
        })
}

/// `packet` with `name` stated as the text of the one item its one statement holds, where that
/// statement is an `rdf:Seq`, `rdf:Bag` or `rdf:Alt` of exactly one simple item; nothing otherwise
/// (`doc/questions/A2229`, ADR 6197).
///
/// The item's text is the value the producer stated, and the array around it is the form the
/// schema does not define. An empty array and an array of two or more have no single value to
/// become. An `rdf:Alt`'s one item is taken only where it states no language, because a language
/// qualifier is something the producer said that a simple value written here would not carry. A
/// property stated twice is left, because the two statements would have to be made one.
///
/// [`xmp::remove`] takes the statement out by span and [`xmp::supplement`] states the property
/// again, under the prefix the packet spelled it with, in a description of its own. ISO 16684-1
/// gives the order of properties and their grouping into descriptions no meaning, so what moves is
/// the statement's place in the packet and nothing it says. The caller reads the result back.
fn one_item_as_its_item(packet: &[u8], name: &XmpName) -> Result<Option<Vec<u8>>, Because> {
    let Ok(properties) = xmp::Xmp::parse_detail(packet) else {
        return Ok(None);
    };
    let mut statements = properties.iter().filter(|property| property.name == *name);
    let (Some(statement), None) = (statements.next(), statements.next()) else {
        return Ok(None);
    };
    let text = match &statement.value {
        xmp::Detail::Seq(items) | xmp::Detail::Bag(items) => match items.as_slice() {
            [item] => item.text(),
            _ => None,
        },
        xmp::Detail::Alt(items) => match items.as_slice() {
            [(None, item)] => item.text(),
            _ => None,
        },
        _ => None,
    };
    let Some(text) = text else {
        return Ok(None);
    };
    let cut = xmp::remove(packet, std::slice::from_ref(name))
        .map_err(|error| Because::not_built_yet_from(PACKET_NOT_CUTTABLE, error))?;
    let restated = xmp::Supplement {
        namespace: &name.namespace,
        prefix: &statement.prefix,
        local: &name.local,
        value: text.to_owned(),
        form: xmp::Form::Simple,
        language: None,
    };
    // A value XML cannot carry, or a packet the writer cannot read once the statement is out,
    // leaves the property to the route every other misused property takes.
    Ok(xmp::supplement(&cut, &[restated]).ok())
}

/// Both halves of the requirement's reading, asked of one packet: the properties a predefined
/// schema does not define as stated, and those stated outside the form a description gives them.
fn outside_their_schemas(packet: &[u8], catalog_packet: Option<&[u8]>) -> Vec<MisusedProperty> {
    let mut misused = pdf_archive::properties_outside_their_schema(packet);
    misused.extend(pdf_archive::properties_outside_their_description(
        packet,
        catalog_packet,
    ));
    misused
}

/// The packets that gain a container describing the extension schemas they use.
#[derive(Debug, Default)]
pub(crate) struct SchemasDescribed {
    /// The packet each metadata stream is to carry in place of the one it holds.
    pub(crate) packets: BTreeMap<ObjectId, Vec<u8>>,
    /// Every schema described, for the report, in the order the packets state them.
    pub(crate) described: Vec<DescribedSchema>,
    /// Every property `undeterminable = "discard"` took out of a packet, which the report names
    /// as it names every other property a conversion removes (`doc/adr/1991`).
    pub(crate) cut: Vec<MisusedProperty>,
    /// Every metadata stream the requirement failed at whose packet section 6.6.2.1's replacement
    /// composes afresh, stating no schema at all: there the replacement is what meets the
    /// requirement, and nothing is described (`doc/adr/2442`).
    pub(crate) replaced: Vec<ObjectId>,
    /// Every metadata stream the requirement failed at whose properties needing a description an
    /// earlier editor's cut has already taken out, with that cut (ADR 8653).
    pub(crate) ended: Vec<(ObjectId, EndedBy)>,
    /// The `xmpMM:History` parameters naming every value type this conversion named, where it
    /// named one (ADR 7030).
    pub(crate) history: Option<String>,
}

impl SchemasDescribed {
    /// Whether every stream the requirement failed at was replaced and none described, so that
    /// the replacement's decision is the row's (`doc/adr/2442`).
    pub(crate) fn only_replaced(&self) -> bool {
        self.packets.is_empty() && !self.replaced.is_empty()
    }

    /// The cuts that took out every property the requirement failed at, where nothing was
    /// described or replaced: their decision is the row's (ADR 8653).
    pub(crate) fn only_ended(&self) -> Option<BTreeSet<EndedBy>> {
        only_ended(&self.packets, &self.replaced, &self.ended)
    }
}

/// The edit before a describing editor whose cut took out everything a stream needed described.
///
/// ISO 19005-2 section 6.6.2.3.2 and section 6.6.2.3.1's structure half are met at a stream that
/// states nothing needing a description, and an earlier editor's cut can make a stream such a
/// stream: section 6.6.2.3.3's discard takes the container *and* every property in a namespace it
/// described, so a property the incomplete container failed to describe leaves with it. There the
/// describing editor has nothing to write, and the row is met by the cut or not at all, so the cut's
/// decision is the row's — proceeding where the cut does, and refused by the cut's sentence where
/// it is refused (ADR 8653, as `doc/adr/2442` for the replacement).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum EndedBy {
    /// The removal of properties their schema does not admit, section 6.6.2.3.1's.
    Removal,
    /// The container's discard, section 6.6.2.3.3's.
    Discard,
    /// The extension schema description, which names a structure's value type and its fields
    /// (ADR 7030), so that no field is left for the structure half to describe.
    Description,
}

impl EndedBy {
    /// The requirements whose decided rows are the cut's decision.
    pub(crate) fn requirements(self) -> &'static [&'static str] {
        match self {
            Self::Removal => &[SCHEMA_REQUIREMENT],
            Self::Discard => &CONTAINER_REQUIREMENTS,
            Self::Description => &[super::SCHEMAS_REQUIREMENT],
        }
    }
}

/// The cuts of [`SchemasDescribed::only_ended`] and [`FieldsDescribed::only_ended`].
fn only_ended(
    packets: &BTreeMap<ObjectId, Vec<u8>>,
    replaced: &[ObjectId],
    ended: &[(ObjectId, EndedBy)],
) -> Option<BTreeSet<EndedBy>> {
    (packets.is_empty() && replaced.is_empty() && !ended.is_empty())
        .then(|| ended.iter().map(|(_, by)| *by).collect())
}

/// The packets as they stood before each cut that can end a stream's need of a description,
/// latest first, each with the cut that came after.
fn before_each_cut(edited: Edited<'_>) -> [(EndedBy, Edited<'_>); 3] {
    let before_the_description = Edited {
        described: None,
        fields: None,
        history: None,
        ..edited
    };
    let before_the_discard = Edited {
        respelled: None,
        ..before_the_description
    };
    let before_the_removal = Edited {
        cleaned: None,
        ..before_the_discard
    };
    [
        (EndedBy::Description, before_the_description),
        (EndedBy::Discard, before_the_discard),
        (EndedBy::Removal, before_the_removal),
    ]
}

/// Which earlier editor took out what one stream needed described, or `None` where it needed
/// nothing before any editor either.
///
/// Asked of the packet as each editor before the describing ones left it, latest first: the
/// first state in which `needs` holds is the one the next editor's cut ended. A stream that needed
/// nothing in the producer's own packet is one the capped population reached without the row
/// having failed there (ADR 2295), and has nothing to do.
fn ended_by(edited: Edited<'_>, needs: impl Fn(Edited<'_>) -> bool) -> Option<EndedBy> {
    before_each_cut(edited)
        .into_iter()
        .find(|(_, before)| needs(*before))
        .map(|(by, _)| by)
}

/// Why a requirement is refused where it failed and neither describing editor found anything to
/// describe, nor any cut that took it out.
///
/// Its own sentence rather than [`NOT_ASKED_FOR`]'s: the requirement did fail, and the validator's
/// row and the editor's reading of the same packet then disagree, which is a defect of this tree
/// to be named rather than a construction nobody asked for.
const NOTHING_FOUND_TO_DESCRIBE: &str = "the requirement failed, but no metadata stream's packet, \
     read as this conversion reads it before and after each of its edits, states anything \
     needing a description, so the validator's reading and the editor's disagree and nothing is \
     written";

/// One extension schema this conversion described, as the report names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DescribedSchema {
    /// The namespace URI, which is the packet's own.
    pub namespace: String,
    /// The prefix the packet spelled it with, which is the packet's own.
    pub prefix: String,
    /// Each property described: the local name and the value type its serialisation showed.
    pub properties: Vec<(String, String)>,
    /// Each custom value type a structure-valued property selects, named by this converter after
    /// the property (`doc/questions/A2332` item 2, ADR 7030).
    pub types: Vec<NamedType>,
}

impl DescribedSchema {
    /// One described schema as JSON.
    pub(crate) fn to_json(&self) -> Value {
        Value::Object(vec![
            ("namespace".to_owned(), Value::text(self.namespace.clone())),
            ("prefix".to_owned(), Value::text(self.prefix.clone())),
            (
                "properties".to_owned(),
                Value::Array(
                    self.properties
                        .iter()
                        .map(|(name, kind)| {
                            Value::Object(vec![
                                ("name".to_owned(), Value::text(name.clone())),
                                ("value_type".to_owned(), Value::text(kind.clone())),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "value_types".to_owned(),
                Value::Array(self.types.iter().map(named_json).collect()),
            ),
        ])
    }
}

/// One value type this converter named, as JSON.
fn named_json(named: &NamedType) -> Value {
    let fields = named
        .fields
        .iter()
        .map(|(name, kind)| {
            Value::Object(vec![
                ("name".to_owned(), Value::text(name.clone())),
                ("value_type".to_owned(), Value::text(kind.clone())),
            ])
        })
        .collect();
    Value::Object(vec![
        ("name".to_owned(), Value::text(named.name.clone())),
        ("named_by".to_owned(), Value::text(NAMED_BY.to_owned())),
        ("namespace".to_owned(), Value::text(named.namespace.clone())),
        ("prefix".to_owned(), Value::text(named.prefix.clone())),
        ("fields".to_owned(), Value::Array(fields)),
    ])
}

/// Who named a value type the report lists: this converter, after the property, since no file
/// states a type's name (ADR 7030).
const NAMED_BY: &str = "this converter, after the property or field it types; the packet states \
     the fields and no name";

/// The `pdfaType:description` of a value type this converter named, which no file states: the
/// shape is the producer's, the name the converter's, and nothing is said about a meaning nobody
/// recorded (ADR 1245's reading, ADR 7030).
const TYPE_DESCRIPTION: &str = "a structure this file's producer stated and described nowhere; its \
     fields are the packet's own, each typed by its serialisation, and its name is the converter's, \
     taken from the property or field it types, and says nothing about what it means";

/// The `pdfaField:description` of a field of a value type this converter named.
const NAMED_FIELD_DESCRIPTION: &str = "a field this file's producer stated in the structure, \
     described by the converter that archived it; its value type is the one its serialisation \
     shows, and nothing about what it means";

/// The `pdfaSchema:schema` field, which no file states.
///
/// ISO 19005-2 section 6.6.2.3.3's Table 3 makes the field required and calls it the schema's
/// human-readable name. A producer who embedded no description of their own schema stated no
/// name for it either, so what goes here is a sentence saying exactly that rather than a name
/// this converter made up for somebody else's schema (`doc/adr/1245`).
const SCHEMA_NAME: &str = "an extension schema this file uses, described by the converter that \
     archived it because the producer described it nowhere";

/// The `pdfaProperty:category` field, which no file states.
///
/// Table 4 admits two values, `internal` and `external`, and the difference is whether a
/// property's value is derived from the document's content. Nothing derived this one: it is a
/// value the producer put in the packet, and this converter computed none of it. So `external`
/// is the one of the two that is true of what happened, and it is also the conservative one — a
/// reader treating a property as external does not recompute it.
const CATEGORY: &str = "external";

/// The `pdfaProperty:description` field, which no file states.
///
/// Table 4 makes it required and asks what the property means. The file does not say, and
/// `doc/pdf-a-mitigations.md`'s entry is plain that a container written from a packet describes
/// *shape* rather than meaning — so this says so rather than claiming a meaning nobody recorded.
const PROPERTY_DESCRIPTION: &str = "stated by this file's producer, who recorded no description \
     of it; what this container states is the value type the packet's own serialisation shows, \
     and nothing about what the property means";

/// Why a schema holding a property of undeterminable type is not described.
const TYPE_NOT_DETERMINABLE: &str = "this packet states a property in an extension schema it \
     describes nowhere, and the property's value is a structure - so the value type a container \
     would have to name is a custom one whose own fields' types are no more in the file than its \
     name is. doc/pdf-a-mitigations.md's entry calls this the undeterminable case and gives the \
     operator two answers: answer the site with `undeterminable = \"discard\"`, which takes the \
     property out of the packet and describes the rest, or correct the source";

/// Why a structure-valued property of a schema the producer describes gains no named type.
const TYPES_INTO_DESCRIPTION: &str = "this packet states a structure-valued property its \
     schema's own description does not list; the value type it needs would be named into the \
     producer's description, which this conversion does not write (doc/adr/7030). Answer the site \
     with `undeterminable = \"discard\"`, which takes the property out of the packet and describes \
     the rest, or correct the source";

/// Why a packet whose own container cannot be extended is not given a second one.
const CONTAINER_ALREADY_THERE: &str = "this packet states an extension schema container that \
     does not describe every schema it uses, and not as the one pdfaExtension:schemas holding \
     one rdf:Bag that this conversion adds a schema's description to. A second container would \
     make the packet state pdfaExtension:schemas twice, which the XMP data model forbids - a \
     property name is unique within its packet — so the file is refused rather than made worse";

/// Why a packet that cannot be written into gains no container.
const CONTAINER_NOT_WRITTEN: &str = "this packet uses an extension schema it describes nowhere, \
     and the packet cannot be written into: it is not one this tree can edit by span";

/// Why a packet still missing a description after the container refuses the document.
const SCHEMA_STILL_UNDESCRIBED: &str = "an extension schema this conversion described is still \
     undescribed in the packet afterwards, so the packet is half-edited rather than corrected - \
     and a half-edited packet is not written at all, which is the rule the property removal \
     states";

/// Why a namespace the packet describes more than once, or in a form no item can be added to,
/// gains no property.
const DESCRIPTION_NOT_EXTENDED: &str = "this packet uses a property its schema's description does \
     not list, and the namespace is described more than once or in a form this conversion cannot \
     add an item to; a further description beside it would describe one namespace twice, so the \
     file is refused rather than made ambiguous";

/// `bytes` with `schemas` described: a namespace the packet describes already gains the
/// properties in that description (ADR 5942), and every other one is described in a container of
/// its own where the packet states none, and as items of the producer's own where it states one,
/// which a second container beside it would make a property the packet states twice — the XMP
/// data model forbids it (ADR 3339).
fn described(bytes: &[u8], schemas: &[xmp::SchemaDescription<'_>]) -> Result<Vec<u8>, Because> {
    let mut bytes = bytes.to_vec();
    let mut new = Vec::new();
    for schema in schemas {
        match xmp::describe_properties(&bytes, schema.namespace, schema.properties) {
            // The producer's own description gains properties and no value type: a type named
            // into it is not built, so a property needing one stays refused (ADR 7030).
            Ok(_) if !schema.value_types.is_empty() => {
                return Err(Because::NotBuiltYet(TYPES_INTO_DESCRIPTION));
            }
            Ok(written) => bytes = written,
            Err(xmp::WriteError::NoPlaceForAProperty { found: 0, .. }) => new.push(schema.clone()),
            Err(error @ xmp::WriteError::NoPlaceForAProperty { .. }) => {
                return Err(Because::not_built_yet_from(DESCRIPTION_NOT_EXTENDED, error));
            }
            Err(error) => return Err(Because::not_built_yet_from(CONTAINER_NOT_WRITTEN, error)),
        }
    }
    if new.is_empty() {
        return Ok(bytes);
    }
    let (bytes, schemas) = (bytes.as_slice(), new.as_slice());
    if states_a_container(bytes) {
        xmp::describe_into_container(bytes, schemas).map_err(|error| match error {
            xmp::WriteError::NoPlaceForASchema { .. } => {
                Because::not_built_yet_from(CONTAINER_ALREADY_THERE, error)
            }
            _ => Because::not_built_yet_from(CONTAINER_NOT_WRITTEN, error),
        })
    } else {
        xmp::describe(bytes, schemas)
            .map_err(|error| Because::not_built_yet_from(CONTAINER_NOT_WRITTEN, error))
    }
}

/// Writes a container for every extension schema a packet uses and describes nowhere.
///
/// **Nothing is judged here.** `pdf_archive::undescribed_schemas` is the same reading the
/// requirement's own row is, asked of one packet's bytes, so a schema this describes is exactly
/// one that row reported.
///
/// What this decides is the three fields ISO 19005-2 section 6.6.2.3.3 requires and no file
/// states — [`SCHEMA_NAME`], [`CATEGORY`] and [`PROPERTY_DESCRIPTION`] — each a fixed sentence
/// saying what it is, and each argued in `doc/adr/1245`. A property whose value type the
/// serialisation does not show stops the conversion unless the operator answered the site with
/// `undeterminable = "discard"`, in which case it is cut out of the packet and the rest
/// described.
pub(super) fn prepare_schema_descriptions(
    document: &Document,
    catalog: Option<&Dictionary>,
    failing: &[ObjectId],
    discard_undeterminable: bool,
    edited: Edited<'_>,
) -> Result<SchemasDescribed, Because> {
    let catalog_packet = document_packet(document, catalog, edited);
    let every = every_stated_property(document, edited);
    let mut out = SchemasDescribed::default();
    for at in pdf_archive::metadata_streams(document) {
        // A stream the fresh packet replaces carries no schema of the producer's, so nothing in it
        // is described; where the requirement failed there, the replacement meets it, and the
        // decision is the replacement's own (`doc/adr/2442`).
        if edited.fresh.is_some_and(|fresh| fresh.packet(at).is_some()) {
            if failing.contains(&at) {
                out.replaced.push(at);
            }
            continue;
        }
        let Object::Stream(stream) = document.get(at) else {
            return Err(Because::NotBuiltYet(NOT_A_PACKET));
        };
        let Some(bytes) = edited
            .packet(at)
            .or_else(|| producers_packet(document, &stream))
        else {
            return Err(Because::NotBuiltYet(NOT_A_PACKET));
        };
        let undescribed = pdf_archive::undescribed_schemas(&bytes, catalog_packet.as_deref());
        if undescribed.is_empty() {
            if failing.contains(&at)
                && let Some(by) = ended_by(edited, |before| {
                    needs_a_schema_described(document, catalog, (at, &stream), before)
                })
            {
                out.ended.push((at, by));
            }
            continue;
        }
        // A structure-valued property is given a value type named after it where the document's
        // instances state one shape (ADR 7030); only what that leaves undeterminable is cut or
        // refused.
        let named = named_structures(&every, &undescribed);
        let (bytes, undescribed) = if discard_undeterminable {
            out.cut
                .extend(undeterminable_properties(&undescribed, &named));
            cut_the_undeterminable(&bytes, undescribed, catalog_packet.as_deref(), &named)?
        } else {
            every_structure_named(&undescribed, &named)?;
            (bytes, undescribed)
        };
        if undescribed.is_empty() {
            out.packets.insert(at, bytes);
            continue;
        }
        let rows = described_rows(&undescribed, &named)?;
        let written = described_from_rows(&bytes, &rows)?;
        // Read back rather than trusted, which is `prepare_properties`'s rule: the writer says
        // what it described and the packet says what it holds, and only the second is what a
        // validator will see.
        if !pdf_archive::undescribed_schemas(&written, catalog_packet.as_deref()).is_empty() {
            return Err(Because::NotBuiltYet(SCHEMA_STILL_UNDESCRIBED));
        }
        out.packets.insert(at, written);
        out.described.extend(rows);
    }
    if out.packets.is_empty() && out.replaced.is_empty() && out.ended.is_empty() {
        return Err(Because::NotBuiltYet(NOTHING_FOUND_TO_DESCRIBE));
    }
    out.history = named_types_history(&out.described);
    Ok(out)
}

/// Whether one stream's packet, as `edited` leaves it, uses an extension schema nothing describes.
fn needs_a_schema_described(
    document: &Document,
    catalog: Option<&Dictionary>,
    (at, stream): (ObjectId, &Stream),
    edited: Edited<'_>,
) -> bool {
    let packet = edited
        .packet(at)
        .or_else(|| producers_packet(document, stream));
    let inherited = document_packet(document, catalog, edited);
    packet.is_some_and(|bytes| {
        !pdf_archive::undescribed_schemas(&bytes, inherited.as_deref()).is_empty()
    })
}

/// `bytes` with a container describing each of `rows`, written by [`described`].
fn described_from_rows(bytes: &[u8], rows: &[DescribedSchema]) -> Result<Vec<u8>, Because> {
    let properties: Vec<Vec<xmp::PropertyDescription<'_>>> = rows
        .iter()
        .map(|schema| {
            schema
                .properties
                .iter()
                .map(|(name, kind)| xmp::PropertyDescription {
                    name,
                    value_type: kind,
                    category: CATEGORY,
                    description: PROPERTY_DESCRIPTION,
                })
                .collect()
        })
        .collect();
    let fields: Vec<Vec<Vec<xmp::FieldDescription<'_>>>> = rows
        .iter()
        .map(|schema| schema.types.iter().map(named_fields).collect())
        .collect();
    let value_types: Vec<Vec<xmp::ValueTypeDescription<'_>>> = rows
        .iter()
        .zip(fields.iter())
        .map(|(schema, fields)| {
            schema
                .types
                .iter()
                .zip(fields.iter())
                .map(|(named, fields)| xmp::ValueTypeDescription {
                    name: &named.name,
                    namespace: &named.namespace,
                    prefix: &named.prefix,
                    description: TYPE_DESCRIPTION,
                    fields,
                })
                .collect()
        })
        .collect();
    let schemas: Vec<xmp::SchemaDescription<'_>> = rows
        .iter()
        .zip(properties.iter())
        .zip(value_types.iter())
        .map(
            |((schema, properties), value_types)| xmp::SchemaDescription {
                name: SCHEMA_NAME,
                namespace: &schema.namespace,
                prefix: &schema.prefix,
                properties,
                value_types,
            },
        )
        .collect();
    described(bytes, &schemas)
}

/// The report's row for each schema described: each property with its value type, the serialised
/// form ADR 1245 reads or the named type [`named_structures`] gave it, and the types named.
fn described_rows(
    undescribed: &[pdf_archive::UndescribedSchema],
    named: &Named,
) -> Result<Vec<DescribedSchema>, Because> {
    let mut rows = Vec::with_capacity(undescribed.len());
    for schema in undescribed {
        let mut properties = Vec::new();
        let mut types: Vec<NamedType> = Vec::new();
        for property in &schema.properties {
            let key = (schema.namespace.clone(), property.local.clone());
            if let Some(kind) = property.value_type {
                properties.push((property.local.clone(), kind.to_owned()));
            } else if let Some(Ok(typed)) = named.get(&key) {
                // A schema's types share one list (Table 2's `pdfaSchema:valueType`), so two
                // properties naming one type name are a collision, not two descriptions.
                if typed
                    .types
                    .iter()
                    .any(|kind| types.iter().any(|seen| seen.name == kind.name))
                {
                    return Err(Because::NotBuiltYet(named_types::NAME_TAKEN));
                }
                properties.push((property.local.clone(), typed.value_type.clone()));
                types.extend(typed.types.iter().cloned());
            }
        }
        rows.push(DescribedSchema {
            namespace: schema.namespace.clone(),
            prefix: schema.prefix.clone(),
            properties,
            types,
        });
    }
    Ok(rows)
}

/// The Table 6 description of each field of a type this converter named.
fn named_fields(named: &NamedType) -> Vec<xmp::FieldDescription<'_>> {
    named
        .fields
        .iter()
        .map(|(name, kind)| xmp::FieldDescription {
            type_name: &named.name,
            type_namespace: &named.namespace,
            name,
            value_type: kind,
            description: NAMED_FIELD_DESCRIPTION,
        })
        .collect()
}

/// What [`named_structures`] gives each structure-valued property.
type Named = BTreeMap<(String, String), Result<named_types::Typed, &'static str>>;

/// Refuses where a structure-valued property of `undescribed` was given no type, with the reason
/// it has none.
fn every_structure_named(
    undescribed: &[pdf_archive::UndescribedSchema],
    named: &Named,
) -> Result<(), Because> {
    for schema in undescribed {
        for property in &schema.properties {
            if property.value_type.is_some() {
                continue;
            }
            let key = (schema.namespace.clone(), property.local.clone());
            match named.get(&key) {
                Some(Ok(_)) => {}
                Some(Err(why)) => return Err(Because::NotBuiltYet(why)),
                None => return Err(Because::NotBuiltYet(TYPE_NOT_DETERMINABLE)),
            }
        }
    }
    Ok(())
}

/// Whether a structure-valued property was given a type it can be described with.
fn is_named(named: &Named, namespace: &str, local: &str) -> bool {
    named
        .get(&(namespace.to_owned(), local.to_owned()))
        .is_some_and(Result::is_ok)
}

/// Every property every metadata stream of the document states, in the packet this conversion
/// writes there, so that one name the converter gives describes one shape in the whole file
/// (ADR 7030): a reader that holds a custom type by its name across streams then reads the same
/// fields wherever it meets the name. A stream the fresh packet replaces, and a packet that does
/// not parse, state nothing here.
fn every_stated_property(document: &Document, edited: Edited<'_>) -> Vec<xmp::Property> {
    let mut every = Vec::new();
    for at in pdf_archive::metadata_streams(document) {
        if edited.fresh.is_some_and(|fresh| fresh.packet(at).is_some()) {
            continue;
        }
        let Object::Stream(stream) = document.get(at) else {
            continue;
        };
        let packet = edited
            .packet(at)
            .or_else(|| producers_packet(document, &stream));
        if let Some(Ok(properties)) = packet.map(|bytes| xmp::Xmp::parse_detail(&bytes)) {
            every.extend(properties);
        }
    }
    every
}

/// The value type each structure-valued property of `undescribed` is given over every instance
/// `properties` states, or why it has none, keyed by the property's namespace and local name
/// (ADR 7030).
fn named_structures(
    properties: &[xmp::Property],
    undescribed: &[pdf_archive::UndescribedSchema],
) -> Named {
    let mut named = BTreeMap::new();
    for schema in undescribed {
        for property in &schema.properties {
            if property.value_type.is_none() {
                named.insert(
                    (schema.namespace.clone(), property.local.clone()),
                    named_types::of(properties, &schema.namespace, &property.local),
                );
            }
        }
    }
    named
}

/// The `xmpMM:History` parameters naming each value type this conversion named, where any.
fn named_types_history(described: &[DescribedSchema]) -> Option<String> {
    let mut entries = Vec::new();
    for schema in described {
        for named in &schema.types {
            // One line per type and schema however many metadata streams describe it.
            let entry = format!("{} ({}:{})", named.name, schema.prefix, schema.namespace);
            if !entries.contains(&entry) {
                entries.push(entry);
            }
        }
    }
    (!entries.is_empty()).then(|| {
        format!(
            "extension schema value types named by this conversion after the property or field \
             each types, since the packet states their fields and no name: {} (doc/questions/A2332, \
             doc/adr/7030)",
            entries.join("; ")
        )
    })
}

/// The packets whose value types gain a description of the structure fields they state.
#[derive(Debug, Default)]
pub(crate) struct FieldsDescribed {
    /// The packet each metadata stream is to carry in place of the one it holds.
    pub(crate) packets: BTreeMap<ObjectId, Vec<u8>>,
    /// Every field described, for the report, in the order the packets state them.
    pub(crate) described: Vec<DescribedField>,
    /// Every metadata stream the requirement failed at whose packet section 6.6.2.1's replacement
    /// composes afresh, stating no value type at all: there the replacement is what meets the
    /// requirement, and nothing is described (`doc/adr/2455`).
    pub(crate) replaced: Vec<ObjectId>,
    /// Every metadata stream the requirement failed at whose undescribed fields an earlier
    /// editor has already taken out or described, with that editor (ADR 8653).
    pub(crate) ended: Vec<(ObjectId, EndedBy)>,
}

impl FieldsDescribed {
    /// Whether every stream the requirement failed at was replaced and none described, so that
    /// the replacement's decision is the row's (`doc/adr/2455`).
    pub(crate) fn only_replaced(&self) -> bool {
        self.packets.is_empty() && !self.replaced.is_empty()
    }

    /// The editors that ended every field the requirement failed at, where nothing was described
    /// or replaced: their decision is the row's (ADR 8653).
    pub(crate) fn only_ended(&self) -> Option<BTreeSet<EndedBy>> {
        only_ended(&self.packets, &self.replaced, &self.ended)
    }
}

/// One structure field this conversion described in its value type, as the report names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DescribedField {
    /// The value type's `pdfaType:type`, which is the packet's own.
    pub type_name: String,
    /// The value type's field namespace, which is the packet's own.
    pub namespace: String,
    /// The field's local name, which is the packet's own.
    pub name: String,
    /// The value type its serialisation showed.
    pub value_type: String,
    /// The `pdfaField:description` written: the operator's sentence where their
    /// `field-descriptions` names the field, and [`FIELD_DESCRIPTION`] otherwise.
    pub description: String,
    /// Whether [`Self::description`] is the operator's (`doc/adr/2082`).
    pub supplied: bool,
}

impl DescribedField {
    /// One described field as JSON.
    pub(crate) fn to_json(&self) -> Value {
        Value::Object(vec![
            ("type".to_owned(), Value::text(self.type_name.clone())),
            ("namespace".to_owned(), Value::text(self.namespace.clone())),
            ("name".to_owned(), Value::text(self.name.clone())),
            (
                "value_type".to_owned(),
                Value::text(self.value_type.clone()),
            ),
            (
                "description".to_owned(),
                Value::text(self.description.clone()),
            ),
            (
                "described_by".to_owned(),
                Value::text(if self.supplied {
                    "operator"
                } else {
                    "converter"
                }),
            ),
        ])
    }
}

/// The key an operator's `field-descriptions` names a field by: its namespace URI and its local
/// name written together, which is how RDF names a property, so that the key does not depend on
/// the prefix one packet happens to spell the namespace with (ISO 19005-2 section 6.6.2.2).
pub(crate) fn field_key(namespace: &str, local: &str) -> String {
    let mut key = String::with_capacity(namespace.len().saturating_add(local.len()));
    key.push_str(namespace);
    key.push_str(local);
    key
}

/// Whether a `field-descriptions` key could be a [`field_key`]: a namespace URI, which holds a
/// scheme's colon, with a local name after its last `/`, `#` or `:`.
pub(crate) fn names_a_field(key: &str) -> bool {
    key.contains(':')
        && key
            .rsplit(['/', '#', ':'])
            .next()
            .is_some_and(|local| !local.is_empty())
}

/// The `pdfaField:description` field, which no file states for a field its producer described
/// nowhere.
///
/// ISO 19005-2 section 6.6.2.3.3's Table 6 makes the field required and calls it the field's
/// description. A producer whose description of the value type left the field out stated nothing
/// about what it means, so what goes here is a sentence saying exactly that, for [`SCHEMA_NAME`]'s
/// reason (`doc/adr/2050`).
const FIELD_DESCRIPTION: &str = "a field this file states for a value of this type, described by \
     the converter that archived it because the producer's description of the type left it out";

/// Why a field named in another namespace than its value type's is not described.
const FIELD_IN_ANOTHER_NAMESPACE: &str = "this packet states a structure field in a namespace \
     other than the field namespace its value type's own description gives, and a value type \
     describes fields in its one namespace alone (ISO 19005-2 section 6.6.2.3.3, Table 5), so \
     there is no description the field could be added to; what remains is cutting a value \
     somebody wrote, which is section 3.9's authorised loss and is not built for a field of a \
     structure";

/// Why a field holding a structure of its own is not described.
const FIELD_TYPE_NOT_DETERMINABLE: &str = "this packet states a structure field whose own value \
     is a structure, so the value type a pdfaField:valueType would have to name is a custom one \
     whose fields' types the file does not state - the extension schema container's \
     undeterminable case, one level down";

/// Why the value type a field belongs in could not be given its description.
const FIELD_NOT_WRITTEN: &str = "the value type this packet's structure field belongs to is not \
     described exactly once in this packet in a form a field can be added to - described twice, \
     described only in the catalog's packet, or written as a self-closing element - and \
     describing it anywhere else would leave the packet's own description contradicting it";

/// Why a packet whose fields were described is not written after all.
const FIELD_STILL_UNDESCRIBED: &str = "a structure field this conversion described is still \
     undescribed in the packet afterwards, so the packet is half-edited rather than corrected - \
     and a half-edited packet is not written at all, which is the rule the property removal \
     states";

/// Describes, in its own value type, every structure field a packet states and that type leaves
/// out.
///
/// **Nothing is judged here.** `pdf_archive::undescribed_fields` is the same reading the
/// requirement's own row is, asked of one packet's bytes, so a field this describes is exactly
/// one that row reported. The field's namespace, name and the value type its serialisation shows
/// are the packet's own; the description Table 6 requires is nowhere in the file, so it is
/// [`FIELD_DESCRIPTION`], and the report names every field described (`doc/adr/2050`) — except
/// where the operator's `field-descriptions` names the field, whose sentence is then theirs
/// (`supplied`, `doc/adr/2082`). A field this cannot describe without deciding something — one in
/// another namespace than its type's, one whose value is itself a structure, one whose type the
/// packet does not describe once — refuses the document by name.
pub(super) fn prepare_field_descriptions(
    document: &Document,
    catalog: Option<&Dictionary>,
    failing: &[ObjectId],
    edited: Edited<'_>,
    supplied: &BTreeMap<String, String>,
) -> Result<FieldsDescribed, Because> {
    let mut out = FieldsDescribed::default();
    // A stream the fresh packet replaces states no value type of the producer's, so no field in
    // it is described; where the requirement failed there, the replacement meets it, and the
    // decision is the replacement's own (`doc/adr/2455`, `doc/adr/2442`'s construction).
    if let Some(fresh) = edited.fresh {
        out.replaced.extend(
            failing
                .iter()
                .copied()
                .filter(|at| fresh.packet(*at).is_some()),
        );
    }
    let undescribed_now = fields_by_packet(document, catalog, edited)?;
    // Each state is read over the whole file once, the first time a stream needs it: past the
    // bound on named places `failing` is every metadata stream, and a walk for each of them would
    // cost the file's streams times its packets (`doc/adr/9774`).
    let states = before_each_cut(edited).map(|(by, before)| {
        let failing = std::cell::LazyCell::new(move || {
            fields_by_packet(document, catalog, before).map_or_default(|packets| {
                packets
                    .into_iter()
                    .map(|(at, ..)| at)
                    .collect::<BTreeSet<ObjectId>>()
            })
        });
        (by, failing)
    });
    let answered: BTreeSet<ObjectId> = out
        .replaced
        .iter()
        .copied()
        .chain(undescribed_now.iter().map(|(at, ..)| *at))
        .collect();
    for &at in failing {
        if answered.contains(&at) {
            continue;
        }
        if let Some((by, _)) = states.iter().find(|(_, failing)| failing.contains(&at)) {
            out.ended.push((at, *by));
        }
    }
    for (at, bytes, inherited, undescribed) in undescribed_now {
        let inherited = inherited.as_ref().map(|packet| packet.as_slice());
        let mut rows = Vec::with_capacity(undescribed.len());
        for field in &undescribed {
            if field.namespace != field.type_namespace {
                return Err(Because::NotBuiltYet(FIELD_IN_ANOTHER_NAMESPACE));
            }
            let Some(value_type) = field.value_type else {
                return Err(Because::NotBuiltYet(FIELD_TYPE_NOT_DETERMINABLE));
            };
            let operator = supplied.get(&field_key(&field.type_namespace, &field.local));
            rows.push(DescribedField {
                type_name: field.type_name.clone(),
                namespace: field.type_namespace.clone(),
                name: field.local.clone(),
                value_type: value_type.to_owned(),
                description: operator
                    .map_or(FIELD_DESCRIPTION, String::as_str)
                    .to_owned(),
                supplied: operator.is_some(),
            });
        }
        let descriptions: Vec<xmp::FieldDescription<'_>> = rows
            .iter()
            .map(|row| xmp::FieldDescription {
                type_name: &row.type_name,
                type_namespace: &row.namespace,
                name: &row.name,
                value_type: &row.value_type,
                description: &row.description,
            })
            .collect();
        let written = xmp::describe_fields(&bytes, &descriptions)
            .map_err(|error| Because::not_built_yet_from(FIELD_NOT_WRITTEN, error))?;
        // Read back rather than trusted, which is `prepare_properties`'s rule.
        if !pdf_archive::undescribed_fields(&written, inherited).is_empty() {
            return Err(Because::NotBuiltYet(FIELD_STILL_UNDESCRIBED));
        }
        out.packets.insert(at, written);
        out.described.extend(rows);
    }
    if out.packets.is_empty() && out.replaced.is_empty() && out.ended.is_empty() {
        return Err(Because::NotBuiltYet(NOTHING_FOUND_TO_DESCRIBE));
    }
    Ok(out)
}

/// One metadata stream, its packet as the editors before this one left it, the catalog's
/// packet it inherits descriptions from and the structure fields its value types leave out.
///
/// The catalog's own packet is read alone: inheriting it from itself would put its unedited
/// description of a type ahead of the one [`prepare_field_descriptions`] writes. A packet with
/// nothing undescribed is left out.
type FieldsOfOnePacket = (
    ObjectId,
    Vec<u8>,
    Option<std::rc::Rc<Vec<u8>>>,
    Vec<pdf_archive::UndescribedField>,
);

/// [`FieldsOfOnePacket`] for every metadata stream, in the order the validator reads them.
fn fields_by_packet(
    document: &Document,
    catalog: Option<&Dictionary>,
    edited: Edited<'_>,
) -> Result<Vec<FieldsOfOnePacket>, Because> {
    let catalog_at = catalog
        .and_then(|catalog| catalog.get("Metadata"))
        .and_then(Object::as_reference);
    let catalog_packet = catalog_at.and_then(|at| match document.get(at) {
        Object::Stream(stream) => edited
            .packet(at)
            .or_else(|| producers_packet(document, &stream))
            // Shared, because every other stream of the file inherits it.
            .map(std::rc::Rc::new),
        _ => None,
    });
    let mut out = Vec::new();
    for at in pdf_archive::metadata_streams(document) {
        let Object::Stream(stream) = document.get(at) else {
            return Err(Because::NotBuiltYet(NOT_A_PACKET));
        };
        let Some(bytes) = edited
            .packet(at)
            .or_else(|| producers_packet(document, &stream))
        else {
            return Err(Because::NotBuiltYet(NOT_A_PACKET));
        };
        let inherited = (catalog_at != Some(at))
            .then(|| catalog_packet.clone())
            .flatten();
        #[cfg(test)]
        crate::counted::one(crate::counted::Work::PacketRead);
        let undescribed = pdf_archive::undescribed_fields(
            &bytes,
            inherited.as_ref().map(|packet| packet.as_slice()),
        );
        if !undescribed.is_empty() {
            out.push((at, bytes, inherited, undescribed));
        }
    }
    Ok(out)
}

/// The structure fields the producer's own packets state and their value types leave out, read
/// before any editor runs: the population an operator's `field-descriptions` is matched against
/// for the report's supplied facts (`doc/adr/2082`). A document whose packets cannot be read
/// yields nothing, and [`prepare_field_descriptions`] then names the refusal.
pub(crate) fn undescribed_fields_in(document: &Document) -> Vec<pdf_archive::UndescribedField> {
    let catalog = document.catalog().ok();
    fields_by_packet(document, catalog.as_ref(), Edited::default()).map_or_default(|packets| {
        packets
            .into_iter()
            .flat_map(|(_, _, _, undescribed)| undescribed)
            .collect()
    })
}

/// Whether a packet already states an extension schema container.
fn states_a_container(packet: &[u8]) -> bool {
    xmp::Xmp::parse(packet).is_ok_and(|read| {
        read.properties()
            .iter()
            .any(|(name, _)| name.namespace == xmp::EXTENSION && name.local == "schemas")
    })
}

/// Why a property the undeterminable case cut is gone, as the report says it.
const CUT_UNDETERMINABLE: &str = "its value is a structure, so the value type an extension \
     schema would have to name is a custom one whose fields' types the file does not state, and \
     the configuration's undeterminable = \"discard\" took it out rather than describe it";

/// The properties [`cut_the_undeterminable`] takes out, named as the report names a removal.
fn undeterminable_properties(
    undescribed: &[pdf_archive::UndescribedSchema],
    named: &Named,
) -> Vec<MisusedProperty> {
    let mut out = Vec::new();
    for schema in undescribed {
        for property in &schema.properties {
            if property.value_type.is_some() || is_named(named, &schema.namespace, &property.local)
            {
                continue;
            }
            out.push(MisusedProperty {
                name: XmpName {
                    namespace: schema.namespace.clone(),
                    local: property.local.clone(),
                },
                spelled: format!("{}:{}", schema.prefix, property.local),
                stated: "a structured value".to_owned(),
                because: CUT_UNDETERMINABLE.to_owned(),
            });
        }
    }
    out
}

/// Takes out the properties whose value type the serialisation does not show, and re-reads.
///
/// `doc/pdf-a-mitigations.md`'s `undeterminable = "discard"`: the property goes and the schema is
/// described without it. The packet is re-read afterwards rather than trusted, and a schema left
/// with no property at all is one nothing in the packet uses any more — so it needs no container.
fn cut_the_undeterminable(
    bytes: &[u8],
    undescribed: Vec<pdf_archive::UndescribedSchema>,
    catalog_packet: Option<&[u8]>,
    named: &Named,
) -> Result<(Vec<u8>, Vec<pdf_archive::UndescribedSchema>), Because> {
    let mut cuts: Vec<XmpName> = Vec::new();
    for schema in &undescribed {
        for property in &schema.properties {
            if property.value_type.is_none() && !is_named(named, &schema.namespace, &property.local)
            {
                cuts.push(XmpName {
                    namespace: schema.namespace.clone(),
                    local: property.local.clone(),
                });
            }
        }
    }
    if cuts.is_empty() {
        return Ok((bytes.to_vec(), undescribed));
    }
    let cut = xmp::remove(bytes, &cuts)
        .map_err(|error| Because::not_built_yet_from(PACKET_NOT_CUTTABLE, error))?;
    let left = pdf_archive::undescribed_schemas(&cut, catalog_packet);
    if left.iter().any(|schema| {
        schema
            .properties
            .iter()
            .any(|it| it.value_type.is_none() && !is_named(named, &schema.namespace, &it.local))
    }) {
        return Err(Because::NotBuiltYet(PROPERTY_NOT_CUT));
    }
    Ok((cut, left))
}

/// One metadata stream whose packet this conversion replaced, as the report names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplacedPacket {
    /// The metadata stream, in the source's numbering.
    pub at: ObjectId,
    /// Whether it is the one the catalog states, which is the document's own metadata.
    pub catalogs: bool,
    /// What the producer's packet broke, in the words the requirement's own row uses.
    pub because: String,
    /// Where no page could keep the producer's packet and its row's second step removed it, what
    /// was removed and where that is stated (`doc/adr/2678`); `None` where the packet was kept,
    /// or replaced under a row that keeps nothing.
    pub removed: Option<RemovedPacket>,
    /// Each C0 control character no page could set and its row's second step left off the page
    /// that keeps this packet, one per code point (`doc/adr/2682`); empty where none was.
    pub omitted: Vec<OmittedCharacter>,
}

impl ReplacedPacket {
    /// One replaced packet as JSON.
    pub(crate) fn to_json(&self) -> Value {
        let mut fields = vec![
            (
                "object".to_owned(),
                Value::count(self.at.number.try_into().unwrap_or(usize::MAX)),
            ),
            (
                "generation".to_owned(),
                Value::count(self.at.generation.into()),
            ),
            ("catalog".to_owned(), Value::Bool(self.catalogs)),
            ("because".to_owned(), Value::text(self.because.clone())),
        ];
        if let Some(removed) = &self.removed {
            fields.push(("removed".to_owned(), removed.to_json()));
        }
        if !self.omitted.is_empty() {
            fields.push((
                "omitted".to_owned(),
                Value::Array(self.omitted.iter().map(OmittedCharacter::to_json).collect()),
            ));
        }
        Value::Object(fields)
    }
}

/// A replaced packet whose bytes no appended page could lay out, removed by its row's second step
/// (`doc/adr/2678`).
///
/// The packet row's keep lays the producer's packet out as text, and ISO 16684-1 makes a packet
/// Unicode; a stream whose data, decoded through the filters its dictionary states, is not UTF-8
/// has no text to lay out. ISO 32000-2 §7.4 is why no other decoding is tried:
///
/// > The filter or filters for a stream shall be specified by the Filter entry in the stream's
/// > dictionary (or the FFilter entry if the stream is external).
///
/// so bytes that would read as a packet through a filter the stream does not state are not that
/// stream's data, and reading them so would be this converter guessing. Every field is computed
/// from the source, which is what lets the statement page name the loss in facts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovedPacket {
    /// The packet row whose second step removed it.
    pub site: &'static str,
    /// The metadata stream, in the source's numbering.
    pub at: ObjectId,
    /// The bytes between `stream` and `endstream`, as the file holds them.
    pub length: usize,
    /// The filters the stream's dictionary states, in order; empty where it states none.
    pub filters: Vec<String>,
    /// Why no page kept it.
    pub because: &'static str,
    /// The first page of the statement that lists it, zero-based, where one does.
    pub stated_on: Option<usize>,
}

/// Why a replaced packet's bytes were removed rather than laid out (`doc/adr/2678`).
pub(crate) const PACKET_NOT_TEXT: &str = "its stream data, decoded through the \
     filters its dictionary states, is not UTF-8 text, so no page can lay it out as a packet \
     (ISO 16684-1 makes a packet Unicode), and ISO 32000-2 section 7.4 lets no filter the \
     dictionary does not state be applied to it";

impl RemovedPacket {
    /// The packet's fate, in the words the report and `xmpMM:History` print.
    #[must_use]
    pub fn sentence(&self) -> String {
        let filters = if self.filters.is_empty() {
            "no filter".to_owned()
        } else {
            self.filters.join(" ")
        };
        let mut out = format!(
            "the XMP metadata packet object {} {} held ({} bytes of stream data under {filters}) \
             is removed (metadata-packet): {}",
            self.at.number, self.at.generation, self.length, self.because
        );
        if let Some(page) = self.stated_on {
            // Writing into a `String` cannot fail.
            let _ = write!(
                out,
                "; its removal is stated on page {}",
                page.saturating_add(1)
            );
        }
        out
    }

    /// The removal as JSON, the page one-based as every page the report names.
    pub(crate) fn to_json(&self) -> Value {
        let mut fields = vec![
            ("site".to_owned(), Value::text(self.site)),
            ("loss".to_owned(), Value::text("metadata-packet")),
            ("length".to_owned(), Value::count(self.length)),
            (
                "filters".to_owned(),
                Value::Array(self.filters.iter().map(Value::text).collect()),
            ),
            ("because".to_owned(), Value::text(self.because)),
        ];
        if let Some(page) = self.stated_on {
            fields.push(("stated-on".to_owned(), Value::count(page.saturating_add(1))));
        }
        Value::Object(fields)
    }
}

/// One C0 control character a packet held, left off the page that keeps the packet by its row's
/// second step (`doc/adr/2682`).
///
/// A control character has no glyph in any text face, and setting one would show `.notdef`,
/// which ISO 19005-2 section 6.2.11.8 and ISO 19005-4 section 6.2.10.9 forbid, so no page can
/// carry it as a mark. The line breaks are not among these: the layout reads them as ISO 32000-2
/// §7.2.3's end-of-line markers. Neither is the horizontal tab, which the layout sets as a space
/// (`doc/adr/1025` section 4). Every field is computed from the packet's decoded bytes, which is
/// what lets the statement page name the omission in facts; the character itself is never
/// written, only its code point.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OmittedCharacter {
    /// The packet row whose second step left it off.
    pub site: &'static str,
    /// The metadata stream, in the source's numbering.
    pub at: ObjectId,
    /// The character, a C0 control other than a line break or a tab.
    pub character: char,
    /// How many times the packet holds it.
    pub count: usize,
    /// Where it stood, as byte offsets into the decoded packet, the first [`MOST_OFFSETS_NAMED`].
    pub offsets: Vec<usize>,
    /// The first page of the statement that lists it, zero-based, where one does.
    pub stated_on: Option<usize>,
}

/// How many of one character's byte offsets an omission names.
///
/// `CLAUDE.md` principle 3's bound on what a packet, attacker-supplied, makes this program write:
/// a packet of a million NULs is one count and sixteen offsets, not a million.
pub(crate) const MOST_OFFSETS_NAMED: usize = 16;

/// Why a C0 control character was left off the page rather than set (`doc/adr/2682`).
pub(crate) const CONTROL_NOT_SET: &str = "it is a C0 control character, which no \
     face has a glyph for, and setting it would show .notdef, which ISO 19005-2 section 6.2.11.8 \
     and ISO 19005-4 section 6.2.10.9 forbid";

/// Whether a packet character is one the second step leaves off the page (`doc/adr/2682`): a C0
/// control other than §7.2.3's line breaks and the tab the layout sets as a space.
pub(crate) fn is_omitted_control(character: char) -> bool {
    character.is_ascii_control()
        && character != '\u{7f}'
        && !matches!(character, '\n' | '\r' | '\t')
}

/// A packet's text with every [`is_omitted_control`] character taken out, and each one taken as
/// an [`OmittedCharacter`] in code-point order; the text unchanged and no omission where it holds
/// none.
pub(crate) fn without_controls(
    site: &'static str,
    at: ObjectId,
    text: &str,
) -> (String, Vec<OmittedCharacter>) {
    let mut kept = String::with_capacity(text.len());
    let mut omitted: BTreeMap<char, OmittedCharacter> = BTreeMap::new();
    for (offset, character) in text.char_indices() {
        if !is_omitted_control(character) {
            kept.push(character);
            continue;
        }
        let entry = omitted.entry(character).or_insert(OmittedCharacter {
            site,
            at,
            character,
            count: 0,
            offsets: Vec::new(),
            stated_on: None,
        });
        entry.count = entry.count.saturating_add(1);
        if entry.offsets.len() < MOST_OFFSETS_NAMED {
            entry.offsets.push(offset);
        }
    }
    (kept, omitted.into_values().collect())
}

impl OmittedCharacter {
    /// The character's code point as the statement page writes every character outside
    /// printable ASCII.
    #[must_use]
    pub fn code_point(&self) -> String {
        format!("U+{:04X}", u32::from(self.character))
    }

    /// Where it stood, in the words the page, the report and `xmpMM:History` print.
    #[must_use]
    pub fn places(&self) -> String {
        let named = self
            .offsets
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        let more = self.count.saturating_sub(self.offsets.len());
        if more == 0 {
            named
        } else {
            format!("{named} and {more} more")
        }
    }

    /// The omission, in the words the report and `xmpMM:History` print.
    #[must_use]
    pub fn sentence(&self) -> String {
        let mut out = format!(
            "{} {} of the XMP metadata packet object {} {} held, at byte offset(s) {} of its \
             decoded data, is left off the page that keeps the packet \
             (metadata-packet-character): {CONTROL_NOT_SET}",
            self.count,
            self.code_point(),
            self.at.number,
            self.at.generation,
            self.places(),
        );
        if let Some(page) = self.stated_on {
            // Writing into a `String` cannot fail.
            let _ = write!(
                out,
                "; its omission is stated on page {}",
                page.saturating_add(1)
            );
        }
        out
    }

    /// The omission as JSON, the page one-based as every page the report names.
    pub(crate) fn to_json(&self) -> Value {
        let mut fields = vec![
            ("site".to_owned(), Value::text(self.site)),
            ("loss".to_owned(), Value::text("metadata-packet-character")),
            ("code-point".to_owned(), Value::text(self.code_point())),
            ("count".to_owned(), Value::count(self.count)),
            (
                "offsets".to_owned(),
                Value::Array(self.offsets.iter().map(|at| Value::count(*at)).collect()),
            ),
            ("because".to_owned(), Value::text(CONTROL_NOT_SET)),
        ];
        if let Some(page) = self.stated_on {
            fields.push(("stated-on".to_owned(), Value::count(page.saturating_add(1))));
        }
        Value::Object(fields)
    }
}

/// What one fault costs a reader, in the words the report prints.
fn why_a_packet_was_replaced(fault: pdf_archive::PacketFault) -> &'static str {
    match fault {
        pdf_archive::PacketFault::WillNotDecode => {
            "the stream's data would not decode, so there was no packet to read"
        }
        pdf_archive::PacketFault::WillNotParse => "the packet is not well-formed XML",
        pdf_archive::PacketFault::UndeclaredPrefix => {
            "the packet uses a namespace prefix no declaration binds, so it is not \
             namespace-well-formed XML"
        }
        pdf_archive::PacketFault::ManyRdfElements => {
            "the packet serialises more than one rdf:RDF element, and the XMP standard \
             serialises one packet as one"
        }
        pdf_archive::PacketFault::BreaksTheDataModel => {
            "the packet breaks the XMP data model: a name repeated where it has to be unique, a \
             name carrying no namespace or one of the two the model keeps for itself, or an \
             array whose items are not all of one form"
        }
        pdf_archive::PacketFault::OutsideThePresentedRdf => {
            "the packet uses RDF syntax the XMP standard does not present, which a reader of XMP \
             need not understand"
        }
    }
}

/// How many of a replaced packet's properties are named, a bound on what a packet makes the report
/// and `xmpMM:History` hold.
const MOST_PROPERTIES_NAMED: usize = 16;

/// Why a packet that breaks no rule was replaced: this conversion has an entry for its
/// `xmpMM:History` and its bytes have no place one can be written. Every property it states is
/// named, because the fresh packet states none of them.
fn no_entry(bytes: Option<&[u8]>) -> String {
    let mut out = "this conversion has to write into the packet, for its identification or its \
                   xmpMM:History (ISO 19005-2 section 6.6.6, ISO 19005-4 section 6.7.5), and \
                   nothing can be written into the producer's own bytes"
        .to_owned();
    let read = bytes.and_then(|bytes| xmp::Xmp::parse(bytes).ok());
    let Some(read) = read.filter(|read| !read.is_empty()) else {
        return out;
    };
    let properties = read.properties();
    let named = properties
        .iter()
        .take(MOST_PROPERTIES_NAMED)
        .map(|(name, _)| format!("{} ({})", name.local, name.namespace))
        .collect::<Vec<_>>()
        .join(", ");
    // Writing into a `String` cannot fail.
    let _ = write!(out, "; the fresh packet does not state its {named}");
    let more = properties.len().saturating_sub(MOST_PROPERTIES_NAMED);
    if more > 0 {
        let _ = write!(out, " and {more} more");
    }
    out
}

/// Composes a fresh packet for every metadata stream whose own packet cannot be edited.
///
/// **A second reading of the three rows rather than their findings**, which is `doc/adr/1234`'s
/// rule: a findings list is capped where a document's metadata streams are not, so a replacement
/// driven off findings would leave a file carrying more bad packets than the cap half-edited.
/// `pdf_archive::packet_faults` is the rows' own judgement asked of one packet's bytes, so a
/// packet this replaces is exactly one those rows reported.
///
/// **Only the sites this document failed.** A stream breaking a rule the target does not state —
/// the data model under a part 4 target — is left alone, because `doc/adr/0947`'s first rule is
/// that nothing is changed that no failed requirement asked for.
///
/// Every packet written here states **no property**: the catalog's gains the identification
/// schema from [`prepare_metadata`], which is the one place in this verb that writes it, and an
/// object's own packet gains nothing because nothing in the file says what the unreadable one
/// meant.
///
/// **A packet whose one fault is a NUL as its header's `begin` value is not replaced** where every
/// packet these rows failed at is one: [`producers_packet`] gives it U+FEFF there, which loses
/// nothing, and [`prepare_headers`] carries it (ADR 6429). Where any other packet has to be
/// replaced, the replacement answers every one of them as before, so that the row has one answer.
///
/// `takes_no_entry` is whether the catalog's packet, which breaks no rule, is one nothing can be
/// written into although this conversion has to: it is replaced beside the others, and named for
/// that (ADR 9854).
pub(super) fn prepare_fresh_packets(
    document: &Document,
    catalog: Option<&Dictionary>,
    failed: &BTreeSet<&'static str>,
    takes_no_entry: bool,
) -> Result<Fresh, Because> {
    let catalog_packet = catalog
        .and_then(|catalog| catalog.get("Metadata"))
        .and_then(Object::as_reference);
    let mut fresh = Fresh::default();
    let mut failing = Vec::new();
    for at in pdf_archive::metadata_streams(document) {
        let Object::Stream(stream) = document.get(at) else {
            return Err(Because::NotBuiltYet(NOT_A_PACKET));
        };
        // A stream whose data will not decode has no packet to judge, and that is itself the
        // well-formedness row's finding — so it is replaced on the same terms as one whose XML
        // is broken, rather than being passed over for want of bytes.
        let bytes = document.decoded_stream_data(&stream);
        let faults = match &bytes {
            Some(bytes) => pdf_archive::packet_faults(bytes),
            None => vec![pdf_archive::PacketFault::WillNotDecode],
        };
        let mut because: Vec<&'static str> = Vec::new();
        for fault in faults {
            if failed.contains(fault.requirement()) {
                because.push(why_a_packet_was_replaced(fault));
            }
        }
        if because.is_empty() {
            if takes_no_entry && catalog_packet == Some(at) {
                failing.push((at, no_entry(bytes.as_deref())));
            }
            continue;
        }
        if bytes.is_some_and(|bytes| answered_by_respelling(&bytes)) {
            fresh.respelled.insert(at);
        }
        failing.push((at, because.join("; ")));
    }
    if !fresh.respelled.is_empty() && fresh.respelled.len() == failing.len() {
        return Ok(fresh);
    }
    fresh.respelled.clear();
    for (at, because) in failing {
        fresh.packets.insert(at, xmp::empty_packet());
        fresh.replaced.push(ReplacedPacket {
            at,
            catalogs: catalog_packet == Some(at),
            because,
            removed: None,
            omitted: Vec::new(),
        });
    }
    // Unreachable where the reason is read (ADR 8678): `pdf_archive`'s four rows judge exactly the
    // streams `metadata_streams` names, by the judgement `packet_faults` asks of one packet, so a
    // failed row leaves at least one stream in `failing`, and every stream there is respelled or
    // replaced.
    if fresh.packets.is_empty() {
        return Err(Because::NotBuiltYet(NOT_ASKED_FOR));
    }
    Ok(fresh)
}

/// The requirements the respelling answers: the container row, and the value-type row whose
/// faults `pdf_archive::extension_container_fields` reads with it (ADR 4918).
const CONTAINER_REQUIREMENTS: [&str; 2] = [
    "metadata/extension-schema-container-fields",
    "metadata/extension-property-value-types-are-defined",
];

/// Moves every container field's prefix to the one its table requires, in the packets that state
/// them.
///
/// **Nothing is judged here**, [`prepare_properties`]'s rule: `pdf_archive`'s
/// `extension_container_fields` is the same reading the requirement's own row is, asked of one
/// packet's bytes, so a prefix this moves is exactly a prefix that row reported. What this decides
/// is only whether the move can be made — and a container missing a field outright cannot be
/// corrected at all, because nothing in the file says what the field would hold.
pub(super) fn prepare_respellings(
    document: &Document,
    input: &pdf_archive::Report,
    headers: Option<&Headers>,
    cleaned: Option<&Cleaned>,
    fresh: Option<&Fresh>,
) -> Result<Respelled, Because> {
    let required: Vec<xmp::RequiredPrefix<'_>> = pdf_archive::REQUIRED_PREFIXES
        .iter()
        .map(|(namespace, prefix)| xmp::RequiredPrefix { namespace, prefix })
        .collect();
    let mut packets = BTreeMap::new();
    let mut fields = 0usize;
    let mut removed = Vec::new();
    let mut discarded = 0usize;
    let named: BTreeSet<ObjectId> = CONTAINER_REQUIREMENTS
        .iter()
        .flat_map(|requirement| schema_packets(document, input, requirement))
        .collect();
    for at in named {
        // Replaced rather than edited, for [`prepare_properties`]'s reason: a fresh packet
        // describes no extension schema, so it states no container field to respell.
        if fresh.is_some_and(|fresh| fresh.packet(at).is_some()) {
            continue;
        }
        let Object::Stream(stream) = document.get(at) else {
            return Err(Because::NotBuiltYet(NOT_A_PACKET));
        };
        let Some(bytes) = producers_packet(document, &stream) else {
            return Err(Because::NotBuiltYet(NOT_A_PACKET));
        };
        // The two writers before this one edited this packet already where they edited any, so
        // the prefixes move in what they left rather than in the producer's original.
        let bytes = cleaned
            .and_then(|cleaned| cleaned.packets.get(&at).cloned())
            .or_else(|| headers.and_then(|headers| headers.packet(at).cloned()))
            .unwrap_or(bytes);
        // A container stated as an ordered array holds the producer's descriptions, and so does a
        // description's list stated as a bag, so each is restated as the array its type is before
        // anything is cut (`doc/adr/5941`, ADR 9654), and the reading is asked again of what the
        // restatement wrote.
        let (bytes, restated) = match super::super::extension_container::restated_arrays(&bytes)? {
            Some(restated) => (restated, true),
            None => (bytes, false),
        };
        let faults = pdf_archive::extension_container_fields(&bytes);
        if restated {
            fields = fields.saturating_add(1);
            if faults.is_empty() {
                packets.insert(at, bytes);
                continue;
            }
        }
        if faults.is_empty() {
            continue;
        }
        // A field nothing in the file states cannot be respelled into being; the catalogue's
        // `discard` is prepared instead, and the decision asks whether it was authorised.
        let (bytes, faults) = if faults.iter().any(|fault| !fault.corrects_in_place()) {
            let (cut, went) = super::super::extension_container::discarded(&bytes)?;
            removed.extend(went);
            discarded = discarded.saturating_add(1);
            // A narrower cut keeps the container's complete descriptions, which may still spell
            // a field with another prefix: that is this writer's ordinary work on what is left
            // (`doc/adr/2131`).
            let left = pdf_archive::extension_container_fields(&cut);
            if left.is_empty() {
                packets.insert(at, cut);
                continue;
            }
            (cut, left)
        } else {
            (bytes, faults)
        };
        let respelled = if faults.iter().any(|fault| fault.misspelled) {
            xmp::respell(&bytes, &required)
                .map_err(|error| Because::not_built_yet_from(PACKET_NOT_RESPELLABLE, error))?
        } else {
            bytes
        };
        let respelled = restated_categories(respelled, &faults)?;
        // Read back rather than trusted, for the removal's reason: the writer says what it moved
        // and the packet says what it holds, and only the second is what a validator will see.
        if !pdf_archive::extension_container_fields(&respelled).is_empty() {
            return Err(Because::NotBuiltYet(PREFIX_NOT_RESPELLED));
        }
        packets.insert(at, respelled);
        fields = fields.saturating_add(faults.len());
    }
    Ok(Respelled {
        packets,
        fields,
        removed,
        discarded,
    })
}

/// `packet` with every category stated in other letter case restated as the value of Table 4's
/// closed choice it means (ADR 4813).
///
/// **The values the reading named, and only those.** `pdf_archive`'s fault carries the value a
/// category means, and the writer restates a text only where it is that value in other letter
/// case — the reading's own comparison — so it declines every other text it meets: a category
/// already right, one naming no value (which the cut above has taken out with its description),
/// and a value of another field.
fn restated_categories(
    packet: Vec<u8>,
    faults: &[pdf_archive::ContainerField],
) -> Result<Vec<u8>, Because> {
    let meant: Vec<&str> = faults.iter().filter_map(|fault| fault.restated).collect();
    if meant.is_empty() {
        return Ok(packet);
    }
    let category = XmpName {
        namespace: xmp::EXTENSION_PROPERTY.to_owned(),
        local: "category".to_owned(),
    };
    xmp::restate_field_values(&packet, &category, |written| {
        meant
            .iter()
            .find(|value| {
                // The reader takes an element's text without the XML white space around it, so
                // the comparison is of that reading; the restatement drops the white space too.
                let read = written.trim_matches(['\u{20}', '\t', '\n', '\r']);
                value.eq_ignore_ascii_case(read) && **value != written
            })
            .map(|value| (*value).to_owned())
    })
    .map_err(|error| Because::not_built_yet_from(CATEGORY_NOT_RESTATABLE, error))
}

/// Why a packet whose categories cannot be restated refuses the document.
const CATEGORY_NOT_RESTATABLE: &str = "this document states an extension schema property's \
     category in other letter case than the value ISO 19005-2 section 6.6.2.3.3's Table 4 lists, \
     and the packet it is in is not one this tree can edit in place";

/// What the packet has to carry besides the producer's own bytes.
///
/// One argument rather than five, because every one of them is a fact about *this conversion*
/// that only [`Prepared::of`](super::Prepared::of) knows, and a function taking five booleans and two slices is one
/// nobody can call correctly twice.
#[derive(Debug, Clone, Copy)]
pub(super) struct Recording<'a> {
    /// Whether the identification schema is being restated into the packet.
    pub(super) schema: bool,
    /// The applied departures' `xmpMM:History` parameters, where the conversion departed.
    ///
    /// `doc/rfc/0007` section 4.7.3: every departure is recorded in the file's own history, so the
    /// archive carries the fact rather than relying on a report nobody kept. `None` for a
    /// conversion that departed from nothing.
    pub(super) departure: Option<&'a str>,
    /// What a `derive` remedy made, where anything was derived (`doc/questions/A55`).
    pub(super) derived: Option<&'a str>,
    /// What the operator stated that the document does not (`doc/rfc/0007` section 5b.1).
    pub(super) supplied: Option<&'a str>,
    /// What an operator's tool fetched from outside the document (`doc/adr/1209`).
    pub(super) resolved: Option<&'a str>,
    /// What the removed encryption asserted about the reader (`doc/adr/1187`).
    pub(super) protection: Option<&'a str>,
    /// What each removed signature stated, where the profile's `record` asks it in the history
    /// (ADR 9134).
    pub(super) signatures: Option<&'a str>,
    /// Each permission handler removed, where the permissions' `record` asks it in the history
    /// (ADR 9167).
    pub(super) permissions: Option<&'a str>,
    /// What this viewer recovered of the page tree and the file now states (`doc/adr/2502`).
    pub(super) recovered: Option<&'a str>,
    /// What an appended page preserved, where one was appended (`doc/adr/1014` section 5).
    pub(super) preserved: Option<&'a str>,
    /// What became of each embedded file a requirement failed at, one clause per file
    /// (`doc/adr/2536`).
    pub(super) attachments: Option<&'a str>,
    /// What an attachment preserved, where anything was attached (`doc/adr/1270`).
    pub(super) attached: Option<&'a str>,
    /// What every removed transfer function other than the identity said (`doc/adr/1964`).
    pub(super) transfers: Option<&'a str>,
    /// Which images had `/Interpolate` written false, where any did (`doc/adr/2498`).
    pub(super) smoothing: Option<&'a str>,
    /// Which halftones had their `HalftoneName` taken out, and what each was (`doc/adr/2693`).
    pub(super) halftone_names: Option<&'a str>,
    /// Which annotations selecting no appearance were written drawing nothing, and the states
    /// that left the file (ADR 7093).
    pub(super) unselected: Option<&'a str>,
    /// Which annotations of the `hidden-on-hover` shape were kept with `ToggleNoView` written
    /// clear (ADR 8677).
    pub(super) hidden_on_hover: Option<&'a str>,
    /// Which annotations of the `hidden-on-screen` shape were kept with `NoView` written clear
    /// (ADR 9848).
    pub(super) hidden_on_screen: Option<&'a str>,
    /// Which graphics states had overprint mode 1 written 0 where a `DeviceCMYK` mark was painted
    /// under it (`doc/adr/2693`).
    pub(super) overprint_modes: Option<&'a str>,
    /// Which graphics states had overprint mode 1 written 0 beside the `/DefaultCMYK` that made
    /// the `DeviceCMYK` marks they governed `ICCBased` ones (`doc/adr/2749`).
    pub(super) default_overprint_modes: Option<&'a str>,
    /// Which runs were written as the number this reader draws, where any were (`doc/adr/2638`).
    pub(super) as_drawn: Option<&'a str>,
    /// Which Type 3 widths were written, and the operands they replaced (`doc/adr/2907`).
    pub(super) type3_widths: Option<&'a str>,
    /// Which streams no reader decodes were written absent, where any were (`doc/adr/2689`).
    pub(super) undecodable: Option<&'a str>,
    /// Which streams whose ASCII data stops before its marker were written as the bytes decoded,
    /// where any were (`doc/adr/3494`).
    pub(super) ascii_data: Option<&'a str>,
    /// Which streams whose data decodes only in part were written as the bytes decoded, where
    /// any were (ADR 3522).
    pub(super) damaged_data: Option<&'a str>,
    /// The names, strings and numbers written within the part's bounds (`super::super::limits`).
    pub(super) limits: Option<&'a str>,
    /// The inks given a second name for a second definition (`super::super::inks`).
    pub(super) inks: Option<&'a str>,
    /// What the source's header was, where it stated no version (`doc/adr/2558`).
    pub(super) header: Option<&'a str>,
    /// Which TrueType fonts had their program's `cmap` restated, where any did (`doc/adr/2520`).
    pub(super) cmap: Option<&'a str>,
    /// Which `CIDFont`s had an absent `/CIDToGIDMap` written `Identity`, and on which reading,
    /// where any did (ADRs 2246, 7157).
    pub(super) cid_to_gid: Option<&'a str>,
    /// Which fonts had their maps written as this reader read them, where any did (ADR 3570).
    pub(super) font_maps: Option<&'a str>,
    /// One entry per rewrite `named_rewrites` names from the validator's own places, where any
    /// was taken (ADR 9278).
    pub(super) named_rewrites: &'a [String],
    /// How many parent tree entries were rebuilt, where any were (`doc/adr/2674`).
    pub(super) parent_tree: Option<&'a str>,
    /// Whether the identification schema's properties are deliberately omitted (`A59`).
    ///
    /// A departed conversion that does not claim conformance still writes the packet, so the
    /// catalog states a metadata stream, but with **no** `pdfaid:*` properties — so the file does
    /// not claim to be PDF/A. `schema` is then true (the packet is edited) and this is true (what
    /// is written is nothing), which strips any identification the source stated.
    pub(super) omit_identification: bool,
    /// The instant every recorded action carries, where a clock answered.
    pub(super) when: Option<&'a str>,
    /// What the `/DefaultCMYK` being written is, where one is: the `DeviceN` construction's
    /// parameters or the operator's press profile's (`doc/adr/2130`), one recorded action either
    /// way.
    pub(super) default_cmyk: Option<&'static str>,
    /// The removal's own recorded action, empty where nothing was removed.
    pub(super) removals: &'a str,
    /// The discarded containers' recorded action, empty where none was discarded.
    pub(super) discards: &'a str,
    /// The cut history entries' recorded action, empty where none was cut (ADR 8501).
    pub(super) history_cut: &'a str,
    /// The substitution's own recorded action, empty where no face was embedded.
    pub(super) substituted: &'a str,
    /// The properties §14.3.3's information dictionary adds to the packet, where it moves.
    ///
    /// Additive by construction: `pdf_model::xmp::supplement` writes only a property the packet
    /// does not already state, which is the one addition §14.3.4 permits.
    pub(super) supplements: &'a [xmp::Supplement<'a>],
    /// The packet's former `xmp:ModifyDate`, recorded, where the supplements restate it from the
    /// kept `/ModDate` (`doc/adr/2748`): the property is cut before they are written.
    pub(super) modification: Option<&'a str>,
    /// What the writers before this one left in each packet, one of which may be the catalog's.
    pub(super) edited: Edited<'a>,
}

/// The edits a metadata packet has already taken, newest first.
///
/// **Five writers over one packet, of which the first excludes the rest**: a packet this tree
/// cannot read is replaced outright ([`Fresh`]) and the other writers skip that stream, because
/// an edit by span needs spans the producer's bytes no longer supply. For every other packet the
/// order is the whole of what this type carries: ISO
/// 19005-2 section 6.6.2.1's header attributes come off first, section 6.6.2.3.1's misused
/// properties come out of what that left, section 6.6.2.3.3's container prefixes move in what
/// *that* left, and section 6.6.4's identification schema is restated into the last of them. A
/// writer reading the producer's original instead would silently undo the writer before it.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Edited<'a> {
    /// The packets this conversion replaced outright, because it could not edit them.
    ///
    /// **Before all three of the others, and disjoint from them**: a replaced stream is skipped
    /// by the header cut, the property removal and the container respelling, so at most one of
    /// the four has anything to say about any one stream.
    pub(super) fresh: Option<&'a Fresh>,
    /// The packets whose header attributes have been cut.
    pub(super) headers: Option<&'a Headers>,
    /// The packets a property removal has already edited.
    pub(super) cleaned: Option<&'a Cleaned>,
    /// The packets a container respelling has already edited.
    pub(super) respelled: Option<&'a Respelled>,
    /// The packets an extension schema container has already been written into.
    pub(super) described: Option<&'a SchemasDescribed>,
    /// The packets whose value types have already gained a description of their fields.
    pub(super) fields: Option<&'a FieldsDescribed>,
    /// The catalog's packet with its incomplete history entries cut, the last edit before the
    /// identification schema and this conversion's own history entries (ADR 8501).
    pub(super) history: Option<&'a super::HistoryCut>,
}

impl Edited<'_> {
    /// What one stream's packet holds after every edit made before the caller's.
    fn packet(self, at: ObjectId) -> Option<Vec<u8>> {
        self.history
            .and_then(|history| history.packets.get(&at).cloned())
            .or_else(|| {
                self.fields
                    .and_then(|fields| fields.packets.get(&at).cloned())
            })
            .or_else(|| {
                self.described
                    .and_then(|described| described.packets.get(&at).cloned())
            })
            .or_else(|| {
                self.respelled
                    .and_then(|respelled| respelled.packets.get(&at).cloned())
            })
            .or_else(|| {
                self.cleaned
                    .and_then(|cleaned| cleaned.packets.get(&at).cloned())
            })
            .or_else(|| self.headers.and_then(|headers| headers.packet(at).cloned()))
            .or_else(|| self.fresh.and_then(|fresh| fresh.packet(at).cloned()))
    }
}

/// The document's own packet as every writer before the caller left it, or as its producer wrote
/// it where none of them wrote.
///
/// The same two sources [`prepare_metadata`] starts from, and asked in the same order: a reader
/// of *what the packet already states* has to read the bytes this conversion is going to write,
/// not the ones the file holds.
pub(super) fn document_packet(
    document: &Document,
    catalog: Option<&Dictionary>,
    edited: Edited<'_>,
) -> Option<Vec<u8>> {
    let at = catalog?.get("Metadata").and_then(Object::as_reference)?;
    let Object::Stream(stream) = document.get(at) else {
        return None;
    };
    edited
        .packet(at)
        .or_else(|| producers_packet(document, &stream))
}

/// The actions a conversion records in `xmpMM:History`, one per kind of thing it did that the
/// file's own provenance has to carry, all at the one instant `recording.when` states. The table
/// pairs each action with the parameters its remedy recorded, and an action whose remedy recorded
/// nothing is left out; a remedy that gains a history entry adds one row here and nothing else.
/// The rewrites `named_rewrites` names, one construction for all of them, follow the table, one
/// entry each.
fn recorded_events<'a>(recording: &Recording<'a>) -> Vec<xmp::Event<'a>> {
    let Some(when) = recording.when else {
        return Vec::new();
    };
    let non_empty = |text: &'a str| (!text.is_empty()).then_some(text);
    let named_types = recording
        .edited
        .described
        .and_then(|described| described.history.as_deref());
    let actions: [(&'a str, Option<&'a str>); 38] = [
        (DEFAULT_CMYK_ACTION, recording.default_cmyk),
        (REMOVED_PROPERTIES_ACTION, non_empty(recording.removals)),
        (REMOVED_PROPERTIES_ACTION, non_empty(recording.discards)),
        (REMOVED_PROPERTIES_ACTION, non_empty(recording.history_cut)),
        (SUBSTITUTED_FONTS_ACTION, non_empty(recording.substituted)),
        (DEPARTED_ACTION, recording.departure),
        (DERIVED_ACTION, recording.derived),
        (SUPPLIED_ACTION, recording.supplied),
        (RESOLVED_ACTION, recording.resolved),
        (DECRYPTED_ACTION, recording.protection),
        (SIGNATURES_RECORDED_ACTION, recording.signatures),
        (SIGNATURES_RECORDED_ACTION, recording.permissions),
        (RECOVERED_ACTION, recording.recovered),
        (ATTACHED_ACTION, recording.attached),
        (PRESERVED_ACTION, recording.preserved),
        (PRESERVED_ACTION, recording.attachments),
        (TRANSFER_REMOVED_ACTION, recording.transfers),
        (SMOOTHING_OFF_ACTION, recording.smoothing),
        (SMOOTHING_OFF_ACTION, recording.halftone_names),
        (SMOOTHING_OFF_ACTION, recording.unselected),
        (SMOOTHING_OFF_ACTION, recording.hidden_on_hover),
        (SMOOTHING_OFF_ACTION, recording.hidden_on_screen),
        (SMOOTHING_OFF_ACTION, recording.overprint_modes),
        (SMOOTHING_OFF_ACTION, recording.default_overprint_modes),
        (SMOOTHING_OFF_ACTION, recording.as_drawn),
        (SMOOTHING_OFF_ACTION, recording.type3_widths),
        (SMOOTHING_OFF_ACTION, recording.undecodable),
        (SMOOTHING_OFF_ACTION, recording.ascii_data),
        (SMOOTHING_OFF_ACTION, recording.damaged_data),
        (SMOOTHING_OFF_ACTION, recording.limits),
        (SMOOTHING_OFF_ACTION, recording.inks),
        (HEADER_ACTION, recording.header),
        (CMAP_RESTATED_ACTION, recording.cmap),
        (CID_TO_GID_IDENTITY_ACTION, recording.cid_to_gid),
        (FONT_MAPS_AS_READ_ACTION, recording.font_maps),
        (PARENT_TREE_REBUILT_ACTION, recording.parent_tree),
        (REMOVED_PROPERTIES_ACTION, recording.modification),
        (NAMED_TYPES_ACTION, named_types),
    ];
    let named_rewrites = recording
        .named_rewrites
        .iter()
        .map(|entry| (SMOOTHING_OFF_ACTION, Some(entry.as_str())));
    actions
        .into_iter()
        .chain(named_rewrites)
        .filter_map(|(action, parameters)| {
            parameters.map(|parameters| xmp::Event {
                action,
                parameters,
                when,
            })
        })
        .collect()
}

/// The metadata stream this conversion writes, with every action it has to record in it.
///
/// ISO 19005-2 section 6.6.6 and ISO 19005-4 section 6.7.5 ask a converter to record what it did,
/// and `doc/pdf-a-conversion-limits.md` section 4.2 turns that into one entry per **Ask**. The
/// entries are appended in the order they are built, so a packet already holding a producer's
/// history keeps it and gains these after it.
pub(super) fn the_packet(
    target: Target,
    document: &Document,
    catalog: Option<&Dictionary>,
    spare: &mut Spare,
    recording: &Recording<'_>,
) -> Result<Metadata, Because> {
    let events = recorded_events(recording);
    // Nothing is prepared that no failed requirement asked for: a document needing neither the
    // schema nor an entry does not have its packet read at all, and the reason is never shown —
    // `decide` consults it only for a requirement the table answers with this rewrite.
    let Some(catalog) = catalog else {
        return Err(Because::NotBuiltYet(NO_CATALOG));
    };
    // Unreachable where the reason is read (ADR 8678): only the identification schema's rewrite
    // asks for it, and a requirement answered with that rewrite makes `recording.schema` true.
    if !recording.schema && events.is_empty() && recording.supplements.is_empty() {
        return Err(Because::NotBuiltYet(NOT_ASKED_FOR));
    }
    prepare_metadata(
        target,
        document,
        catalog,
        spare,
        recording.schema,
        recording.omit_identification,
        &events,
        (recording.supplements, recording.modification.is_some()),
        recording.edited,
    )
}

/// A packet with the empty element that keeps an entry out of it taken away, or `None` where what
/// it holds is not empty.
///
/// A packet stating no property is the empty packet, however its `rdf:RDF` is spelled, and an
/// `xmpMM:History` holding no entry records nothing, stated once or more often: a self-closing one of
/// either has no inside for an entry to go in, two leave no one place, and going without them loses
/// nothing (ADR 9854).
fn without_what_says_nothing(held: &[u8]) -> Option<Vec<u8>> {
    // A packet that does not read is not one that says nothing; the caller's refusal stands.
    let read = xmp::Xmp::parse(held).ok()?;
    if read.is_empty() {
        return Some(xmp::empty_packet());
    }
    let histories: Vec<&xmp::Value> = read
        .properties()
        .iter()
        .filter(|(name, _)| name.namespace == xmp::XMP_MM && name.local == "History")
        .map(|(_, value)| value)
        .collect();
    let nothing = histories.iter().all(|history| match history {
        xmp::Value::Text(text) => text.trim().is_empty(),
        xmp::Value::Alt(items) => items.is_empty(),
        xmp::Value::Seq(items) | xmp::Value::Bag(items) => items.is_empty(),
        xmp::Value::Structure => false,
    });
    if histories.is_empty() || !nothing {
        return None;
    }
    // A cut the packet refuses leaves it as it was, and the caller's own refusal says why.
    xmp::remove(
        held,
        &[xmp::Name {
            namespace: xmp::XMP_MM.to_owned(),
            local: "History".to_owned(),
        }],
    )
    .ok()
}

/// Prepares the metadata stream: the packet, and the object it goes in.
///
/// Two cases, and the difference between them is the whole of what makes this safe. A document
/// with a packet has it **edited in place** — `pdf_model::xmp::restate` cuts the identification
/// schema's properties out of the producer's own bytes and puts this target's in, leaving every
/// other byte alone. A document with none gets a fresh packet stating the schema and nothing
/// else. What is never done is reading a producer's packet to a value and printing it again: this
/// tree's reader keeps neither an `rdf:about` subject nor a qualifier other than `xml:lang`, so a
/// packet round-tripped through it would come back quietly poorer.
///
/// **A source's `pdfaid:amd` and `pdfaid:corr` go with the claim they stood in** (`doc/adr/6725`).
/// ISO 19005-2 section 6.6.4 has them name the amendment or corrigendum defining the version of
/// the part a file conforms to, and ISO 19005-4 section 6.7.3's Table 2 states neither. The schema
/// is restated only where an identification requirement failed, which is where the output claims
/// another part or level than the source did. That claim is this conversion's, checked against the
/// part as `pdf_archive` reads it, so an identifier naming a version nobody checked the output
/// against is not written into it; the cut of the whole namespace is what drops it. Where the
/// source already made the target's claim, the schema is not restated, a record is appended to
/// the producer's packet, and the identifiers stay as written.
#[expect(
    clippy::too_many_arguments,
    reason = "the packet's writers are each a fact about one conversion the caller cannot bundle \
              without a struct that would be built at exactly one call site — the same shape \
              `Recording` already is one level up"
)]
fn prepare_metadata(
    target: Target,
    document: &Document,
    catalog: &Dictionary,
    spare: &mut Spare,
    schema_wanted: bool,
    omit_identification: bool,
    recorded: &[xmp::Event<'_>],
    (supplements, restates_modification): (&[xmp::Supplement<'_>], bool),
    edited: Edited<'_>,
) -> Result<Metadata, Because> {
    // `A59`: a departed conversion that does not claim conformance writes no `pdfaid:*` at all, so
    // the packet is edited (the schema is restated, cutting the source's identification under both
    // namespace spellings) but the properties put in its place are none.
    let properties = if omit_identification {
        Vec::new()
    } else {
        identification_properties(target)
    };
    let schema = Schema {
        namespace: identification_uri(target),
        prefix: IDENTIFICATION_PREFIX,
        properties: &properties,
    };
    // A recorded action is *appended*, so a packet may need editing for that alone — a document
    // whose identification schema is already right and whose `DeviceCMYK` is not.
    let record = |packet: Vec<u8>| {
        // A supplement writes only into a silence, so the one property restated rather than
        // added is cut first (`doc/adr/2748`).
        let packet = if restates_modification {
            xmp::remove(
                &packet,
                &[xmp::Name {
                    namespace: xmp::XMP.to_owned(),
                    local: "ModifyDate".to_owned(),
                }],
            )
            .map_err(|error| Because::not_built_yet_from(PACKET_NOT_EDITABLE, error))?
        } else {
            packet
        };
        let packet = xmp::supplement(&packet, supplements)
            .map_err(|error| Because::not_built_yet_from(PACKET_NOT_EDITABLE, error))?;
        recorded.iter().try_fold(packet, |packet, event| {
            xmp::record(&packet, event)
                .map_err(|error| Because::not_built_yet_from(PACKET_NOT_EDITABLE, error))
        })
    };
    if let Some(at) = catalog.get("Metadata").and_then(Object::as_reference)
        && let Object::Stream(stream) = document.get(at)
        // The schema is restated into what the writers before it left rather than into the
        // producer's original — `Edited` is that order — and the producer's own bytes are what
        // it starts from only where none of them wrote. **The replacement is asked first and
        // without decoding**: a stream whose data will not decode is one whose packet is being
        // composed afresh, so asking the document for bytes there would refuse a document this
        // conversion can in fact write.
        && let Some(held) = edited.packet(at).or_else(|| {
            producers_packet(document, &stream)
        })
    {
        // ISO 14289's identification is the producer's and stays here: whether it crosses the
        // conversion is decided once every rewrite is known (`super::super::accessibility`,
        // ADR 4369), and cut where the packet is written.
        let written = |held: Vec<u8>| {
            record(if schema_wanted {
                xmp::restate(&held, &IDENTIFICATION_URIS, &schema)
                    .map_err(|error| Because::not_built_yet_from(PACKET_NOT_EDITABLE, error))?
            } else {
                held
            })
        };
        let packet = written(held.clone())
            .or_else(|because| without_what_says_nothing(&held).map_or(Err(because), written))?;
        return Ok(Metadata {
            at,
            written: None,
            packet,
        });
    }
    let at = spare
        .take(document)
        .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
    // A document with no packet at all is one whose catalog states no metadata stream, which is
    // a requirement of its own and therefore always among the failures when this line is reached.
    let packet = record(xmp::packet(&schema))?;
    Ok(Metadata {
        at,
        written: Some(metadata_stream(&Dictionary::new(), &packet)),
        packet,
    })
}

/// What §14.3.3's document information dictionary becomes, and what the packet gains from it.
///
/// ISO 19005-4 section 6.1.3 admits `/Info` only beside a `/PieceInfo`, and then holding only a
/// `/ModDate`. §14.3.3 says where the rest goes — the dictionary is deprecated "\[f]or any other
/// document level metadata" and Table 349's NOTEs name the XMP property each key pairs with — so
/// the two rows are answered by moving the values and dropping the dictionary. `doc/adr/1269`.
pub(crate) struct Information {
    /// The properties the document's packet gains, in Table 349's own key order.
    ///
    /// Additive: `pdf_model::xmp::supplement` writes only what the packet does not already state,
    /// which is the only addition §14.3.4 permits.
    pub(crate) supplements: Vec<Gained>,
    /// What became of each entry, for the report.
    pub(crate) entries: Vec<MovedEntry>,
    /// The `/ModDate` the output's own trailer still states, where the clause keeps it there.
    ///
    /// `None` is the ordinary case: the dictionary goes and `xmp:ModifyDate` carries the date.
    /// `Some` is ISO 19005-4 section 6.1.3's own carve-out — a catalog stating a `/PieceInfo`
    /// keeps the entry, because §14.5 makes it what a page-piece dictionary's `LastModified` is
    /// compared against.
    pub(crate) kept_modification_date: Option<Object>,
    /// The packet's `xmp:ModifyDate`, where it named another instant than the kept `/ModDate` and
    /// the row's `disagreeing = "discard"` restated it from the dictionary's (`doc/adr/2748`).
    ///
    /// The packet's former value, as it spelled it: the output's `xmpMM:History` records it, and
    /// the record is a condition of the restatement.
    pub(crate) restated_modification: Option<String>,
}

impl Information {
    /// The `xmpMM:History` parameters for what the packet states otherwise than the source did,
    /// where anything is: the `xmp:ModifyDate` restated, with the value that went and the clauses
    /// that decided which one stays, and the bytes each value moved without
    /// (`doc/questions/A2691`).
    pub(crate) fn restated_history(&self) -> Option<String> {
        let restated = self.restated_modification.as_ref().map(|former| format!(
            "xmp:ModifyDate {former} restated as the document information dictionary's ModDate, \
             which ISO 19005-4 section 6.1.3 keeps beside the catalog's PieceInfo and ISO 32000-2 \
             14.5 compares its LastModified against; 14.3.4 requires the two to be equivalent \
             where both are written (modification-date)"
        ));
        let left_off = self.entries.iter().filter_map(|entry| {
            let left_off = entry.left_off.as_ref()?;
            Some(format!(
                "the document information dictionary's {}",
                left_off.sentence(&entry.key)
            ))
        });
        let parts: Vec<String> = restated.into_iter().chain(left_off).collect();
        (!parts.is_empty()).then(|| parts.join("; "))
    }
}

/// One property the packet gains from the dictionary.
///
/// Owned rather than an [`xmp::Supplement`], because a carried key's local name is spelled from
/// the key itself ([`carried_local_name`]) and so is no `'static` string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Gained {
    /// The namespace URI the property belongs to.
    namespace: &'static str,
    /// The prefix to spell it with.
    prefix: &'static str,
    /// Its local name.
    local: String,
    /// Its value.
    value: String,
    /// Which of ISO 16684-1's shapes to write it in.
    form: xmp::Form,
}

impl Gained {
    /// The property as the packet writer takes it.
    pub(crate) fn supplement(&self) -> xmp::Supplement<'_> {
        xmp::Supplement {
            namespace: self.namespace,
            prefix: self.prefix,
            local: &self.local,
            value: self.value.clone(),
            form: self.form,
            language: None,
        }
    }
}

/// The namespace a document information dictionary key Table 349 does not define is carried in.
///
/// **A choice, and stated as one** (`doc/adr/2680`). ISO 32000-2 §14.3.3 sends "any other
/// document level metadata" to a metadata stream and names no property for a key Table 349 does
/// not define, and ISO 19005-4 section 6.7.2 admits any well-formed XMP. This namespace is this
/// project's, and it defines one thing about each of its properties: that its value is the text
/// string the source's document information dictionary stated under the key the local name
/// spells ([`carried_local_name`]). It says nothing about what the key means, which no file
/// states — that is `doc/adr/1269` section 5's objection, and a namespace of provenance does not
/// meet it. The path is the application's repository name, ahead of the repository's rename
/// (`doc/questions/A779`).
pub const CARRIED_INFORMATION_NAMESPACE: &str =
    "https://github.com/close2/quorra/ns/document-information/1.0/";

/// The prefix [`CARRIED_INFORMATION_NAMESPACE`] is spelled with.
pub const CARRIED_INFORMATION_PREFIX: &str = "docinfo";

/// The XMP local name a document information dictionary key is carried under, or `None` for the
/// empty key, which no XML name can spell.
///
/// ISO 16684-1 makes a property name an XML qualified name, and a §7.3.5 name may hold any byte
/// but null. So the spelling is an escape, and it is injective: an ASCII letter, digit, `-` or `.`
/// stands for itself, except that a first character that is not a letter is escaped; every other
/// byte of the name, `_` included, is written `_HH_` with its two upper-case hexadecimal digits.
/// `_` appears only as an escape's delimiter, so the key is recovered from the local name
/// byte for byte. `/WPS-ARTICLEDOI` is `docinfo:WPS-ARTICLEDOI`, `/Base#20Target` is
/// `docinfo:Base_20_Target`.
#[must_use]
pub fn carried_local_name(key: &[u8]) -> Option<String> {
    use std::fmt::Write as _;
    if key.is_empty() {
        return None;
    }
    let mut local = String::with_capacity(key.len());
    for (at, &byte) in key.iter().enumerate() {
        let plain = byte.is_ascii_alphabetic()
            || (at > 0 && (byte.is_ascii_digit() || byte == b'-' || byte == b'.'));
        if plain {
            local.push(char::from(byte));
        } else {
            // Writing into a `String` cannot fail.
            let _ = write!(local, "_{byte:02X}_");
        }
    }
    Some(local)
}

/// A Table 349 entry whose text holds a character `pdf_model::xmp::xml_admits` refuses, answered by the rows'
/// second step as a carried key's value is (`doc/adr/2681`, `doc/adr/3238`): removed and stated on
/// the appended page, removed and named in the report, or the refusal.
fn not_admitted(
    (key, spelled, value): (String, &[u8], &Object),
    not_carried: NotCarried,
) -> Result<MovedEntry, Because> {
    match not_carried {
        NotCarried::Stated(site) => Ok(entry_stated(
            (key, spelled, value),
            site,
            NOT_ADMITTED_BY_XML,
            NOT_ADMITTED_STATED,
        )),
        NotCarried::Dropped => Ok(entry_dropped(key, NOT_ADMITTED_DROPPED)),
        NotCarried::Refused => Err(Because::Declined(INFORMATION_VALUE_NOT_ADMITTED)),
    }
}

/// One entry of the document information dictionary, and where it went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovedEntry {
    /// The key, as Table 349 spells it.
    pub key: String,
    /// The XMP property it was written to, where it was written to one.
    pub property: Option<String>,
    /// What happened to it, in one clause for a person.
    pub fate: &'static str,
    /// Where `unmapped = "carry"` could not carry the value and the row's second step removed
    /// it, what was removed and where that is stated (`doc/adr/2681`); `None` everywhere else.
    pub removed: Option<RemovedInformation>,
    /// The bytes of a value that moved which hold no character and did not move with it (ADR 9857);
    /// `None` where every byte did.
    pub left_off: Option<LeftOff>,
}

impl MovedEntry {
    /// One entry as JSON.
    pub(crate) fn to_json(&self) -> Value {
        let mut fields = vec![
            ("key".to_owned(), Value::text(self.key.clone())),
            ("fate".to_owned(), Value::text(self.fate.to_owned())),
        ];
        if let Some(property) = &self.property {
            fields.push(("property".to_owned(), Value::text(property.clone())));
        }
        if let Some(removed) = &self.removed {
            fields.push(("removed".to_owned(), removed.to_json()));
        }
        if let Some(left_off) = &self.left_off {
            fields.push((
                "zero-bytes-left-off".to_owned(),
                Value::count(left_off.zeros),
            ));
            fields.push((
                "undefined-bytes-left-out".to_owned(),
                Value::count(left_off.undefined.len()),
            ));
        }
        Value::Object(fields)
    }
}

/// What becomes of a value `unmapped = "carry"` cannot carry as the dictionary stated it.
///
/// The row's second step where it names one, `doc/rfc/0014` section 3's mechanism at a row whose
/// outcome is one per entry (`doc/adr/2681`), and otherwise the row's `unreadable` answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NotCarried {
    /// Removed, and listed on the statement page under the row this names: `append-statement`.
    Stated(&'static str),
    /// Removed, and named in the report only: `discard`, as the second step or as `unreadable`.
    Dropped,
    /// The site keeps its refusal, [`INFORMATION_VALUE_NOT_CARRIED`].
    Refused,
}

/// A document information dictionary entry `unmapped = "carry"` could not carry, removed by its
/// row's second step (`doc/adr/2681`).
///
/// ISO 32000-2 §14.3.3 requires the value of a key Table 349 does not define to be a text string,
/// and ISO 19005-4 section 6.1.3 removes the dictionary, so a value that is not one has no form in
/// the packet and leaves with the dictionary. Every field is computed from the source — the key's
/// name, the value's type and size — and the value itself is never written: it is exactly what
/// has no form to be written in, which is what lets the statement page name the loss in facts. Where
/// the value moved but for bytes that hold no character, those bytes are the loss, and they are
/// written in hexadecimal digits ([`Self::undefined`], ADR 9857).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovedInformation {
    /// The information row whose second step removed it.
    pub site: &'static str,
    /// The key, written as ISO 32000-2 §7.3.5 writes a name, solidus and `#xx` escapes included.
    pub key: String,
    /// The value's type in this program's fixed words, with its size where it has one.
    pub value: String,
    /// The value's length in bytes, where it is a string.
    pub length: Option<usize>,
    /// Why it could not be carried, one of this program's fixed sentences.
    pub because: &'static str,
    /// The bytes that did not move, in hexadecimal digits with their offsets, where the rest of the
    /// value did; `None` where the whole entry is what was removed.
    pub undefined: Option<String>,
    /// The first page of the statement that lists it, zero-based, where one does.
    pub stated_on: Option<usize>,
}

impl RemovedInformation {
    /// The entry's fate, in the words the report and `xmpMM:History` print.
    #[must_use]
    pub fn sentence(&self) -> String {
        let mut out = match &self.undefined {
            Some(undefined) => format!(
                "bytes of the document information dictionary entry {} (value: {}) are left out of \
                 the packet (document-information-entry): {undefined}: {}",
                self.key, self.value, self.because
            ),
            None => format!(
                "the document information dictionary entry {} (value: {}) is removed \
                 (document-information-entry): {}",
                self.key, self.value, self.because
            ),
        };
        if let Some(page) = self.stated_on {
            // Writing into a `String` cannot fail.
            let _ = write!(
                out,
                "; its removal is stated on page {}",
                page.saturating_add(1)
            );
        }
        out
    }

    /// The removal as JSON, the page one-based as every page the report names.
    pub(crate) fn to_json(&self) -> Value {
        let mut fields = vec![
            ("site".to_owned(), Value::text(self.site)),
            ("loss".to_owned(), Value::text("document-information-entry")),
            ("key".to_owned(), Value::text(self.key.clone())),
            ("value".to_owned(), Value::text(self.value.clone())),
        ];
        if let Some(length) = self.length {
            fields.push(("length".to_owned(), Value::count(length)));
        }
        if let Some(undefined) = &self.undefined {
            fields.push(("bytes".to_owned(), Value::text(undefined.clone())));
        }
        fields.push(("because".to_owned(), Value::text(self.because)));
        if let Some(page) = self.stated_on {
            fields.push(("stated-on".to_owned(), Value::count(page.saturating_add(1))));
        }
        Value::Object(fields)
    }
}

/// Why a value is not carried: §14.3.3 asks a text string of it, and it is none.
pub(crate) const NOT_A_TEXT_STRING: &str = "ISO 32000-2 section 14.3.3 requires the \
     value of a key Table 349 does not define to be a text string, and this value is not one \
     (or its bytes contradict the encoding they claim), so the XMP packet has no form that \
     carries it as the dictionary stated it";

/// Why a value is not carried: XML 1.0 would not carry its text unchanged.
pub(crate) const NOT_CARRIED_BY_XML: &str = "the value is a text string holding a \
     character XML 1.0's Char production excludes (a control character other than a tab, a line \
     feed or a carriage return, or U+FFFE or U+FFFF), so the XMP packet cannot carry it as the \
     dictionary stated it";

/// Why a Table 349 value is not written: XML 1.0 admits no packet holding its text.
pub(crate) const NOT_ADMITTED_BY_XML: &str = "the value is a text string holding a \
     character XML 1.0's Char production excludes (a control character other than a tab, a line \
     feed or a carriage return, or U+FFFE or U+FFFF), so no XMP packet holding it is well-formed \
     and the property Table 349 names for the key cannot carry it";

/// Why a value is not carried: its key is the empty name.
pub(crate) const NO_LOCAL_NAME: &str = "the key is the empty name, which no XML name \
     can spell, so the XMP packet has no property to carry its value in";

/// A value's type in the statement page's fixed words, with its size where it has one.
fn value_type(value: &Object) -> (String, Option<usize>) {
    match value {
        Object::Null => ("null".to_owned(), None),
        Object::Boolean(_) => ("boolean".to_owned(), None),
        Object::Integer(_) => ("integer".to_owned(), None),
        Object::Real(_) => ("real number".to_owned(), None),
        Object::String(bytes) => (
            format!("string of {} bytes", bytes.len()),
            Some(bytes.len()),
        ),
        Object::Name(_) => ("name".to_owned(), None),
        Object::Array(items) => (format!("array of {} elements", items.len()), None),
        Object::Dictionary(dict) => (format!("dictionary of {} entries", dict.len()), None),
        Object::Stream(_) => ("stream".to_owned(), None),
        Object::Reference(_) => ("indirect reference to no object".to_owned(), None),
    }
}

/// The entry's value is now the packet's, under the property Table 349's NOTE names.
const MOVED: &str = "written into the XMP packet";

/// The packet already stated the property, so §14.3.4 leaves what it says alone.
const ALREADY_STATED: &str = "the packet already states this property, which §14.3.4 leaves \
     unchanged, so the dictionary's value is dropped";

/// Table 349 names no counterpart, and the configuration answered `unmapped = "carry"` or, by
/// saying nothing, took it (ADR 6533).
const CARRIED: &str = "Table 349 names no XMP property for this key and the configuration answers \
     `unmapped = \"carry\"`, or says nothing, which states it, so the value is written into the \
     XMP packet unchanged, under this converter's namespace for a dictionary key, which states \
     where the value came from and nothing about what it means";

/// `unmapped = "carry"` could not carry the value, and the row's second step stated its removal.
const STATED_REMOVED: &str = "Table 349 names no XMP property for this key and the configuration \
     answers `unmapped = \"carry\"`, or says nothing, which states it, but the value has no form the packet carries as the \
     dictionary stated it, so the row's second step removes it and the statement page states the \
     removal";

/// Table 349 names no counterpart, and the operator answered `unmapped = "discard"`.
const DROPPED: &str = "Table 349 names no XMP property for this key and the configuration \
     answers `unmapped = \"discard\"`, so the value leaves the document";

/// A Table 349 value no packet can hold, removed by the row's second step and stated.
const NOT_ADMITTED_STATED: &str = "the value holds a character XML 1.0 excludes, so the property \
     Table 349 names cannot carry it, and the row's second step removes it and the statement page \
     states the removal";

/// A Table 349 value no packet can hold, and the operator answered `discard` to it.
const NOT_ADMITTED_DROPPED: &str = "the value holds a character XML 1.0 excludes, so the property \
     Table 349 names cannot carry it, and the configuration answers `discard` (as the row's \
     second step or as `unreadable`), so the value leaves the document";

/// Why a Table 349 value no packet can hold stops the conversion.
const INFORMATION_VALUE_NOT_ADMITTED: &str = "ISO 19005-4 section 6.1.3 moves this document \
     information dictionary entry into the XMP packet under the property Table 349 names, and its \
     text holds a character XML 1.0's Char production excludes, so no packet holding it is \
     well-formed (section 6.7.2.1). The row's second step decides: `on-failure = \
     \"append-statement\"` removes the value and states the removal on an appended page, \
     `discard` there or as the `unreadable` answer drops the value and the report names the key, \
     and `stop`, which is what a row saying nothing states, keeps this refusal (doc/adr/3238)";

/// The one entry the clause leaves in the dictionary.
const KEPT: &str = "kept in the dictionary, which ISO 19005-4 section 6.1.3 admits beside the \
     catalog's PieceInfo";

/// The two keys whose value §14.3.3 makes a date rather than a text string.
const DATE_KEYS: [&str; 2] = ["CreationDate", "ModDate"];

/// Why a `/Info` key with no XMP counterpart stops the conversion.
const UNMAPPED_KEY_DECLINED: &str = "this document information dictionary states a key ISO \
     32000-2 Table 349 does not define, and Table 349's NOTEs are what name every other key's XMP \
     counterpart — so there is no property this value belongs in. The configuration's `unmapped` \
     answer decides: `carry`, which is what a row saying nothing states, writes the value into \
     the packet under this converter's namespace for a dictionary key, `discard` drops the value \
     and the report names the key, and `stop`, which this configuration states, keeps this \
     refusal";

/// Why a date this converter cannot read stops the conversion, where the value would move.
const INFORMATION_DATE_NOT_READABLE: &str = "this document information dictionary states a \
     CreationDate or ModDate that is not §7.9.4's date, so there is no instant to write into the \
     packet's own ISO 8601 spelling of one. Deciding what a malformed date meant is the repair \
     doc/questions/A48 closes, and writing the text across unconverted would put a value in \
     xmp:CreateDate that ISO 16684-1's grammar does not admit. The configuration's `unreadable` \
     answer decides: `discard` drops the value and the report names the key, and `stop`, which is \
     what a row saying nothing states, keeps this refusal";

/// Why a value that is not a string stops the conversion, where the value would move.
const INFORMATION_VALUE_NOT_TEXT: &str = "§14.3.3 requires every document information dictionary \
     entry other than CreationDate and ModDate to be a text string, and Table 349 makes Trapped a \
     name; this dictionary states one that is neither, so there is no text to carry into the \
     packet and this converter will not invent a spelling for it. The configuration's \
     `unreadable` answer decides: `discard` drops the value and the report names the key, and \
     `stop`, which is what a row saying nothing states, keeps this refusal";

/// Why a key the configuration asks to carry stops the conversion, where its value cannot be.
const INFORMATION_VALUE_NOT_CARRIED: &str = "§14.3.3 requires the value of a document \
     information dictionary key Table 349 does not define to be a text string, and the \
     configuration answers `unmapped = \"carry\"`, or says nothing, which states it; this \
     dictionary states such a key whose value \
     is not a text string (or whose bytes contradict the encoding they claim), holds a character XML 1.0's Char \
     production excludes (a control character other than a tab, a line feed or a carriage \
     return, or U+FFFE or U+FFFF), or whose name is empty, so there is no property to carry it in as the dictionary stated it. The \
     row's second step decides: `on-failure = \"append-statement\"` removes the value and states \
     the removal on an appended page (doc/adr/2681), `discard` there or as the `unreadable` answer \
     drops the value and the report names the key, and `stop`, which is what a row saying nothing \
     states, keeps this refusal";

/// Why a modification date the clause keeps beside a packet that states one stops the conversion.
///
/// No `unreadable` answer reaches it: beside a `/PieceInfo` the entry is not moved but kept, and
/// what binds it is §14.3.4's equivalence with the packet's `xmp:ModifyDate`, so a date with no
/// instant is a comparison this converter cannot make rather than a value it could drop.
const KEPT_DATE_NOT_READABLE: &str = "the catalog states a PieceInfo, so ISO 19005-4 section \
     6.1.3 keeps this document's ModDate in the dictionary and the conversion writes both \
     sources, and §14.3.4 requires the two to be fully equivalent where both are written — but \
     the packet's xmp:ModifyDate names an instant and this ModDate is not §7.9.4's date, so it \
     names none to compare";

/// The value is not of the form ISO 32000-2 states for its key, and the operator answered
/// `unreadable = "discard"`.
const UNREADABLE_DROPPED: &str = "the value is not of the form ISO 32000-2 states for this key \
     — a date that is not §7.9.4's, or neither a text string nor Trapped's name — so the property \
     Table 349 names cannot hold it, and the configuration answers `unreadable = \"discard\"`, so \
     the value leaves the document";

/// Why some bytes of a value that moved did not.
const UNDEFINED_BYTES: &str = "ISO 32000-2 §7.9.2.2's encoding of the string defines no character \
     for these bytes, so no text holds them";

/// Which of §14.3.3's two forms a value failed, so that the caller can name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unreadable {
    /// A `/CreationDate` or `/ModDate` that is not §7.9.4's date.
    Date,
    /// A value that is neither a text string nor, for `/Trapped`, a name.
    NotText,
}

impl Unreadable {
    /// The refusal a value of this kind earns where it would move into the packet.
    const fn sentence(self) -> &'static str {
        match self {
            Self::Date => INFORMATION_DATE_NOT_READABLE,
            Self::NotText => INFORMATION_VALUE_NOT_TEXT,
        }
    }

    /// The appended page's words for one that left the document instead.
    const fn stated(self) -> &'static str {
        match self {
            Self::Date => {
                "the value is not a date of ISO 32000-2 §7.9.4's form, and the property that would \
                 hold it holds a date"
            }
            Self::NotText => {
                "the value is not of the type ISO 32000-2 §14.3.3 states for its key, and the \
                 property that would hold it holds that type"
            }
        }
    }
}

/// Why a modification date the packet contradicts stops the conversion.
const MODIFICATION_DATES_DISAGREE: &str = "the catalog states a PieceInfo, so ISO 19005-4 \
     section 6.1.3 keeps this document's ModDate in the dictionary and the conversion writes both \
     sources — and §14.3.4 requires that \"the data in the document information dictionary and \
     the document level metadata stream -if both are written -are fully equivalent\". The \
     packet's xmp:ModifyDate names another instant than the dictionary's ModDate. §14.5 compares \
     the PieceInfo's LastModified against the dictionary's, so that one stays, and the \
     configuration's `disagreeing` answer decides the packet's: `discard` restates it from the \
     dictionary's and records the value that went in the file's history, and `stop`, which is \
     what a row saying nothing states, keeps this refusal";

/// The packet's modification date named another instant, and the operator answered
/// `disagreeing = "discard"`.
const RESTATED: &str = "kept in the dictionary, which ISO 19005-4 section 6.1.3 admits beside the \
     catalog's PieceInfo and ISO 32000-2 §14.5 compares its LastModified against; the packet's \
     xmp:ModifyDate named another instant, and the configuration answers `disagreeing = \
     \"discard\"`, so it is restated from this entry and the file's history records the value \
     that went";

/// The information rows' answers: `unmapped`, whether `unreadable` and `disagreeing` say
/// `discard`, and what becomes of a value `carry` cannot carry.
type Answers = (Unmapped, bool, NotCarried, bool);

/// The text one entry's string moves with, and what of its bytes does not (ADR 9857).
///
/// `None` where the value is moved or answered as it stands: it is no string, every byte of it is
/// defined, or it holds an undefined byte other than a zero at its end and the row's answer to
/// such a value is to stop. A string none of whose bytes is defined has no text to move, so it is
/// answered whole. The zero bytes at the end ask nobody (`doc/questions/A2691`).
///
/// `whole_or_nothing` is a value a byte left out of the middle of would be a guess at: a date.
fn partly_defined(
    value: &Object,
    whole_or_nothing: bool,
    not_carried: NotCarried,
) -> Option<(String, LeftOff)> {
    let bytes = value.as_string()?;
    let zeros = text_bytes::zeros_at_the_end(bytes);
    let kept = bytes.get(..bytes.len().saturating_sub(zeros))?;
    let (text, undefined) = text_bytes::defined(kept);
    let left_off = LeftOff { zeros, undefined };
    if left_off.is_empty() {
        return None;
    }
    let answered = left_off.undefined.is_empty()
        || (!whole_or_nothing && not_carried != NotCarried::Refused && !text.is_empty());
    answered.then_some((text, left_off))
}

/// What the statement page and the history say of a string part of whose bytes was not carried,
/// where the rows' second step states what it removes.
fn undefined_bytes_stated(
    left_off: &LeftOff,
    spelled: &[u8],
    value: &Object,
    not_carried: NotCarried,
) -> Option<RemovedInformation> {
    let NotCarried::Stated(site) = not_carried else {
        return None;
    };
    if left_off.undefined.is_empty() {
        return None;
    }
    let (value, length) = value_type(value);
    Some(RemovedInformation {
        site,
        key: format!("/{}", Name::new(spelled).escaped()),
        value,
        length,
        because: UNDEFINED_BYTES,
        undefined: Some(left_off.hexadecimal()),
        stated_on: None,
    })
}

/// Why a trailer's `/Info` of another type leaves the document, on the appended page.
///
/// ISO 19005-4 section 6.1.3's row fails on any value the trailer states under `/Info`, and
/// ISO 32000-2 Table 15 makes that value a dictionary. One of another type states no title and no
/// author, so it is answered as one entry whose value the packet has no form for (ADR 11582).
const INFORMATION_NOT_A_DICTIONARY: &str = "the trailer's Info entry is of another type than the \
     dictionary ISO 32000-2 Table 15 makes it, so it states no entry the XMP packet could hold";

/// The same, where the configuration answers `unreadable = "discard"` and the report alone says it.
const INFORMATION_NOT_A_DICTIONARY_DROPPED: &str = "the trailer's Info entry is of another type \
     than the dictionary ISO 32000-2 Table 15 makes it, so it states no entry the XMP packet could \
     hold, and the configuration answers `unreadable = \"discard\"`, so it leaves the document";

/// Why it stays refused where the configuration keeps the refusal of a value nothing can hold.
const INFORMATION_NOT_A_DICTIONARY_DECLINED: &str = "the trailer's Info entry is of another type \
     than the dictionary ISO 32000-2 Table 15 makes it, so it states no entry the XMP packet could \
     hold; `unreadable = \"discard\"` at this row drops it, and the row's second step states it on \
     an appended page (ADR 11582)";

/// A stream dictionary's own entries (ISO 32000-2 Table 5, and its type), which say how the stream
/// is read and nothing about a document.
const STREAM_KEYS: [&str; 8] = [
    "Length",
    "Filter",
    "DecodeParms",
    "F",
    "FFilter",
    "FDecodeParms",
    "DL",
    "Type",
];

/// The entries of the trailer's `/Info`, and what is said of the value itself where it is not the
/// dictionary ISO 32000-2 Table 15 makes it: a stream's dictionary states entries all the same,
/// and a value of another type none (ADR 11582).
fn information_stated(
    document: &Document,
    (discard_unreadable, not_carried): (bool, NotCarried),
) -> Result<(Dictionary, Option<MovedEntry>), Because> {
    let value = document.get_key(document.trailer(), "Info");
    let entries = match &value {
        Object::Dictionary(info) => return Ok((info.clone(), None)),
        Object::Null => return Ok((Dictionary::new(), None)),
        Object::Stream(stream) => {
            let mut info = stream.dict.clone();
            for key in STREAM_KEYS {
                info.remove(key);
            }
            info
        }
        _ => Dictionary::new(),
    };
    let key = "Info".to_owned();
    let itself = match not_carried {
        NotCarried::Stated(site) => entry_stated(
            (key, b"Info", &value),
            site,
            INFORMATION_NOT_A_DICTIONARY,
            STATED_REMOVED,
        ),
        NotCarried::Refused if !discard_unreadable => {
            return Err(Because::Declined(INFORMATION_NOT_A_DICTIONARY_DECLINED));
        }
        NotCarried::Dropped | NotCarried::Refused => {
            entry_dropped(key, INFORMATION_NOT_A_DICTIONARY_DROPPED)
        }
    };
    Ok((entries, Some(itself)))
}

/// Moves §14.3.3's document information dictionary into the XMP packet.
///
/// **Nothing is decided about a value.** Each entry is written under the property Table 349's own
/// NOTE names for its key, spelled the way ISO 16684-1 spells that property's shape; a date is
/// converted between the two grammars §7.9.4 and ISO 16684-1 define and nothing else changes. The
/// packet is supplemented rather than rewritten, so a property the producer already stated stands
/// — §14.3.4's instruction, made structural by `pdf_model::xmp::supplement` having no way to
/// overwrite.
pub(super) fn prepare_information(
    document: &Document,
    catalog: Option<&Dictionary>,
    packet: Option<&[u8]>,
    (unmapped, discard_unreadable, not_carried, restate_disagreeing): Answers,
) -> Result<Information, Because> {
    let Some(catalog) = catalog else {
        return Err(Because::NotBuiltYet(NO_CATALOG));
    };
    // A trailer naming an object that does not exist states no dictionary, and §7.3.9 says what
    // that is: "[a]n indirect object reference (see 7.3.10, "Indirect objects") to a nonexistent
    // object shall be treated the same as a null object". So it moves what an empty dictionary
    // moves, which is nothing, and the key goes with it (`doc/adr/2358`).
    let (info, itself) = information_stated(document, (discard_unreadable, not_carried))?;
    if unmapped == Unmapped::ExtensionSchema {
        return Err(Because::NotBuiltYet(UNMAPPED_NEEDS_A_NAMESPACE));
    }
    // ISO 19005-4 section 6.1.3's carve-out, and §14.5 is its reason: a page-piece dictionary's
    // `LastModified` is compared against this date, so a catalog holding private data keeps it.
    let keeps = document.get_key(catalog, "PieceInfo").as_dict().is_some();
    let stated = packet.and_then(|bytes| xmp::Xmp::parse(bytes).ok());
    let mut supplements = Vec::new();
    let mut entries: Vec<MovedEntry> = itself.into_iter().collect();
    let mut kept_modification_date = None;
    let mut restated_modification = None;
    for (name, stated_value) in info.iter() {
        // §7.3.5 makes a name a sequence of bytes, so an entry is read as it is met and never
        // looked up by its key's text, which a name that is not UTF-8 has none of (ADR 9625).
        let spelled = name.as_bytes();
        let key = String::from_utf8_lossy(spelled).into_owned();
        let value = document.resolve(stated_value);
        if matches!(value, Object::Null) {
            continue;
        }
        let Some(&(_, namespace, prefix, local, form)) =
            TABLE_349.iter().find(|(name, ..)| *name == key)
        else {
            unmapped_entry(
                (key, spelled, &value),
                (unmapped, not_carried),
                stated.as_ref(),
                (&mut entries, &mut supplements),
            )?;
            continue;
        };
        let property = format!("{prefix}:{local}");
        if key == "ModDate" && keeps {
            // §14.3.4's fourth rule binds where the packet states the date too (`doc/adr/2748`);
            // where it states none, the entry stays as written and is never read (`doc/adr/2358`).
            let already = stated.as_ref().and_then(|xmp| xmp.text(namespace, local));
            let fate = kept_modification(
                (&value, already, restate_disagreeing),
                (namespace, prefix, local, form),
                (&mut supplements, &mut restated_modification),
            )?;
            kept_modification_date = Some(value.clone());
            entries.push(MovedEntry {
                left_off: None,
                removed: None,
                key,
                property: Some(property),
                fate,
            });
            continue;
        }
        entries.push(table_349_entry(
            (key, spelled, &value),
            (namespace, prefix, local, form),
            (discard_unreadable, not_carried),
            stated.as_ref(),
            &mut supplements,
        )?);
    }
    // An empty dictionary, or one whose every entry is null and so absent (§7.3.9), moves
    // nothing into the packet: the trailer's key is all that goes, which is what the clause asks.
    Ok(Information {
        supplements,
        entries,
        kept_modification_date,
        restated_modification,
    })
}

/// One entry under a key Table 349 names, moved to the property its NOTE pairs the key with, or
/// answered as the row says where the value has no form there.
fn table_349_entry(
    (key, spelled, value): (String, &[u8], &Object),
    (namespace, prefix, local, form): (&'static str, &'static str, &'static str, xmp::Form),
    (discard_unreadable, not_carried): (bool, NotCarried),
    stated: Option<&xmp::Xmp>,
    supplements: &mut Vec<Gained>,
) -> Result<MovedEntry, Because> {
    // `/Trapped` is a name, whose bytes no text string encoding reads.
    let partly = if key == "Trapped" {
        None
    } else {
        // A row that drops a value it cannot read drops the bytes it cannot read.
        let not_carried = match not_carried {
            NotCarried::Refused if discard_unreadable => NotCarried::Dropped,
            answer => answer,
        };
        partly_defined(value, DATE_KEYS.contains(&key.as_str()), not_carried)
    };
    let (moved, left_off) = match partly {
        Some((text, left_off)) => (
            Object::String(pdf_syntax::text_string::encode_text_string(&text).into()),
            Some(left_off),
        ),
        None => (value.clone(), None),
    };
    let text = match information_value(&moved, &key) {
        Ok(text) => text,
        // The value has no home the property's form admits, so it is the operator's to drop, as a
        // key Table 349 names nothing for is (`doc/adr/2358`), or to state on the appended page.
        Err(_) if discard_unreadable => return Ok(entry_dropped(key, UNREADABLE_DROPPED)),
        Err(unreadable) => {
            let NotCarried::Stated(site) = not_carried else {
                return Err(Because::Declined(unreadable.sentence()));
            };
            let because = unreadable.stated();
            return Ok(entry_stated(
                (key, spelled, value),
                site,
                because,
                STATED_REMOVED,
            ));
        }
    };
    // A character XML 1.0 excludes leaves no packet well-formed, so the value has no home in
    // any packet and is answered as a carried key's value is (`doc/adr/3238`).
    if !xmp::xml_admits(&text) {
        return not_admitted((key, spelled, value), not_carried);
    }
    // Where the packet states the property already, its value stands and nothing of this one
    // moved, so nothing was left off it.
    let already = stated.is_some_and(|xmp| xmp.value(namespace, local).is_some());
    let left_off = left_off.filter(|_| !already);
    if !already {
        supplements.push(Gained {
            namespace,
            prefix,
            local: local.to_owned(),
            value: text,
            form,
        });
    }
    Ok(MovedEntry {
        removed: left_off
            .as_ref()
            .and_then(|left_off| undefined_bytes_stated(left_off, spelled, value, not_carried)),
        left_off,
        key,
        property: Some(format!("{prefix}:{local}")),
        fate: if already { ALREADY_STATED } else { MOVED },
    })
}

/// An entry that left the document with its dictionary and is named in the report alone.
const fn entry_dropped(key: String, fate: &'static str) -> MovedEntry {
    MovedEntry {
        left_off: None,
        removed: None,
        key,
        property: None,
        fate,
    }
}

/// An entry that left the document with its dictionary and is stated on the appended page by its
/// key, its value's type and size, and `because`.
fn entry_stated(
    (key, spelled, value): (String, &[u8], &Object),
    site: &'static str,
    because: &'static str,
    fate: &'static str,
) -> MovedEntry {
    let (value, length) = value_type(value);
    MovedEntry {
        left_off: None,
        key,
        property: None,
        fate,
        removed: Some(RemovedInformation {
            site,
            key: format!("/{}", Name::new(spelled).escaped()),
            value,
            length,
            because,
            undefined: None,
            stated_on: None,
        }),
    }
}

/// A key Table 349 does not define, answered by the configuration's `unmapped` word.
///
/// `discard` drops it and names it; `carry` writes it under [`CARRIED_INFORMATION_NAMESPACE`],
/// or hands a value it cannot carry as stated to [`NotCarried`] — the row's second step, which
/// removes it and states it (`doc/adr/2681`), or `unreadable`'s answer; `stop` and the
/// recognised, unbuilt `extension-schema` refuse by name (`doc/adr/1269`, `doc/adr/2680`).
fn unmapped_entry(
    (key, spelled, value): (String, &[u8], &Object),
    (unmapped, not_carried): (Unmapped, NotCarried),
    stated: Option<&xmp::Xmp>,
    (entries, supplements): (&mut Vec<MovedEntry>, &mut Vec<Gained>),
) -> Result<(), Because> {
    match unmapped {
        Unmapped::Discard => {
            entries.push(MovedEntry {
                left_off: None,
                removed: None,
                key,
                property: None,
                fate: DROPPED,
            });
        }
        Unmapped::Carry => {
            let partly = partly_defined(value, false, not_carried);
            let kept = partly.as_ref().map(|(text, _)| {
                Object::String(pdf_syntax::text_string::encode_text_string(text).into())
            });
            let left_off = partly.map(|(_, left_off)| left_off);
            match carried(kept.as_ref().unwrap_or(value), spelled, stated) {
                Ok(Some(gained)) => {
                    entries.push(MovedEntry {
                        removed: left_off.as_ref().and_then(|left_off| {
                            undefined_bytes_stated(left_off, spelled, value, not_carried)
                        }),
                        left_off,
                        key,
                        property: Some(format!("{}:{}", gained.prefix, gained.local)),
                        fate: CARRIED,
                    });
                    supplements.push(gained);
                }
                Ok(None) => entries.push(MovedEntry {
                    left_off: None,
                    removed: None,
                    property: carried_local_name(spelled)
                        .map(|local| format!("{CARRIED_INFORMATION_PREFIX}:{local}")),
                    key,
                    fate: ALREADY_STATED,
                }),
                Err(because) => match not_carried {
                    NotCarried::Stated(site) => entries.push(entry_stated(
                        (key, spelled, value),
                        site,
                        because,
                        STATED_REMOVED,
                    )),
                    NotCarried::Dropped => entries.push(entry_dropped(key, UNREADABLE_DROPPED)),
                    NotCarried::Refused => {
                        return Err(Because::Declined(INFORMATION_VALUE_NOT_CARRIED));
                    }
                },
            }
        }
        Unmapped::ExtensionSchema | Unmapped::Stop => {
            return Err(Because::Declined(UNMAPPED_KEY_DECLINED));
        }
    }
    Ok(())
}

/// A key Table 349 does not define, as the property that carries it.
///
/// `Ok(None)` where the packet already states the property, which §14.3.4 leaves as it is;
/// `Err`, with the reason in the statement page's words, where the value cannot be carried as the
/// dictionary stated it — not a §7.9.2.2 text
/// string, which §14.3.3 requires of it (a string whose bytes contradict their encoding, such as
/// a byte Table D.2 leaves undefined, is not one), or holding a character XML 1.0's `Char`
/// production excludes (`pdf_model::xmp::xml_admits`) — or the key is empty and so has no local
/// name. A carriage return is carried: the packet's writer spells it as a character reference,
/// which XML's end-of-line handling leaves as it is (`doc/adr/3254`).
fn carried(
    value: &Object,
    key: &[u8],
    stated: Option<&xmp::Xmp>,
) -> Result<Option<Gained>, &'static str> {
    let local = carried_local_name(key).ok_or(NO_LOCAL_NAME)?;
    let bytes = value.as_string().ok_or(NOT_A_TEXT_STRING)?;
    if !pdf_syntax::text_string::is_text_string(bytes) {
        return Err(NOT_A_TEXT_STRING);
    }
    let text = pdf_syntax::text_string::text_string(bytes);
    if !xmp::xml_admits(&text) {
        return Err(NOT_CARRIED_BY_XML);
    }
    if stated.is_some_and(|xmp| xmp.value(CARRIED_INFORMATION_NAMESPACE, &local).is_some()) {
        return Ok(None);
    }
    Ok(Some(Gained {
        namespace: CARRIED_INFORMATION_NAMESPACE,
        prefix: CARRIED_INFORMATION_PREFIX,
        local,
        value: text,
        form: xmp::Form::Simple,
    }))
}

/// One entry's value as the text the packet is to carry.
///
/// Three shapes, and each is Table 349's. A date becomes ISO 16684-1's spelling of the same
/// instant; `/Trapped` is a name, whose three values Table 349 fixes; everything else is a
/// §7.9.2.2 text string. Anything else is [`Unreadable`], and nothing guesses at a spelling: a
/// name under a text key, a string under `/Trapped`, and a string holding a byte or a sequence
/// its encoding does not define, which would reach the packet as a replacement character.
///
/// **A date is read as a text string first.** §7.9.4 makes it "a text string value", and its
/// NOTE 1 says where the grammar applies: "\[t]he description above relates to the text string
/// value after appropriate processing" — so a date written in UTF-16BE or with §7.9.2.2's UTF-8
/// lead bytes is the same date as the one written in `PDFDocEncoding` (`doc/adr/2358`).
fn information_value(value: &Object, key: &str) -> Result<String, Unreadable> {
    if DATE_KEYS.contains(&key) {
        return information_date(value).map(|date| xmp::spelled_date(&date));
    }
    if key == "Trapped" {
        let name = value.as_name().and_then(Name::as_str);
        return name.map(str::to_owned).ok_or(Unreadable::NotText);
    }
    let text = value.as_string().ok_or(Unreadable::NotText)?;
    if !pdf_syntax::text_string::is_text_string(text) {
        return Err(Unreadable::NotText);
    }
    Ok(pdf_syntax::text_string::text_string(text))
}

/// What becomes of the kept `/ModDate` beside the packet's `xmp:ModifyDate` (`already`): its
/// fate, and where the two name different instants and the operator answered `disagreeing =
/// "discard"`, the packet's former value into `restated` and the property restating it onto
/// `supplements`.
///
/// §14.5 compares a data dictionary's `LastModified` with the dictionary's entry and with nothing
/// in the packet, so the dictionary's stays and the packet's is the one restated (`doc/adr/2748`).
/// The restated property is spelled with a zone, so the output's own pair names one instant and a
/// second conversion keeps it.
fn kept_modification(
    (value, already, restate_disagreeing): (&Object, Option<&str>, bool),
    (namespace, prefix, local, form): (&'static str, &'static str, &str, xmp::Form),
    (supplements, restated): (&mut Vec<Gained>, &mut Option<String>),
) -> Result<&'static str, Because> {
    let Some(already) = already else {
        return Ok(KEPT);
    };
    let kept = information_date(value).map_err(|_| Because::NotBuiltYet(KEPT_DATE_NOT_READABLE))?;
    if names_the_same_instant(kept, already) {
        return Ok(KEPT);
    }
    if !restate_disagreeing {
        return Err(Because::NotBuiltYet(MODIFICATION_DATES_DISAGREE));
    }
    supplements.push(Gained {
        namespace,
        prefix,
        local: local.to_owned(),
        value: xmp::spelled_date(&kept),
        form,
    });
    *restated = Some(already.to_owned());
    Ok(RESTATED)
}

/// A `/CreationDate` or `/ModDate` read as §7.9.4's date, after §7.9.2.2's text string decoding.
fn information_date(value: &Object) -> Result<pdf_syntax::Date, Unreadable> {
    let text = value.as_string().ok_or(Unreadable::NotText)?;
    pdf_syntax::Date::parse(&pdf_syntax::text_string::text_string(text)).ok_or(Unreadable::Date)
}

/// Whether an XMP date names the instant a §7.9.4 date names, to the second.
///
/// §14.3.4 asks for the two sources to be "fully equivalent", which is a statement about the
/// date and not about its spelling: `2006-09-22T09:41-07:00` and `D:20060922094100-07'00'` are one
/// instant. ISO 16684-1's Date is the W3C note on date and time formats it references (year, then
/// optionally month, day, hours and minutes, seconds, and a decimal fraction, a zone designator
/// following any time), and a field it leaves out is read with §7.9.4's own default for it — month
/// and day 1, every other field zero — which is the default the dictionary's date was read with.
/// A fraction that is not zero names no whole second, so no §7.9.4 date is equivalent to it.
///
/// **The two sides read an absent zone differently, and each by its own standard**
/// (`doc/adr/4145`). On the dictionary's side Errata Collection 3's Issue #251, which the working
/// group approved and which is therefore §7.9.4's text, states that "the missing timezone offset
/// shall be assumed to be the same as Greenwich Mean Time's timezone offset (+0'00)", so a
/// `/ModDate` stating none names the UTC instant, as [`pdf_syntax::Date::instant`] reads it and as
/// `pdf_model::xmp::spelled_date` writes it (`doc/adr/3720`). On the packet's side ISO 16684-1
/// leaves a missing zone unknown and has a processor assume nothing about it, so an XMP date
/// stating none names no instant, and nothing is equivalent to it.
fn names_the_same_instant(kept: pdf_syntax::Date, packet: &str) -> bool {
    xmp_date(packet).is_some_and(|stated| {
        stated.offset.is_some()
            && stated.instant() == kept.instant()
            && stated.second == kept.second
    })
}

/// An XMP Date (ISO 16684-1, the W3C note's forms) in §7.9.4's fields, or `None` for text that is
/// not one or that names a fraction of a second.
pub(crate) fn xmp_date(text: &str) -> Option<pdf_syntax::Date> {
    xmp_date_to_the_second(text)
        .filter(|(_, fraction)| !fraction)
        .map(|(date, _)| date)
}

/// An XMP Date in §7.9.4's fields, and whether it names a fraction of a second those fields have no
/// room for; `None` for text that is not one.
pub(crate) fn xmp_date_to_the_second(text: &str) -> Option<(pdf_syntax::Date, bool)> {
    /// `width` ASCII digits at the front of `text`, and what follows them.
    fn digits(text: &str, width: usize) -> Option<(u32, &str)> {
        let (head, rest) = (text.get(..width)?, text.get(width..)?);
        head.bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| head.parse().ok())
            .flatten()
            .map(|value| (value, rest))
    }
    /// One `-` or `:` separated field after the first, where the text continues with one.
    fn field(text: &str, separator: char, width: usize) -> Option<(Option<u32>, &str)> {
        match text.strip_prefix(separator) {
            Some(rest) => digits(rest, width).map(|(value, rest)| (Some(value), rest)),
            None => Some((None, text)),
        }
    }
    let narrow = |value: Option<u32>, default: u8| -> Option<u8> {
        value.map_or(Some(default), |value| u8::try_from(value).ok())
    };
    let (year, rest) = digits(text, 4)?;
    let (month, rest) = field(rest, '-', 2)?;
    let (day, rest) = if month.is_some() {
        field(rest, '-', 2)?
    } else {
        (None, rest)
    };
    let (mut hour, mut minute, mut second, mut offset) = (None, None, None, None);
    let mut has_fraction = false;
    let mut rest = rest;
    if let Some(time) = rest.strip_prefix('T') {
        day?;
        let (h, after) = digits(time, 2)?;
        let (m, after) = digits(after.strip_prefix(':')?, 2)?;
        let (s, after) = field(after, ':', 2)?;
        let after = match after.strip_prefix('.') {
            Some(fraction) => {
                let end = fraction
                    .find(|c: char| !c.is_ascii_digit())
                    .unwrap_or(fraction.len());
                let (places, after) = fraction.split_at(end);
                if places.is_empty() || s.is_none() {
                    return None;
                }
                has_fraction = places.bytes().any(|byte| byte != b'0');
                after
            }
            None => after,
        };
        (hour, minute, second) = (Some(h), Some(m), s);
        rest = after;
        offset = match rest {
            "" => None,
            "Z" => Some(0),
            zone => {
                let (sign, zone) = match zone.split_at_checked(1)? {
                    ("+", zone) => (1, zone),
                    ("-", zone) => (-1, zone),
                    _ => return None,
                };
                let (h, zone) = digits(zone, 2)?;
                let (m, zone) = digits(zone.strip_prefix(':')?, 2)?;
                if !zone.is_empty() || h > 23 || m > 59 {
                    return None;
                }
                i16::try_from(h.checked_mul(60)?.checked_add(m)?)
                    .ok()?
                    .checked_mul(sign)
            }
        };
        rest = "";
    }
    if !rest.is_empty() {
        return None;
    }
    let date = pdf_syntax::Date {
        year: i32::try_from(year).ok()?,
        month: narrow(month, 1)?,
        day: narrow(day, 1)?,
        hour: narrow(hour, 0)?,
        minute: narrow(minute, 0)?,
        second: narrow(second, 0)?,
        offset,
    };
    let valid = (1..=12).contains(&date.month)
        && (1..=31).contains(&date.day)
        && date.hour < 24
        && date.minute < 60
        && date.second < 60;
    valid.then_some((date, has_fraction))
}

/// One metadata stream, with the two entries §14.3.2's Table 347 requires of it.
///
/// `/Type`:
///
/// > ( Required ) The type of PDF object that this dictionary describes; shall be Metadata for a
/// > metadata stream.
///
/// `/Subtype`:
///
/// > ( Required ) The type of metadata stream that this dictionary describes; shall be XML .
///
/// The packet is written uncompressed, which is what §14.3.2's own EXAMPLE shows and what leaves
/// a document's metadata legible to a reader that is not a PDF parser. Any filter the source's
/// stream stated goes with the bytes it decoded, and so does Table 5's `/DL`, their length.
pub(crate) fn metadata_stream(from: &Dictionary, packet: &[u8]) -> Object {
    let mut dict = from.clone();
    for key in ["Filter", "DecodeParms", "DL"] {
        dict.remove(key);
    }
    dict.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"Metadata"[..])),
    );
    dict.insert(
        Name::new(&b"Subtype"[..]),
        Object::Name(Name::new(&b"XML"[..])),
    );
    dict.insert(
        Name::new(&b"Length"[..]),
        Object::Integer(i64::try_from(packet.len()).unwrap_or(i64::MAX)),
    );
    Object::Stream(std::sync::Arc::new(Stream {
        dict,
        data: packet.to_vec().into(),
        decryption_failed: false,
    }))
}

/// Why a packet header this conversion could not edit refuses the document.
const HEADER_NOT_EDITABLE: &str = "an XMP packet in this file states the deprecated bytes or \
     encoding attribute in its header, and this conversion cannot cut it out: the packet is not \
     one this tree can decode, its header is written in one of the wide encodings ISO 16684-1 \
     admits — where a byte-level cut would leave the padding it does not understand — or the \
     attribute's value has no quotation marks to cut to. Both attributes describe the packet's \
     own framing, so a cut that could be made would lose nothing at all";

/// Why a header that still states an attribute afterwards refuses the document.
const HEADER_NOT_CUT: &str = "a deprecated XMP packet header attribute this conversion removed is \
     still in the header afterwards, so the packet is half-edited rather than corrected — and a \
     half-edited packet is not written at all, which is the rule the property removal beside it \
     already follows";

/// How far into a packet the header is looked for.
///
/// `pdf_archive`'s own figure, and it has to be: a header this preparation did not find in the
/// window the validator searched is a header whose attribute the output's verdict would still
/// report.
const HEADER_SCAN: usize = 4096;

/// The XMP packets whose headers lose a deprecated attribute.
///
/// ISO 19005-2 section 6.6.2.1, ISO 19005-4 section 6.7.2.1. **Prepared before every other edit
/// to a packet**, because the other two rewrite the RDF this header wraps and the cut has to be
/// made once, on bytes the later writers then carry: `prepare_properties` starts from what this
/// left and [`the_packet`] from what that left in turn.
#[derive(Debug, Default)]
pub(crate) struct Headers {
    /// The packet each metadata stream is to carry in place of the one it holds.
    pub(crate) packets: BTreeMap<ObjectId, Vec<u8>>,
    /// The streams whose header lost an attribute, which is
    /// [`super::super::rewrite::Rewrite::PacketHeaderAttributes`].
    pub(crate) header_cut: BTreeSet<ObjectId>,
    /// The streams whose packet lost character data ISO 16684-1 section 7.2 admits nowhere, which
    /// is [`super::super::rewrite::Rewrite::StrayCharacterDataRemoved`] (`doc/adr/3913`).
    pub(crate) strays_cut: BTreeSet<ObjectId>,
    /// The streams whose packet is restated in UTF-8 from UTF-16 or UTF-32 because part 4 holds it
    /// to UTF-8, which is [`super::super::rewrite::Rewrite::PacketRestatedInUtf8`]
    /// (`doc/adr/6373`).
    pub(crate) restated: BTreeSet<ObjectId>,
    /// The streams whose packet's header had a NUL as its `begin` value and carries U+FEFF there,
    /// which is [`super::super::rewrite::Rewrite::PacketHeaderBeginRespelled`] (ADR 6429).
    pub(crate) begins_respelled: BTreeSet<ObjectId>,
}

impl Headers {
    /// The edited packet for one stream, where this preparation edited it.
    pub(crate) fn packet(&self, at: ObjectId) -> Option<&Vec<u8>> {
        self.packets.get(&at)
    }
}

/// Which of the framing edits [`prepare_headers`] is asked to make: two cuts and a restatement.
#[derive(Debug, Clone, Copy)]
pub(super) struct Framing {
    /// ISO 19005-2 section 6.6.2.1's deprecated header attributes.
    pub(super) headers: bool,
    /// The character data ISO 16684-1 section 7.2 admits outside no simple value.
    pub(super) strays: bool,
    /// ISO 19005-4 section 6.7.2.1's encoding: a packet in UTF-16 or UTF-32 restated in UTF-8.
    pub(super) encodings: bool,
}

/// Cuts the deprecated attributes out of every packet header the validator reported one in.
///
/// **Nothing is judged here.** Which streams state one is `pdf_archive`'s finding; what this
/// decides is only whether the cut can be made, and a header still holding an attribute
/// afterwards refuses the document rather than leaving it half-edited. The same pass carries a
/// packet [`prepare_fresh_packets`] passed over with its header's `begin` value respelled
/// ([`respell_begins`]), which no row asks for by name.
pub(super) fn prepare_headers(
    document: &Document,
    input: &pdf_archive::Report,
    fresh: Option<&Fresh>,
    framing: Framing,
) -> Result<Headers, Because> {
    let mut headers = Headers::default();
    if framing.headers {
        cut_headers(document, input, fresh, &mut headers)?;
    }
    if framing.strays {
        cut_stray_character_data(document, input, fresh, &mut headers)?;
    }
    if framing.encodings {
        restate_encodings(document, input, fresh, &mut headers)?;
    }
    // Asked by no row of its own: the replacement decided it when it passed a packet over.
    if fresh.is_some_and(|fresh| !fresh.respelled.is_empty()) {
        respell_begins(document, fresh, &mut headers)?;
    }
    Ok(headers)
}

/// The `begin` half of [`prepare_headers`]: every packet [`prepare_fresh_packets`] passed over
/// because respelling its header's `begin` value answers it is written as [`producers_packet`]
/// respells it, with U+FEFF there (ADR 6429).
///
/// A packet one of the edits above already took is respelled already, because each starts from
/// [`producers_packet`], so it is recorded rather than edited again. Read back rather than
/// trusted, `prepare_properties`' rule: a packet that still breaks one of the three packet rules
/// refuses the document rather than being written as though the respelling had answered it.
fn respell_begins(
    document: &Document,
    fresh: Option<&Fresh>,
    headers: &mut Headers,
) -> Result<(), Because> {
    for &at in fresh.map(|fresh| &fresh.respelled).into_iter().flatten() {
        let packet = match headers.packets.entry(at) {
            Entry::Occupied(edited) => edited.into_mut(),
            Entry::Vacant(vacant) => {
                let Object::Stream(stream) = document.get(at) else {
                    return Err(Because::NotBuiltYet(BEGIN_NOT_RESPELLED));
                };
                vacant.insert(
                    producers_packet(document, &stream)
                        .ok_or(Because::NotBuiltYet(BEGIN_NOT_RESPELLED))?,
                )
            }
        };
        if !pdf_archive::packet_faults(packet).is_empty() {
            return Err(Because::NotBuiltYet(BEGIN_NOT_RESPELLED));
        }
        headers.begins_respelled.insert(at);
    }
    Ok(())
}

/// Why a packet whose header's `begin` value is a NUL is not carried respelled.
const BEGIN_NOT_RESPELLED: &str = "an XMP packet in this file has a NUL as its header's begin \
     value, which XML 1.0 section 2.2 admits nowhere, and this conversion cannot carry it with \
     U+FEFF there: the stream is no longer a stream it can read, or the packet read back after \
     the edits made to it still breaks the XMP grammar or data model. The respelling would have \
     changed no property, value or character (ADR 6429)";

/// The encoding half of [`prepare_headers`]: every packet part 4's encoding row failed at is
/// written as [`producers_packet`] restates it, in UTF-8.
///
/// A packet one of the two cuts edited is in UTF-8 already, because each cut starts from
/// [`producers_packet`], so it is recorded rather than edited again. Read back rather than
/// trusted, `prepare_properties`' rule: bytes that are still not UTF-8 refuse the document rather
/// than being written as though they had been restated.
fn restate_encodings(
    document: &Document,
    input: &pdf_archive::Report,
    fresh: Option<&Fresh>,
    headers: &mut Headers,
) -> Result<(), Because> {
    let (at, elsewhere) = sites::objects_named(input, &[ENCODING_REQUIREMENT])?;
    if elsewhere {
        return Err(Because::NotBuiltYet(PACKET_NOT_RESTATED));
    }
    for at in at {
        // A replaced packet is composed in UTF-8 and holds none of the producer's bytes.
        if fresh.is_some_and(|fresh| fresh.packet(at).is_some()) {
            continue;
        }
        let packet = match headers.packets.entry(at) {
            Entry::Occupied(edited) => edited.into_mut(),
            Entry::Vacant(vacant) => {
                let Object::Stream(stream) = document.get(at) else {
                    return Err(Because::NotBuiltYet(PACKET_NOT_RESTATED));
                };
                vacant.insert(
                    producers_packet(document, &stream)
                        .ok_or(Because::NotBuiltYet(PACKET_NOT_RESTATED))?,
                )
            }
        };
        if std::str::from_utf8(packet).is_err() {
            return Err(Because::NotBuiltYet(PACKET_NOT_RESTATED));
        }
        headers.restated.insert(at);
    }
    Ok(())
}

/// ISO 19005-4 section 6.7.2.1's row the restatement answers.
const ENCODING_REQUIREMENT: &str = "metadata/xmp-packets-encoded-as-utf-8";

/// Why a packet part 4 holds to UTF-8 is not restated.
const PACKET_NOT_RESTATED: &str = "an XMP packet in this file is not UTF-8, which ISO 32000-2 \
     §14.3.2 as the working group's Issue #296 corrects it asks of all XMP metadata in a PDF/A-4 \
     file, and this conversion cannot restate it: no byte-order mark names its encoding, its \
     bytes do not decode as the mark says, its XML declaration names another encoding than the \
     mark does, which XML 1.0 section 4.3.3 makes an error of the packet itself, or the finding \
     names no metadata stream. A packet \
     this tree cannot read fails metadata/xmp-packets-well-formed as well, whose fresh packet, \
     with remedy = \"preserve\" keeping the original, answers both";

/// The header half of [`prepare_headers`].
fn cut_headers(
    document: &Document,
    input: &pdf_archive::Report,
    fresh: Option<&Fresh>,
    headers: &mut Headers,
) -> Result<(), Because> {
    let sites = sites::packet_headers(input)?;
    for at in sites.at {
        // A stream whose packet is being replaced outright has no header of the producer's left
        // to cut: the fresh packet states none of the deprecated attributes by construction, so
        // editing this one would be editing bytes nothing will write.
        if fresh.is_some_and(|fresh| fresh.packet(at).is_some()) {
            continue;
        }
        let Object::Stream(stream) = document.get(at) else {
            return Err(Because::NotBuiltYet(HEADER_NOT_EDITABLE));
        };
        let Some(bytes) = producers_packet(document, &stream) else {
            return Err(Because::NotBuiltYet(HEADER_NOT_EDITABLE));
        };
        let cut = without_deprecated_header_attributes(&bytes)
            .ok_or(Because::NotBuiltYet(HEADER_NOT_EDITABLE))?;
        // Read back rather than trusted, which is `prepare_properties`'s rule: the writer says
        // what it cut and the packet says what it holds, and only the second is what a validator
        // sees.
        if states_a_deprecated_header_attribute(&cut) {
            return Err(Because::NotBuiltYet(HEADER_NOT_CUT));
        }
        headers.packets.insert(at, cut);
        headers.header_cut.insert(at);
    }
    Ok(())
}

/// The character-data half of [`prepare_headers`]: every packet the validator found stray
/// character data in loses it, in the bytes the header cut left where it edited the same packet.
///
/// Read back by the validator's own reading, `prepare_properties`' rule: a packet that still
/// holds a stray run afterwards, or that no longer states the properties it stated, is refused
/// rather than written half-edited.
fn cut_stray_character_data(
    document: &Document,
    input: &pdf_archive::Report,
    fresh: Option<&Fresh>,
    headers: &mut Headers,
) -> Result<(), Because> {
    let (at, elsewhere) = sites::objects_named(input, &[STRAYS_REQUIREMENT])?;
    if elsewhere {
        return Err(Because::NotBuiltYet(STRAYS_NOT_CUT));
    }
    for at in at {
        // A replaced packet holds none of the producer's text, stray or not.
        if fresh.is_some_and(|fresh| fresh.packet(at).is_some()) {
            continue;
        }
        let bytes = if let Some(cut) = headers.packets.get(&at) {
            cut.clone()
        } else {
            let Object::Stream(stream) = document.get(at) else {
                return Err(Because::NotBuiltYet(STRAYS_NOT_CUT));
            };
            producers_packet(document, &stream).ok_or(Because::NotBuiltYet(STRAYS_NOT_CUT))?
        };
        let cut = xmp::remove_stray_character_data(&bytes)
            .map_err(|error| Because::not_built_yet_from(STRAYS_NOT_CUT, error))?;
        let before = xmp::Xmp::parse(&bytes)
            .map_err(|error| Because::not_built_yet_from(STRAYS_NOT_CUT, error))?;
        let after = xmp::Xmp::parse(&cut)
            .map_err(|error| Because::not_built_yet_from(STRAYS_NOT_CUT, error))?;
        let still = xmp::Xmp::stray_character_data(&cut)
            .map_err(|error| Because::not_built_yet_from(STRAYS_NOT_CUT, error))?;
        if !still.is_empty() || before.properties() != after.properties() {
            return Err(Because::NotBuiltYet(STRAYS_NOT_CUT));
        }
        headers.packets.insert(at, cut);
        headers.strays_cut.insert(at);
    }
    Ok(())
}

/// ISO 19005-2 section 6.6.2.1 and ISO 19005-4 section 6.7.2.1's row the cut answers.
const STRAYS_REQUIREMENT: &str = "metadata/xmp-character-data-only-in-simple-values";

/// Why stray character data is not cut.
const STRAYS_NOT_CUT: &str = "an XMP packet in this file holds character data outside every \
     simple value, where ISO 16684-1 section 7.2 admits none, and this conversion cannot cut it \
     out: the finding names no metadata stream, the packet is not UTF-8 text this tree can \
     parse, or the packet read back after the cut still holds such text or no longer states \
     the properties it stated. The text expresses no property, so a cut that could be made \
     would lose no value (doc/adr/3913)";

/// The two attributes ISO 16684-1 deprecates and ISO 19005 forbids in a packet header.
const DEPRECATED_HEADER_ATTRIBUTES: [&[u8]; 2] = [b"bytes", b"encoding"];

/// A packet with the deprecated `bytes` and `encoding` attributes cut out of its header.
///
/// `None` where the cut cannot be made, and the three cases are the whole of what this declines:
/// a packet stating no `<?xpacket` header in the window the validator searches, a header padded
/// with the NUL bytes one of ISO 16684-1's wide encodings writes — where a byte-level cut would
/// leave half a character behind — and an attribute whose value is not delimited by quotation
/// marks, where there is nothing to cut to.
///
/// Every byte outside the attribute and the white space in front of it crosses unchanged, which
/// is what makes this lossless: both attributes describe the packet's own framing rather than
/// anything a reader of the metadata uses.
pub(crate) fn without_deprecated_header_attributes(packet: &[u8]) -> Option<Vec<u8>> {
    let window = packet.get(..HEADER_SCAN.min(packet.len()))?;
    let start = find(window, b"<?xpacket")?;
    let instruction = window.get(start..)?;
    let end = start.checked_add(find(instruction, b"?>")?)?;
    let header = packet.get(start..end)?;
    if header.contains(&0) {
        return None;
    }
    let mut out = header.to_vec();
    for name in DEPRECATED_HEADER_ATTRIBUTES {
        while let Some(span) = attribute_span(&out, name) {
            if span.1 > out.len() {
                return None;
            }
            out.drain(span.0..span.1);
        }
    }
    let mut whole = packet.get(..start)?.to_vec();
    whole.extend_from_slice(&out);
    whole.extend_from_slice(packet.get(end..)?);
    Some(whole)
}

/// Whether a packet's header still states either of the deprecated attributes.
fn states_a_deprecated_header_attribute(packet: &[u8]) -> bool {
    let Some(window) = packet.get(..HEADER_SCAN.min(packet.len())) else {
        return false;
    };
    let Some(start) = find(window, b"<?xpacket") else {
        return false;
    };
    let Some(instruction) = window.get(start..) else {
        return false;
    };
    let Some(end) = find(instruction, b"?>") else {
        return false;
    };
    let Some(header) = instruction.get(..end) else {
        return false;
    };
    DEPRECATED_HEADER_ATTRIBUTES
        .into_iter()
        .any(|name| attribute_span(header, name).is_some())
}

/// The half-open range one attribute occupies in a header, white space in front of it included.
///
/// The name has to be preceded by white space and followed by an equals sign, which is
/// `pdf_archive`'s own test for the same thing: without it a value that happens to contain the
/// word would read as the attribute. The range then runs to the closing quotation mark, so the
/// value's own white space and any equals sign inside it are cut with it rather than read.
fn attribute_span(header: &[u8], name: &[u8]) -> Option<(usize, usize)> {
    let (at, _) = header
        .windows(name.len())
        .enumerate()
        .find(|(at, window)| {
            *window == name
                && *at > 0
                && header
                    .get(at.saturating_sub(1))
                    .is_some_and(u8::is_ascii_whitespace)
        })?;
    let after = at.checked_add(name.len())?;
    let equals = after.checked_add(
        header
            .get(after..)?
            .iter()
            .position(|byte| !byte.is_ascii_whitespace())?,
    )?;
    if header.get(equals) != Some(&b'=') {
        return None;
    }
    let value = equals.checked_add(1)?;
    let quote_at = value.checked_add(
        header
            .get(value..)?
            .iter()
            .position(|byte| !byte.is_ascii_whitespace())?,
    )?;
    let quote = *header.get(quote_at)?;
    if quote != b'"' && quote != b'\'' {
        return None;
    }
    let opened = quote_at.checked_add(1)?;
    let close = opened.checked_add(
        header
            .get(opened..)?
            .iter()
            .position(|byte| *byte == quote)?,
    )?;
    let mut from = at;
    while from > 0
        && header
            .get(from.checked_sub(1)?)
            .is_some_and(u8::is_ascii_whitespace)
    {
        from = from.checked_sub(1)?;
    }
    Some((from, close.checked_add(1)?))
}

/// The offset of `needle` in `haystack`.
fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fmt::Write as _;

    use pdf_model::xmp::SchemaDescription;
    use pdf_syntax::object::ObjectId;
    use pdf_syntax::{Document, Limits};

    use crate::counted::{Work, during};
    use crate::decision::Cause;

    /// A packet describing `ex:part` as an `ex:Part` whose one described field is `known`, and
    /// stating the property with the field `field`.
    fn packet_stating(field: &str) -> String {
        format!(
            r#"<?xpacket begin="" id="W5M0MpCehiHzreSzNTczkc9d"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
<rdf:Description rdf:about="" xmlns:ex="http://example.org/ns/" xmlns:pdfaExtension="http://www.aiim.org/pdfa/ns/extension/" xmlns:pdfaSchema="http://www.aiim.org/pdfa/ns/schema#" xmlns:pdfaProperty="http://www.aiim.org/pdfa/ns/property#" xmlns:pdfaType="http://www.aiim.org/pdfa/ns/type#" xmlns:pdfaField="http://www.aiim.org/pdfa/ns/field#">
<pdfaExtension:schemas><rdf:Bag><rdf:li rdf:parseType="Resource">
<pdfaSchema:schema>Example</pdfaSchema:schema><pdfaSchema:namespaceURI>http://example.org/ns/</pdfaSchema:namespaceURI><pdfaSchema:prefix>ex</pdfaSchema:prefix>
<pdfaSchema:property><rdf:Seq><rdf:li rdf:parseType="Resource"><pdfaProperty:name>part</pdfaProperty:name><pdfaProperty:valueType>Part</pdfaProperty:valueType><pdfaProperty:category>external</pdfaProperty:category><pdfaProperty:description>A part</pdfaProperty:description></rdf:li></rdf:Seq></pdfaSchema:property>
<pdfaSchema:valueType><rdf:Seq><rdf:li rdf:parseType="Resource"><pdfaType:type>Part</pdfaType:type><pdfaType:namespaceURI>http://example.org/ns/</pdfaType:namespaceURI><pdfaType:prefix>ex</pdfaType:prefix><pdfaType:description>A part</pdfaType:description><pdfaType:field><rdf:Seq><rdf:li rdf:parseType="Resource"><pdfaField:name>known</pdfaField:name><pdfaField:valueType>Text</pdfaField:valueType><pdfaField:description>Known</pdfaField:description></rdf:li></rdf:Seq></pdfaType:field></rdf:li></rdf:Seq></pdfaSchema:valueType>
</rdf:li></rdf:Bag></pdfaExtension:schemas>
<ex:part rdf:parseType="Resource"><ex:{field}>value</ex:{field}></ex:part>
</rdf:Description></rdf:RDF></x:xmpmeta>
<?xpacket end="w"?>"#
        )
    }

    /// Past the bound on named places the population is every metadata stream of the file, and
    /// each clean one is asked which earlier cut ended its need. The three earlier states are
    /// each read over the file once, whatever the number of streams asking.
    #[test]
    fn a_clean_packet_does_not_read_the_files_packets_again() {
        let (undescribed, clean) = (40_u32, 200_u32);
        let mut text = "%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
                        2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n"
            .to_owned();
        let mut failing = Vec::new();
        for index in 0..undescribed + clean {
            let number = index + 3;
            let packet = packet_stating(if index < undescribed {
                "other"
            } else {
                "known"
            });
            // Writing into a `String` cannot fail.
            let _ = write!(
                text,
                "{number} 0 obj\n<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n\
                 {packet}\nendstream\nendobj\n",
                packet.len()
            );
            failing.push(ObjectId::new(number, 0));
        }
        let _ = write!(
            text,
            "trailer\n<< /Root 1 0 R /Size {} >>\n%%EOF\n",
            undescribed + clean + 3
        );
        let document =
            Document::open_with_limits(text.into_bytes(), Limits::DEFAULT).expect("it opens");
        assert_eq!(pdf_archive::metadata_streams(&document).len(), 240);
        let catalog = document.catalog().expect("a catalog");
        let (described, read) = during(Work::PacketRead, || {
            super::prepare_field_descriptions(
                &document,
                Some(&catalog),
                &failing,
                super::Edited::default(),
                &BTreeMap::new(),
            )
        });
        let described = described.expect("the undescribed fields are described");
        assert_eq!(described.packets.len(), 40);
        assert_eq!(
            described.ended.len(),
            0,
            "no cut ended a clean packet's need"
        );
        assert_eq!(
            read,
            4 * 240,
            "one reading of the file for each state asked"
        );
    }

    /// Table 5's `/DL` is "[a] non-negative integer representing the number of bytes in the decoded
    /// (defiltered) stream", so the length of the packet the source held is not the new one's.
    #[test]
    fn a_restated_packet_drops_the_length_of_the_one_before_it() {
        let mut from = pdf_syntax::object::Dictionary::new();
        let length = pdf_syntax::Object::Integer(4096);
        from.insert(pdf_syntax::Name::new(&b"DL"[..]), length);
        let written = super::metadata_stream(&from, b"<x/>");
        let dict = written.as_dict().expect("a stream");
        assert!(dict.get("DL").is_none());
        assert_eq!(
            dict.get("Length").and_then(pdf_syntax::Object::as_integer),
            Some(4)
        );
    }

    /// ADR 6653: bytes the XMP writer cannot describe a schema in are refused with the writer's
    /// error, so the report says it was the packet that would not take the edit, and how.
    #[test]
    fn a_packet_the_writer_refuses_is_refused_with_the_writer_error() {
        let schema = SchemaDescription {
            name: "Example",
            namespace: "http://ns.example.org/schema/",
            prefix: "example",
            properties: &[],
            value_types: &[],
        };
        let refused = super::described(b"not an XMP packet", &[schema]).expect_err("no packet");
        assert!(
            matches!(refused.cause(), Some(Cause::XmpWrite(_))),
            "{refused:?}"
        );
        assert!(
            refused
                .cause()
                .is_some_and(|cause| cause.to_string().starts_with("editing the XMP packet: "))
        );
    }
}
