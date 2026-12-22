//! The halftone entries ISO 19005 forbids: a halftone's `HalftoneName`, a halftone of a type other
//! than 1 or 5, and a graphics state's halftone phase or origin.
//!
//! # What the name does, and what removing it costs
//!
//! ISO 19005-2 section 6.2.5 and ISO 19005-4 section 6.2.5 forbid a halftone to state the key.
//! ISO 32000-2 §10.6.5.1 says what it is for:
//!
//! > Halftone dictionaries have an optional entry, HalftoneName , that identifies the halftone by
//! > name. If this entry is present, all other entries, including HalftoneType , are optional. At
//! > rendering time, if the output device has a halftone with the specified name, that halftone
//! > may be used, overriding any other halftone parameters specified in the dictionary.
//!
//! and what a device does without it: "the halftone's parameters may be defined by the other
//! entries in the dictionary, if any". So the name is a pointer into a marking device's own table,
//! and removing it from a halftone that defines itself leaves every device lacking that halftone
//! where it was. **Nothing on a screen moves** — §10.6.1: "Halftoning is not required for such
//! devices", and this reader is one. What moves is a press that has a halftone of that name,
//! which screens with the dictionary's own parameters instead: that is
//! [`super::Loss::HalftoneName`], which the caller authorises (`doc/adr/1965`).
//!
//! # A halftone that is only a name is refused
//!
//! Without the name, a dictionary stating no `HalftoneType` defines no halftone at all, and the
//! clause's fallback — "the default halftone may be used" — is a graphics state entry rather than
//! anything this removal could write. So such a halftone is refused by name, as is one this
//! removal cannot reach: a findings list the validator shortened, or a halftone written inside
//! another object, the components of a type 5 halftone among them.
//!
//! # A halftone of another type: its graphics states set `Default`
//!
//! ISO 19005-2 section 6.2.5 and ISO 19005-4 section 6.2.5 admit halftone types 1 and 5 alone,
//! part 2's note saying why: a threshold screen produces different appearances at different
//! resolutions. A threshold array is a whole screen rather than a pointer to one, so no entry of
//! it can go and leave the rest standing; what can change is the graphics state that names it.
//! Its `HT` is written Table 57's `Default`, "denoting the halftone that was in effect at the start
//! of the page" — the device's own — and the threshold halftone, which nothing names any more,
//! leaves the file with every object only it reached. Nothing a screen shows moves, for §10.6.1's
//! reason above; a press screens those marks with its own halftone instead of the producer's,
//! which is [`super::Loss::Halftone`] (`doc/adr/2034`). A halftone named by a type 5 halftone's
//! colourant, or from anywhere but the top level of a graphics state's own object, is refused.
//!
//! # A graphics state's phase is stated away, and its origin is a press's loss
//!
//! Neither ISO 32000-1, which part 2 rests on, nor ISO 32000-2 defines `HTP` — part 2's own note
//! records that PDF 1.3 removed it — and ISO 32000-2's Annex I.3 says that an entry the
//! specification does not describe, added to a dictionary, does not change what a processor does.
//! So removing it moves nothing any processor of the base standard does, press or screen, and is a
//! statement (`doc/adr/2035`). `HTO` is ISO 32000-2's own (Table 57, PDF 2.0), which ISO 19005-4
//! section 6.2.5 forbids: a press places its screen at its own origin without it, and that is
//! [`super::Loss::Halftone`] again.
//!
//! # What a `preserve` by attachment keeps
//!
//! At PDF/A-4f and PDF/A-4e each of the three rows can keep what its removal takes as an embedded
//! file ([`file_for`]): the names, the halftones a graphics state stops naming, the origins. No
//! text this tree holds defines a file format for any of them — ISO 32000-2 states a halftone and
//! a graphics state only as PDF objects — so each file holds the entries in clause 7's own syntax
//! beside the object that stated them, the choice `doc/adr/9431` made for a transfer function
//! (`doc/adr/9447`, `doc/adr/9471`). The removal still happens, and each file's sentence says so.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use pdf_archive::Outcome;
use pdf_syntax::Document;
use pdf_syntax::object::{Object, ObjectId};

use super::decision::Because;
use super::sites::Sites;
use super::transfer::{Bounds, Budget, entry_and_reach};

/// The requirement this module answers, by the identifier the validator reports it under.
const SITE: &str = "graphics/no-halftone-name";

/// The §7.9.6 key and §7.11.2 file name the kept names are filed under: a name this converter
/// chooses, never a claim about the bytes, which the media type states.
const NAME_FILE: &str = "halftone-names.txt";

/// The file names the three rows' kept entries are filed under, by row.
///
/// Names this converter chooses, one per row so that a document failing two of them files two
/// files: a convention, never a claim about the bytes, which the media type states.
pub(super) fn file_name(row: &str) -> &'static str {
    match row {
        TYPE_SITE => "threshold-screens.txt",
        ORIGIN_SITE => "halftone-origins.txt",
        _ => NAME_FILE,
    }
}

/// The three rows whose `preserve` can keep what its removal takes as a file ([`file_for`]).
pub(super) const ROWS: [&str; 3] = [SITE, TYPE_SITE, ORIGIN_SITE];

/// The decoded stream data a file of replaced halftones holds, across every object it states.
///
/// A bound rather than a reading (principle 3): every byte is the producer's, and the file is
/// about twice the bound, two hexadecimal digits a byte. A threshold array has no size the
/// standard limits — §10.6.5.3 to §10.6.5.5 make it `Width` × `Height` cells, one or two bytes
/// each — and a type 16 halftone of two 1 024 × 1 024 rectangles of sixteen-bit thresholds is
/// 4 MiB, so this holds four of them.
const MOST_SCREEN_BYTES: usize = 16 * 1024 * 1024;

/// The objects a file of replaced halftones states: a type 5 halftone's colourants are at most
/// a few dozen, each with a transfer function, so this is far past any screen a producer writes.
const MOST_SCREEN_OBJECTS: usize = 1024;

/// Why a halftone whose data cannot be decoded is not replaced where its file is asked for.
const SCREEN_NOT_DECODED: &str = "a halftone this conversion would replace by Default is a \
     stream whose data this tree cannot decode, so the file keeping it cannot be written, and the \
     halftone is not replaced either (doc/adr/9471)";

/// Why halftones past the file's bound are not replaced where their file is asked for.
const SCREEN_PAST_THE_BOUND: &str = "the halftones this conversion would replace by Default are \
     larger than the file it keeps them in (16 MiB of decoded data across 1 024 objects), so they \
     are not replaced rather than replaced without their file (doc/adr/9471)";

/// The bounds of the file [`file_for`] writes.
const FILE_BOUNDS: Bounds = Bounds {
    most_bytes: MOST_SCREEN_BYTES,
    most_objects: MOST_SCREEN_OBJECTS,
    not_decoded: SCREEN_NOT_DECODED,
    past: SCREEN_PAST_THE_BOUND,
};

/// Why the names of halftones past the file's bound, or not to be decoded, are not removed where
/// their file is asked for.
const NAMES_NOT_KEPT: &str = "a HalftoneName this conversion would remove reaches a stream this \
     tree cannot decode, or the names together reach more than the file it keeps them in holds \
     (16 MiB of decoded data across 1 024 objects), so none is removed rather than removed \
     without its file (doc/adr/9607)";

/// [`FILE_BOUNDS`] for the file of names.
const NAME_BOUNDS: Bounds = Bounds {
    not_decoded: NAMES_NOT_KEPT,
    past: NAMES_NOT_KEPT,
    ..FILE_BOUNDS
};

/// The sentence a `preserve` by attachment at `row` is owed, where `row` is one of [`ROWS`].
pub(super) fn preserved(row: &str) -> Option<&'static str> {
    match row {
        SITE => Some(PRESERVED_HALFTONE_NAME),
        TYPE_SITE => Some(PRESERVED_THRESHOLD_SCREEN),
        ORIGIN_SITE => Some(PRESERVED_HALFTONE_ORIGIN),
        _ => None,
    }
}

/// The file a `preserve` by attachment keeps for `row`, or `None` where its removal takes nothing
/// or `row` is none of [`ROWS`].
///
/// One line for each object the removal writes — the halftone whose `HalftoneName` goes, the
/// graphics state whose `HT` or `HTO` does: the entry as stated, then every object that reaches, as
/// `graphics state 6 0 R: /HT 7 0 R, where 7 0 obj << … >> decoded data <…>`. An object two of them
/// reach is written once, under the first. An entry stated by reference is worth what the
/// reference reaches (ISO 32000-2 §7.3.10), and an object number means nothing in a file of its
/// own, so none of the three is ever kept as the reference alone (`doc/adr/9607`). **The format is
/// `doc/adr/9431`'s choice**, made again by `doc/adr/9447` and `doc/adr/9471`: ISO 32000-2 defines
/// these entries only inside their dictionaries, and no held text defines a file format for one.
pub(super) fn file_for(
    row: &str,
    document: &Document,
    input: &pdf_archive::Report,
) -> Result<Option<Vec<u8>>, Because> {
    let state = "graphics state";
    let (sites, holder, key, refused, bounds) = match row {
        SITE => (
            removal(document, input)?,
            "halftone",
            "HalftoneName",
            HALFTONE_NOT_REACHED,
            NAME_BOUNDS,
        ),
        TYPE_SITE => (
            defaults(document, input)?,
            state,
            "HT",
            TYPE_NOT_REACHED,
            FILE_BOUNDS,
        ),
        ORIGIN_SITE => (
            origins(document, input)?,
            state,
            "HTO",
            KEY_NOT_REACHED,
            FILE_BOUNDS,
        ),
        _ => return Ok(None),
    };
    let mut out = String::new();
    let mut seen = BTreeSet::new();
    let mut budget = Budget::default();
    for id in &sites.at {
        let object = document.get(*id);
        let dict = match &object {
            Object::Dictionary(dict) => dict,
            Object::Stream(stream) => &stream.dict,
            _ => return Err(Because::NotBuiltYet(refused)),
        };
        let value = dict.get(key).ok_or(Because::NotBuiltYet(refused))?;
        let statement = entry_and_reach(document, key, value, &mut seen, &mut budget, &bounds)?;
        let _ = writeln!(
            out,
            "{holder} {} {} R: {statement}",
            id.number, id.generation
        );
    }
    Ok((!out.is_empty()).then(|| out.into_bytes()))
}

/// Why a halftone's name is not removed.
const HALFTONE_NOT_REACHED: &str = "a halftone in this file states a HalftoneName where this \
     conversion cannot remove it: the validator's list was shortened, the halftone is written \
     inside another object (a type 5 halftone's component among them), or it states no \
     HalftoneType, so that without the name it would define no halftone at all. Removing the \
     names it can reach would leave the requirement failing at the others, so none is removed \
     (doc/adr/1965)";

/// Every halftone whose `HalftoneName` goes.
///
/// The findings are the whole population — every halftone stating the key fails the requirement —
/// so a list the validator shortened is refused rather than answered for the part of it this can
/// see, and each finding must name the halftone itself: an object whose top-level dictionary, or
/// stream dictionary, states both the name and a `HalftoneType`.
pub(super) fn removal(document: &Document, input: &pdf_archive::Report) -> Result<Sites, Because> {
    let refused = Because::NotBuiltYet(HALFTONE_NOT_REACHED);
    let mut at = BTreeSet::new();
    for judgement in input.failures() {
        if judgement.id != SITE {
            continue;
        }
        let Outcome::Failed { places, total } = &judgement.outcome else {
            continue;
        };
        if places.len() != *total {
            return Err(refused);
        }
        for finding in places {
            let id = finding.place.object.ok_or(refused.clone())?;
            let object = document.get(id);
            let halftone = match &object {
                Object::Dictionary(dict) => dict,
                Object::Stream(stream) => &stream.dict,
                _ => return Err(refused),
            };
            if halftone.get("HalftoneName").is_none() || halftone.get("HalftoneType").is_none() {
                return Err(refused);
            }
            at.insert(id);
        }
    }
    Ok(Sites {
        at,
        ..Sites::default()
    })
}

/// The sentence a person is owed where a halftone's name went and was kept as a file.
///
/// Like [`super::transfer::PRESERVED_TRANSFER_FUNCTION`], and unlike
/// [`super::attach::PRESERVED_AS_AN_ATTACHMENT`], **this one states a loss**: the name is kept as
/// data, and the archive no longer points a press at a halftone of that name (`doc/adr/9447`).
pub const PRESERVED_HALFTONE_NAME: &str = "a halftone's HalftoneName is removed and every \
     parameter it defines is kept, so a press holding a halftone of that name screens with the \
     dictionary's own parameters instead; the name itself, in ISO 32000-2 clause 7's syntax beside \
     the halftone it stood in, is kept as a file embedded in the archive and in its xmpMM:History";

/// The sentence a person is owed where a halftone of another type went and was kept as a file.
///
/// It states a loss, as [`PRESERVED_HALFTONE_NAME`] does: the screen is kept as data, and the
/// graphics states that named it name the device's own halftone (`doc/adr/9471`).
pub const PRESERVED_THRESHOLD_SCREEN: &str = "a graphics state's halftone of a type other than 1 \
     or 5 is replaced by Default, the device's own halftone, so a press screens those marks with \
     its own halftone instead of the producer's and nothing a screen shows moves; the halftone \
     itself, every object it reaches in ISO 32000-2 clause 7's syntax with a stream's data \
     decoded, beside the graphics state that named it, is kept as a file embedded in the archive";

/// The sentence a person is owed where a graphics state's halftone origin went and was kept as a
/// file.
///
/// It states a loss: the origin is kept as data, and a press places its screen at its own origin
/// (`doc/adr/9471`).
pub const PRESERVED_HALFTONE_ORIGIN: &str = "a graphics state's HTO is removed, so a press places \
     its halftone screen at its own origin instead of the producer's and nothing a screen shows \
     moves; the entry itself, in ISO 32000-2 clause 7's syntax beside the graphics state it stood \
     in, is kept as a file embedded in the archive";

/// How many halftones the history entry names before it counts the rest.
const MOST_NAMED: usize = 20;

/// The longest name the history entry writes out; a longer one is cut and says so.
const LONGEST_NAME: usize = 64;

/// The `xmpMM:History` parameters recording each halftone whose `HalftoneName` [`removal`] takes
/// out, with the name it stated: `None` where it takes out none.
///
/// The name is the producer's instruction to a press holding a halftone of that name (§10.6.5.1),
/// so the file keeps what it said after the key goes (`doc/adr/2693`), read through a reference
/// where the halftone states one, as `doc/adr/2498` keeps the
/// images whose smoothing was turned off.
pub(super) fn name_history(document: &Document, input: &pdf_archive::Report) -> Option<String> {
    let sites = removal(document, input).ok()?;
    let citation = input
        .failures()
        .find(|judgement| judgement.id == SITE)
        .map_or("", |judgement| judgement.citation.as_str());
    let mut out = format!(
        "{citation}: {} halftone(s) had /HalftoneName removed, every parameter they define kept; \
         loss {}",
        sites.at.len(),
        super::Loss::HalftoneName.word()
    );
    for (index, id) in sites.at.iter().take(MOST_NAMED).enumerate() {
        let lead = if index == 0 {
            ": halftone"
        } else {
            ", halftone"
        };
        let object = document.get(*id);
        let halftone = match &object {
            Object::Dictionary(dict) => Some(dict),
            Object::Stream(stream) => Some(&stream.dict),
            _ => None,
        };
        let named = halftone
            .map(|halftone| document.get_key(halftone, "HalftoneName"))
            .map_or_default(|name| written_name(&name));
        let _ = write!(
            out,
            "{lead} {} {} R named {named}",
            id.number, id.generation
        );
    }
    if sites.at.len() > MOST_NAMED {
        let _ = write!(
            out,
            ", and {} more",
            sites.at.len().saturating_sub(MOST_NAMED)
        );
    }
    Some(out)
}

/// A halftone's name as the history writes it: a string of printable ASCII in parentheses, a name
/// object as a name, anything else as hexadecimal — the packet is XML, which admits no control
/// character, and the bytes are the producer's.
fn written_name(name: &Object) -> String {
    if let Some(name) = name.as_name() {
        return name.to_string();
    }
    let Some(bytes) = name.as_string() else {
        return "(a value that is neither a string nor a name)".to_owned();
    };
    let shown = &bytes[..bytes.len().min(LONGEST_NAME)];
    let mut out = if shown.iter().all(|byte| (0x20..0x7f).contains(byte)) {
        format!("({})", String::from_utf8_lossy(shown))
    } else {
        let mut hex = String::from("<");
        for byte in shown {
            let _ = write!(hex, "{byte:02X}");
        }
        hex.push('>');
        hex
    };
    if bytes.len() > LONGEST_NAME {
        out.push_str(" (cut)");
    }
    out
}

/// The requirement [`defaults`] answers.
pub(super) const TYPE_SITE: &str = "graphics/halftone-type-is-one-or-five";

/// The requirement whose rewrite removes a halftone's transfer function under
/// [`super::Loss::TransferFunction`], part 2's; ISO 19005-4's erratum 314 withdraws it from part 4.
const TRANSFER_SITE: &str = "graphics/halftone-transfer-function-only-where-required";

/// Why a halftone of another type that carries a transfer function is not replaced.
const TRANSFER_NOT_KEPT: &str = "a halftone of a type other than 1 or 5 in this file carries a \
     transfer function, which decides the colour its marks are drawn in on a screen as well as on \
     a press; writing the graphics state's halftone Default would remove that colour mapping \
     under an authorisation for the screen alone, and this target has no transfer function \
     requirement whose own authorisation could cover it, so the halftone is not replaced \
     (doc/adr/2998)";

/// The requirement [`phases`] answers, part 2's.
const PHASE_SITE: &str = "graphics/no-halftone-phase-in-a-graphics-state";

/// The requirement [`origins`] answers, part 4's.
pub(super) const ORIGIN_SITE: &str = "graphics/no-halftone-origin-in-a-graphics-state";

/// Why a halftone of another type is not replaced by the device's own.
const TYPE_NOT_REACHED: &str = "a halftone in this file is of a type other than 1 or 5 where \
     this conversion cannot replace it: the validator's list was shortened, a type 5 halftone \
     names it as a colourant's screen, or a graphics state names it from inside another object \
     or from an entry other than HT. Replacing the halftones it can reach would leave the \
     requirement failing at the others, so none is replaced (doc/adr/2034)";

/// Why a graphics state's halftone phase or origin is not removed.
const KEY_NOT_REACHED: &str = "a graphics state in this file states a halftone phase or origin \
     where this conversion cannot remove it: the validator's list was shortened, or the graphics \
     state is written inside another object rather than as one of its own. Removing the entries \
     it can reach would leave the requirement failing at the others, so none is removed \
     (doc/adr/2034, doc/adr/2035)";

/// The most objects [`defaults`] walks for references to one of the halftones it replaces.
///
/// The same bound `pdf_archive`'s own walks use for nesting, applied to the depth of one object's
/// direct values; a file nested deeper than this is refused rather than half-searched.
const MOST_DEPTH: usize = 32;

/// Every graphics state whose `HT` names a halftone of a type other than 1 or 5, to be written
/// `Default`.
///
/// The findings are the whole population, so a shortened list is refused. Each names either the
/// halftone's own object — whose every reference must then be the top-level `HT` of an object
/// that is a graphics state, the rewrite's one reach — or a graphics state whose `HT` is that
/// halftone written directly.
pub(super) fn defaults(document: &Document, input: &pdf_archive::Report) -> Result<Sites, Because> {
    let refused = Because::NotBuiltYet(TYPE_NOT_REACHED);
    let mut halftones = BTreeSet::new();
    let mut states = BTreeSet::new();
    for id in complete_findings(input, TYPE_SITE).ok_or(refused.clone())? {
        let object = document.get(id);
        let dict = match &object {
            Object::Dictionary(dict) => dict,
            Object::Stream(stream) => &stream.dict,
            _ => return Err(refused),
        };
        if matches!(
            dict.get("HT"),
            Some(Object::Dictionary(_) | Object::Stream(_))
        ) {
            states.insert(id);
        } else if dict.get("HalftoneType").and_then(Object::as_integer) == Some(5) {
            // The finding is a colourant's screen written inside this type 5 halftone.
            return Err(refused);
        } else {
            halftones.insert(id);
        }
    }
    for number in document.xref().object_numbers() {
        let holder = document.defined_id(number);
        let object = document.get(holder);
        let dict = match &object {
            Object::Dictionary(dict) => dict,
            Object::Stream(stream) => &stream.dict,
            _ => continue,
        };
        for (key, value) in dict.iter() {
            let by_ht = key.as_bytes() == b"HT"
                && value
                    .as_reference()
                    .is_some_and(|named| halftones.contains(&named));
            if by_ht {
                states.insert(holder);
            } else if names_any(value, &halftones, 0).ok_or(refused.clone())? {
                return Err(refused);
            }
        }
    }
    // The transfer functions the replaced halftones carry go with them, so each must be one the
    // transfer requirement's own rewrite removes under its own authorisation; that requirement
    // names the graphics state whose `HT` carries one, which is each state written here
    // (ADR 2998).
    let removed_elsewhere = complete_findings(input, TRANSFER_SITE).unwrap_or_default();
    for id in &states {
        let object = document.get(*id);
        let dict = match &object {
            Object::Dictionary(dict) => dict,
            Object::Stream(stream) => &stream.dict,
            _ => continue,
        };
        let carried = match document.get_key(dict, "HT") {
            Object::Dictionary(halftone) => carries_transfer(document, &halftone),
            Object::Stream(halftone) => carries_transfer(document, &halftone.dict),
            _ => false,
        };
        if carried && !removed_elsewhere.contains(id) {
            return Err(Because::NotBuiltYet(TRANSFER_NOT_KEPT));
        }
    }
    Ok(Sites {
        at: states,
        ..Sites::default()
    })
}

/// Whether a halftone states a `TransferFunction` other than `Identity`.
///
/// ISO 32000-2 Tables 128 to 131 (§10.6.5.2 to §10.6.5.5) give each halftone type other than 5 a
/// `TransferFunction` "which overrides the current transfer function in the graphics state for
/// the same component" (Table 129's words for type 6; Tables 130 and 131 say "shall override"),
/// so on a screen too it decides the colour a mark is drawn in (§10.5), and replacing
/// the halftone that carries it changes what a page shows.
fn carries_transfer(document: &Document, halftone: &pdf_syntax::object::Dictionary) -> bool {
    match document.get_key(halftone, "TransferFunction") {
        Object::Null => false,
        Object::Name(name) => name.as_bytes() != b"Identity",
        _ => true,
    }
}

/// Every graphics state stating `HTP`, whose entry goes (`doc/adr/2035`).
pub(super) fn phases(document: &Document, input: &pdf_archive::Report) -> Result<Sites, Because> {
    states_stating(document, input, PHASE_SITE, "HTP")
}

/// Every graphics state stating `HTO`, whose entry goes (`doc/adr/2034`).
pub(super) fn origins(document: &Document, input: &pdf_archive::Report) -> Result<Sites, Because> {
    states_stating(document, input, ORIGIN_SITE, "HTO")
}

/// The graphics states one forbidden key's findings name, each stating the key at the top level of
/// its own object.
fn states_stating(
    document: &Document,
    input: &pdf_archive::Report,
    site: &str,
    key: &str,
) -> Result<Sites, Because> {
    let refused = Because::NotBuiltYet(KEY_NOT_REACHED);
    let mut at = BTreeSet::new();
    for id in complete_findings(input, site).ok_or(refused.clone())? {
        let states = match &document.get(id) {
            Object::Dictionary(dict) => dict.get(key).is_some(),
            _ => false,
        };
        if !states {
            return Err(refused);
        }
        at.insert(id);
    }
    Ok(Sites {
        at,
        ..Sites::default()
    })
}

/// The objects one requirement's findings name, or nothing where the list was shortened or a
/// finding names no object.
fn complete_findings(input: &pdf_archive::Report, site: &str) -> Option<BTreeSet<ObjectId>> {
    let mut named = BTreeSet::new();
    for judgement in input.failures() {
        if judgement.id != site {
            continue;
        }
        let Outcome::Failed { places, total } = &judgement.outcome else {
            continue;
        };
        if places.len() != *total {
            return None;
        }
        for finding in places {
            named.insert(finding.place.object?);
        }
    }
    Some(named)
}

/// Whether a value refers to one of `halftones` anywhere inside it, or nothing where it nests past
/// [`MOST_DEPTH`].
fn names_any(value: &Object, halftones: &BTreeSet<ObjectId>, depth: usize) -> Option<bool> {
    if depth > MOST_DEPTH {
        return None;
    }
    let deeper = depth.saturating_add(1);
    match value {
        Object::Reference(id) => Some(halftones.contains(id)),
        Object::Array(items) => {
            for item in items.iter() {
                if names_any(item, halftones, deeper)? {
                    return Some(true);
                }
            }
            Some(false)
        }
        Object::Dictionary(dict) => {
            for (_, item) in dict.iter() {
                if names_any(item, halftones, deeper)? {
                    return Some(true);
                }
            }
            Some(false)
        }
        _ => Some(false),
    }
}

#[cfg(test)]
mod tests {
    use pdf_archive::{Flavour, Target};

    use super::*;

    /// A page drawn under a type 1 halftone whose `HalftoneName` is stated by reference.
    fn named_by_reference() -> Document {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
             /Resources << /ExtGState << /G0 5 0 R >> >> >>",
            "<< /Length 32 >>\nstream\n/G0 gs 0 0 1 rg 10 10 50 50 re f\nendstream",
            "<< /Type /ExtGState /HT 6 0 R >>",
            "<< /Type /Halftone /HalftoneType 1 /HalftoneName 7 0 R /Frequency 60 /Angle 45 \
             /SpotFunction /Round >>",
            "(Default)",
        ];
        let mut out = String::from("%PDF-2.0\n");
        let mut offsets = Vec::new();
        for (number, object) in (1..).zip(objects) {
            offsets.push(out.len());
            let _ = write!(out, "{number} 0 obj\n{object}\nendobj\n");
        }
        let xref = out.len();
        let _ = write!(out, "xref\n0 8\n0000000000 65535 f \n");
        for offset in offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size 8 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
        );
        Document::open(out.into_bytes()).expect("the fixture opens")
    }

    /// ISO 32000-2 §7.3.10 lets any object value be stated by reference, so a halftone's
    /// `HalftoneName` may be `7 0 R`. The file and the history record keep the name that
    /// reaches, which is what a person reading either without the source can use (ADR 9607).
    #[test]
    fn a_halftone_name_stated_by_reference_is_kept_as_the_name() {
        let document = named_by_reference();
        let input = pdf_archive::check(&document, Target::Four(Flavour::F));
        let file = file_for(SITE, &document, &input)
            .expect("the name is written")
            .expect("one name goes");
        assert_eq!(
            String::from_utf8_lossy(&file),
            "halftone 6 0 R: /HalftoneName 7 0 R, where 7 0 obj <44656661756C74>\n"
        );
        let history = name_history(&document, &input).expect("one name goes");
        assert!(
            history.ends_with(": halftone 6 0 R named (Default)"),
            "{history}"
        );
    }
}
