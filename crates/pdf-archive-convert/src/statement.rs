//! The page `append-statement` appends: what a conversion removed, in facts computed from the file.
//!
//! # The permission
//!
//! `CLAUDE.md`'s first amendment to the authoring line, with the sentence the owner added in
//! `A706`: *a page may also state what an archival conversion removed, in facts computed from the
//! file and a fixed vocabulary naming the requirement and the loss; it carries no other text.* So
//! the page is ADR 1014's appended page ([`super::preserve`], which sets it, extends the page
//! labels and gives a tagged document its structure element) and its text is of two kinds only:
//!
//! - **facts computed from the source**: the object's number, its `/UF` or `/F` name, its decoded
//!   length, its `/Subtype` media type, the SHA-256 of its decoded bytes, the target, and the
//!   clause the requirement is stated in for that target;
//! - **a closed vocabulary fixed in this file and in the requirement table**: the title, the
//!   field labels, the requirement's identifier and `asks` sentence, the loss word with its one
//!   line, and the sentences the steps tried before were refused with — every one of them a
//!   constant of this program, so the page can be checked against the input exactly as
//!   `doc/adr/1014` section 3 asks of every appended page.
//!
//! The profile says whether the page is wanted and nothing about what it says (`doc/rfc/0014`
//! section 4); there is no key a configuration could put text on it with.
//!
//! # Characters
//!
//! A name and a media type are the file's bytes, and a page sets what a face holds. Every
//! character outside printable ASCII is written `<U+XXXX>`, which is a rule rather than a choice of
//! glyph, so the statement is set in any face and still names the object exactly.
//!
//! # Bounds
//!
//! `CLAUDE.md` principle 3's explicit budgets, each checked before the work it bounds and refused
//! by name past it: [`MOST_STATED_OBJECTS`] before any stream is decoded or hashed,
//! [`MOST_STATEMENT_BYTES`] before the text is laid out, and [`MOST_STATEMENT_PAGES`] on the
//! pages the layout took.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use pdf_archive::{Target, table};
use pdf_syntax::Document;
use pdf_syntax::object::{Object, ObjectId};
use sha2::{Digest as _, Sha256};

use super::config::Statement;
use super::recovered::{NotHeld, RecoveredCatalog, RecoveredStructure};
use super::report::{AttachmentAnswer, AttachmentOutcome};

mod fonts;
mod requirements;

pub(super) use fonts::{FontsStated, entries as font_entries};
pub(super) use requirements::{RequirementStated, entries as requirement_entries};

/// The most objects one statement lists.
///
/// Each costs a decode and a hash of the embedded file, so the count is bounded before either.
pub(super) const MOST_STATED_OBJECTS: usize = 32;

/// The longest statement, in bytes of text, laid out on pages.
pub(super) const MOST_STATEMENT_BYTES: usize = 64 * 1024;

/// The most pages one statement takes.
pub(super) const MOST_STATEMENT_PAGES: usize = 16;

/// Why a statement listing more objects than the bound is refused.
pub(super) const TOO_MANY_STATED: &str = "the statement of what this conversion removed would \
     list more than the thirty-two objects one statement lists (MOST_STATED_OBJECTS), so \
     no statement page is composed";

/// Why a statement longer than the bound is refused.
pub(super) const STATEMENT_TOO_LONG: &str = "the statement of what this conversion removed would \
     be longer than the 64 KiB of text one statement is laid out from (MOST_STATEMENT_BYTES), so \
     no statement page is composed";

/// The bounds of one removed entry's value on the page, which are the page's own.
const VALUE_BOUNDS: super::transfer::Bounds = super::transfer::Bounds {
    most_bytes: MOST_STATEMENT_BYTES,
    most_objects: 1024,
    not_decoded: NOT_IN_THE_SOURCE,
    past: STATEMENT_TOO_LONG,
};

/// Why a value holding a real number §7.3.3 cannot spell is not stated: an infinity or a NaN,
/// which `pdf_syntax::write::object` refuses rather than write a number nobody stated (ADR 6925).
pub(super) const UNWRITABLE_REAL: &str = "a value this conversion would state holds a real \
     number ISO 32000-2 \u{a7}7.3.3 has no syntax for (an infinity or a NaN), so it is not \
     written";

/// Why a statement taking more pages than the bound is refused.
pub(super) const STATEMENT_TOO_MANY_PAGES: &str = "the statement of what this conversion removed \
     would take more than the sixteen pages one statement may append (MOST_STATEMENT_PAGES), so no \
     statement page is composed";

/// Why a row whose loss is stated is refused where no statement was composed for it.
pub(super) const NOTHING_STATED: &str = "the row's step is append-statement, and no statement \
     page was composed for the objects its loss took, so the loss is not taken unstated";

/// Why a row that hands its objects on names no statement where the composed page lists none of
/// them.
pub(super) const NOTHING_LISTED: &str = "the row's step is append-statement, and the statement \
     page composed lists none of the objects its loss took";

/// The page's title, before the target.
const TITLE: &str = "Removed in the conversion to";

/// The one line the `embedded-file` loss is described by on the page.
const EMBEDDED_FILE_LOSS: &str = "the embedded file is no longer in this document, and its bytes \
     went with it";

/// The subject the report and `xmpMM:History` name the page by.
pub(super) const SUBJECT: &str = "the statement of what this conversion removed";

/// The files one row's step removed, with what the row says was tried before it.
pub(super) type Files<'a> = (&'a [&'a AttachmentOutcome], &'a Statement);

/// The statement's text, or the bound it would pass.
///
/// `files` is every embedded file an embedded-file row's step took the loss for, with what that
/// row says was tried before it and what the target passed over; `entries` is every entry a
/// halftone row's step took, each with its own row's [`Statement`]. The files are listed first and
/// the entries after them, each in the order given.
pub(super) fn text(
    document: &Document,
    target: Target,
    files: Option<Files<'_>>,
    entries: &[GraphicsEntry<'_>],
) -> Result<String, &'static str> {
    let (removed, asked) = files.unwrap_or((&[], &NOTHING_TRIED));
    if removed.len().saturating_add(entries.len()) > MOST_STATED_OBJECTS {
        return Err(TOO_MANY_STATED);
    }
    let mut out = format!("{TITLE} {target}\n");
    for (index, outcome) in removed.iter().enumerate() {
        if out.len() > MOST_STATEMENT_BYTES || outcome.name.len() > MOST_STATEMENT_BYTES {
            return Err(STATEMENT_TOO_LONG);
        }
        entry(&mut out, document, target, index, outcome, asked);
    }
    let pages = pages_naming(
        document,
        &entries.iter().map(|entry| entry.object).collect::<Vec<_>>(),
    )?;
    for (offset, (stated, on)) in entries.iter().zip(&pages).enumerate() {
        if out.len() > MOST_STATEMENT_BYTES {
            return Err(STATEMENT_TOO_LONG);
        }
        graphics_entry(
            &mut out,
            document,
            target,
            removed.len().saturating_add(offset),
            stated,
            on,
        )?;
    }
    if out.len() > MOST_STATEMENT_BYTES {
        return Err(STATEMENT_TOO_LONG);
    }
    Ok(out)
}

/// The one line the `recovered-structure` loss is described by on the page.
const RECOVERED_LOSS: &str = "the source states no page tree a writer may restate, so this \
     document's catalog and page tree are the ones this reader drew its pages from, and the pages \
     are the producer's";

/// The one line the `metadata-packet` loss is described by on the page, where no page kept the
/// packet (`doc/adr/2678`).
const PACKET_LOSS: &str = "the metadata stream carries a packet this conversion composed, and the \
     producer's packet is no longer in this document: its bytes went with it";

/// Appends one entry per packet a packet row's second step removed to a statement's `text`,
/// numbered from `before`, or the bound it would pass (`doc/adr/2678`).
///
/// Every value is computed from the source — the stream's object number, the length of its data
/// as the file holds it, the filters its dictionary states — or is this program's fixed words for
/// the requirement, the loss and the reason, as `CLAUDE.md`'s first authoring amendment allows.
pub(super) fn packet_entries(
    out: &mut String,
    target: Target,
    before: usize,
    removed: &[super::prepare::RemovedPacket],
    asked: &Statement,
) -> Result<(), &'static str> {
    if before.saturating_add(removed.len()) > MOST_STATED_OBJECTS {
        return Err(TOO_MANY_STATED);
    }
    if out.len() > MOST_STATEMENT_BYTES {
        return Err(STATEMENT_TOO_LONG);
    }
    for (offset, packet) in removed.iter().enumerate() {
        let requirement = table::requirements().find(|requirement| requirement.id == packet.site);
        let citation = requirement
            .and_then(|requirement| requirement.clauses.citation(target))
            .unwrap_or_default();
        let asks = requirement.map_or("", |requirement| requirement.asks);
        // Writing into a `String` cannot fail, so each `write!` result is discarded deliberately.
        let _ = write!(
            out,
            "\n{}. Requirement: {} ({citation})\n   Asks: {asks}\n   Loss: metadata-packet, \
             {PACKET_LOSS}\n   Object: metadata stream {} {}\n   Stream length: {} bytes\n",
            before.saturating_add(offset).saturating_add(1),
            packet.site,
            packet.at.number,
            packet.at.generation,
            packet.length,
        );
        let _ = writeln!(
            out,
            "   Filters stated: {}",
            if packet.filters.is_empty() {
                "none".to_owned()
            } else {
                packet.filters.join(" ")
            }
        );
        match &asked.before {
            Some(step) => {
                let _ = writeln!(
                    out,
                    "   Tried before: {step}, which did not hold: {}",
                    packet.because
                );
            }
            None => {
                let _ = writeln!(out, "   Tried before: no step");
            }
        }
        for (step, why) in &asked.skipped {
            let _ = writeln!(out, "   Not admitted at this target: {step}, because {why}");
        }
    }
    if out.len() > MOST_STATEMENT_BYTES {
        return Err(STATEMENT_TOO_LONG);
    }
    Ok(())
}

/// The one line the `metadata-packet-character` loss is described by on the page, where a page
/// kept the packet without one of its characters (`doc/adr/2682`).
const CHARACTER_LOSS: &str = "the page that keeps the producer's packet does not show this \
     character, and the packet is otherwise laid out as the producer wrote it";

/// Appends one entry per C0 control character a packet row's second step left off the page
/// keeping its packet to a statement's `text`, numbered from `before`, or the bound it would pass
/// (`doc/adr/2682`).
///
/// Every value is computed from the packet — the stream's object number, the character's code
/// point, how often it occurs and its byte offsets in the decoded data — or is this program's
/// fixed words for the requirement, the loss and the reason. The character is written only as
/// its code point, as this page writes every character outside printable ASCII.
pub(super) fn omitted_entries(
    out: &mut String,
    target: Target,
    before: usize,
    omitted: &[super::prepare::OmittedCharacter],
    asked: &Statement,
) -> Result<(), &'static str> {
    if before.saturating_add(omitted.len()) > MOST_STATED_OBJECTS {
        return Err(TOO_MANY_STATED);
    }
    if out.len() > MOST_STATEMENT_BYTES {
        return Err(STATEMENT_TOO_LONG);
    }
    for (offset, character) in omitted.iter().enumerate() {
        let requirement =
            table::requirements().find(|requirement| requirement.id == character.site);
        let citation = requirement
            .and_then(|requirement| requirement.clauses.citation(target))
            .unwrap_or_default();
        let asks = requirement.map_or("", |requirement| requirement.asks);
        // Writing into a `String` cannot fail, so each `write!` result is discarded deliberately.
        let _ = write!(
            out,
            "\n{}. Requirement: {} ({citation})\n   Asks: {asks}\n   Loss: \
             metadata-packet-character, {CHARACTER_LOSS}\n   Object: metadata stream {} {}\n   \
             Character: {}\n   Occurrences: {}\n   Byte offsets in the decoded packet: {}\n",
            before.saturating_add(offset).saturating_add(1),
            character.site,
            character.at.number,
            character.at.generation,
            character.code_point(),
            character.count,
            character.places(),
        );
        match &asked.before {
            Some(step) => {
                let _ = writeln!(
                    out,
                    "   Tried before: {step}, which did not hold: {}",
                    super::prepare::CONTROL_NOT_SET
                );
            }
            None => {
                let _ = writeln!(out, "   Tried before: no step");
            }
        }
        for (step, why) in &asked.skipped {
            let _ = writeln!(out, "   Not admitted at this target: {step}, because {why}");
        }
    }
    if out.len() > MOST_STATEMENT_BYTES {
        return Err(STATEMENT_TOO_LONG);
    }
    Ok(())
}

/// The one line the `document-information-entry` loss is described by on the page, where the
/// packet had no form for an entry's value (`doc/adr/2681`).
const INFORMATION_LOSS: &str = "the document information dictionary is not in this document, and \
     this entry's value, which the XMP packet has no form for, went with it";

/// The same line where the entry's text moved and only bytes that hold no character did not (ADR
/// 9857).
const UNDEFINED_BYTES_LOSS: &str = "the document information dictionary is not in this document; \
     this entry's text is in the XMP packet without the bytes below, which hold no character";

/// Appends one entry per document information dictionary entry an information row's second step
/// removed to a statement's `text`, numbered from `before`, or the bound it would pass
/// (`doc/adr/2681`).
///
/// Every value is computed from the source — the key's name as ISO 32000-2 §7.3.5 writes it, the
/// value's type and size — or is this program's fixed words for the requirement, the loss and the
/// reason, as `CLAUDE.md`'s first authoring amendment allows. The value itself is never written:
/// it is what the packet had no form for. Bytes the text moved without are written in hexadecimal.
pub(super) fn information_entries(
    out: &mut String,
    target: Target,
    before: usize,
    removed: &[super::prepare::RemovedInformation],
    asked: &Statement,
) -> Result<(), &'static str> {
    if before.saturating_add(removed.len()) > MOST_STATED_OBJECTS {
        return Err(TOO_MANY_STATED);
    }
    if out.len() > MOST_STATEMENT_BYTES {
        return Err(STATEMENT_TOO_LONG);
    }
    for (offset, entry) in removed.iter().enumerate() {
        let loss = if entry.undefined.is_some() {
            UNDEFINED_BYTES_LOSS
        } else {
            INFORMATION_LOSS
        };
        let requirement = table::requirements().find(|requirement| requirement.id == entry.site);
        let citation = requirement
            .and_then(|requirement| requirement.clauses.citation(target))
            .unwrap_or_default();
        let asks = requirement.map_or("", |requirement| requirement.asks);
        // Writing into a `String` cannot fail, so each `write!` result is discarded deliberately.
        let _ = write!(
            out,
            "\n{}. Requirement: {} ({citation})\n   Asks: {asks}\n   Loss: \
             document-information-entry, {loss}\n   Key: {}\n   Value: {}\n",
            before.saturating_add(offset).saturating_add(1),
            entry.site,
            entry.key,
            entry.value,
        );
        if let Some(undefined) = &entry.undefined {
            let _ = writeln!(
                out,
                "   Bytes, in hexadecimal, each at its offset: {undefined}"
            );
        }
        match &asked.before {
            Some(step) => {
                let _ = writeln!(
                    out,
                    "   Tried before: {step}, which did not hold: {}",
                    entry.because
                );
            }
            None => {
                let _ = writeln!(out, "   Tried before: no step");
            }
        }
        for (step, why) in &asked.skipped {
            let _ = writeln!(out, "   Not admitted at this target: {step}, because {why}");
        }
    }
    if out.len() > MOST_STATEMENT_BYTES {
        return Err(STATEMENT_TOO_LONG);
    }
    Ok(())
}

/// Appends the entry for the loss [`super::Loss::RecoveredStructure`] to a statement's `text`,
/// numbered `index` from zero, or the bound it would pass (`doc/adr/2669`).
///
/// Every value is the rebuild's own, read from the source: the count the source states, where it
/// states one (ISO 32000-2 §7.7.3.2 Table 30's root `/Count`, or Annex F.3.3 Table F.1's `/N`), the
/// pages the archive holds, how many of them this reader found by their own `/Type /Page`
/// declaration, whether the catalog is the producer's, how many `/Kids` entries named no object,
/// and each page read in part. The entry names no requirement, as the `page-not-held` entry does
/// not: the refusal the loss lifts is the source's structure (`doc/adr/2502`).
pub(super) fn recovered_entry(
    out: &mut String,
    index: usize,
    structure: &RecoveredStructure,
) -> Result<(), &'static str> {
    if out.len() > MOST_STATEMENT_BYTES || structure.read_in_part.len() > MOST_STATED_OBJECTS {
        return Err(STATEMENT_TOO_LONG);
    }
    // Writing into a `String` cannot fail, so each `write!` result is discarded deliberately.
    let _ = write!(
        out,
        "\n{}. Loss: recovered-structure, {RECOVERED_LOSS}\n",
        index.saturating_add(1)
    );
    let _ = match structure.stated {
        Some(stated) => writeln!(
            out,
            "   Pages the source states: {}, in {} ({})",
            stated.stated,
            stated.stated_by,
            count_clause(stated.stated_by)
        ),
        None => writeln!(out, "   Pages the source states: no count is stated"),
    };
    let _ = writeln!(
        out,
        "   Pages this document holds: {}, each the producer's",
        structure.pages
    );
    if let Some(scanned) = structure.scanned {
        let _ = writeln!(
            out,
            "   Pages found by their own /Type /Page declaration: {scanned}, in ascending object \
             number"
        );
    }
    let _ = writeln!(
        out,
        "   Catalog: {}",
        match structure.catalog {
            RecoveredCatalog::Kept => "the producer's, with /Type and /Pages stated",
            RecoveredCatalog::Written => "written, stating /Type and /Pages only",
        }
    );
    if structure.naming_nothing > 0 {
        let _ = writeln!(
            out,
            "   /Kids entries naming no object, not written: {}",
            structure.naming_nothing
        );
    }
    for read in &structure.read_in_part {
        let _ = writeln!(
            out,
            "   Page {} read in part: {} entries, reading stopped at byte {} of the source",
            read.page, read.entries, read.stopped_at
        );
    }
    if out.len() > MOST_STATEMENT_BYTES {
        return Err(STATEMENT_TOO_LONG);
    }
    Ok(())
}

/// The clause a count of pages is stated in, by the words naming where it is read from.
fn count_clause(stated_by: &str) -> &'static str {
    if stated_by == pdf_archive::pages_held::STATED_BY_LINEARIZATION {
        "ISO 32000-2 F.3.3, Table F.1"
    } else {
        "ISO 32000-2 7.7.3.2, Table 30"
    }
}

/// The one line the `page-not-held` loss is described by on the page.
const NOT_HELD_LOSS: &str = "the source's page tree states more pages than the file holds where \
     its cross-reference information places them, and nothing is drawn for a page that is not there";

/// Appends the entry for the loss [`super::Loss::PageNotHeld`] to a statement's `text`, numbered
/// `index` from zero, or the bound it would pass (`doc/adr/2596`).
///
/// Both counts are the rebuild's own, read from the source rather than handed in by a profile: the
/// count the source states in ISO 32000-2 §7.7.3.2 Table 30's `/Count` of its page tree root, or in
/// a linearization parameter dictionary's `/N` (Annex F), and the count the archive holds. The
/// entry names no requirement, because no requirement of ISO 19005 declines the source: the
/// refusal the loss lifts is the source's structure (`doc/adr/2502`).
pub(super) fn not_held_entry(
    out: &mut String,
    index: usize,
    not_held: NotHeld,
) -> Result<(), &'static str> {
    if out.len() > MOST_STATEMENT_BYTES {
        return Err(STATEMENT_TOO_LONG);
    }
    let clause = count_clause(not_held.stated_by);
    // Writing into a `String` cannot fail, so the `write!` result is discarded deliberately.
    let _ = write!(
        out,
        "\n{}. Loss: page-not-held, {NOT_HELD_LOSS}\n   Pages the source states: {}, in {} \
         ({clause})\n   Pages this document holds: {}, each the producer's\n",
        index.saturating_add(1),
        not_held.stated,
        not_held.stated_by,
        not_held.carried,
    );
    if out.len() > MOST_STATEMENT_BYTES {
        return Err(STATEMENT_TOO_LONG);
    }
    Ok(())
}

/// The one line the `document-as-images` loss is described by on the page.
const PICTURED_LOSS: &str = "the document could not be written again as it was, so each page is one \
     picture of itself as this program drew it, with its text invisible under the picture; tags, \
     layers, form fields and scripts are not in this document, nor a bookmark or a \
     link that leads nowhere in it";

/// Appends the entry for the loss [`super::Loss::DocumentAsImages`] to a statement's `text`, numbered
/// `index` from zero, or the bound it would pass (ADR 11577).
///
/// It names no requirement, as the rebuild's entries do not: what stopped the other answers is its
/// `Because` line, this program's own words for its refusal.
pub(super) fn pictured_entry(
    out: &mut String,
    index: usize,
    note: &super::DocumentAsPictures,
) -> Result<(), &'static str> {
    // Writing into a `String` cannot fail, so the `write!` result is discarded deliberately.
    let _ = write!(
        out,
        "\n{}. Loss: document-as-images, {PICTURED_LOSS}\n   Pages drawn: {}\n   Carried: {}\n   \
         Bookmarks, page labels and links: {}\n   Because: {}\n",
        index.saturating_add(1),
        note.pages,
        note.carried.words(),
        Some(note.ways.sentence())
            .filter(|ways| !ways.is_empty())
            .unwrap_or_else(|| "none".to_owned()),
        escaped(&note.because),
    );
    if let Some(held) = note.not_held {
        let _ = writeln!(
            out,
            "   Loss: page-not-held, {} states {} pages and this document holds {}",
            held.stated_by, held.stated, held.carried
        );
    }
    if out.len() > MOST_STATEMENT_BYTES {
        return Err(STATEMENT_TOO_LONG);
    }
    Ok(())
}

/// The one line the `signature-assertion` loss is described by on the page.
const SIGNATURE_LOSS: &str = "this conversion rewrote the bytes the signature covered, so its \
     value is not in this document, and what it stated over the source is written here";

/// Appends one entry per signature the conversion removed to a statement's `text`, numbered from
/// `before`, or the bound it would pass (ADR 9134).
///
/// A rewrite leaves no signature that verifies (ISO 32000-2 §12.8.1), and the loss is asked of
/// every signed source at every target, so no failed row's entry carries it and the entries name
/// no requirement, as the rebuild's do. Each entry is the report's own facts about the signature
/// (`super::report::describe_signature`): what holds it, its kind, who signed and when (ADR 11111),
/// `/Reason` as the source states it, and the coverage, integrity and authenticity sentences this program
/// wrote when it verified the signature over the source's bytes. A value the source states is
/// written with every character outside printable ASCII as `<U+XXXX>`. Where the signed original
/// is attached, `signed_original` is the name it is filed under, and each entry says the
/// signature can still be verified there (ADR 9166).
pub(super) fn signature_entries(
    out: &mut String,
    before: usize,
    signatures: &[super::SourceSignature],
    signed_original: Option<&str>,
) -> Result<(), &'static str> {
    if signatures.len() > MOST_STATED_OBJECTS {
        return Err(TOO_MANY_STATED);
    }
    for (offset, signature) in signatures.iter().enumerate() {
        if out.len() > MOST_STATEMENT_BYTES {
            return Err(STATEMENT_TOO_LONG);
        }
        let kind = if signature.timestamp {
            "a document timestamp (ISO 32000-2 12.8.5)"
        } else if signature.permitted.is_some() {
            "a certification signature (ISO 32000-2 12.8.2.2)"
        } else {
            "a signature (ISO 32000-2 12.8.1)"
        };
        let stated = |value: Option<&String>| {
            value.map_or_else(|| "not stated".to_owned(), |value| escaped(value))
        };
        let named = signature.name.as_ref().map(super::report::signer_named);
        // Writing into a `String` cannot fail, so each `write!` result is discarded deliberately.
        let _ = write!(
            out,
            "\n{}. Loss: signature-assertion, {SIGNATURE_LOSS}\n   Held by: {}\n   Kind: {kind}\n   \
             Name: {}\n   Time of signing: {}\n   Reason: {}\n",
            before.saturating_add(offset).saturating_add(1),
            escaped(&signature.at.to_string()),
            stated(named.as_ref()),
            stated(signature.signed_at.as_ref()),
            stated(signature.reason.as_ref()),
        );
        if let Some(stated) = &signature.stated_name {
            let _ = writeln!(out, "   Named otherwise by the file: {}", escaped(stated));
        }
        for (what, said) in signature.stated.each() {
            let _ = writeln!(out, "   {what}, not verified here: {}", escaped(&said));
        }
        if let Some(permitted) = &signature.permitted {
            let _ = writeln!(
                out,
                "   DocMDP permitted: {} and nothing else",
                escaped(permitted)
            );
        }
        let _ = write!(
            out,
            "   Byte range over the source: {}\n   Integrity over the source: {}\n   \
             Authenticity over the source: {}\n",
            escaped(&signature.coverage),
            escaped(&signature.integrity),
            escaped(&signature.authenticity),
        );
        if let Some(name) = signed_original {
            let _ = writeln!(
                out,
                "   Still carried by: the signed original, embedded whole in this document as the \
                 file {}, over whose bytes the signature can be verified",
                escaped(name)
            );
        }
    }
    if out.len() > MOST_STATEMENT_BYTES {
        return Err(STATEMENT_TOO_LONG);
    }
    Ok(())
}

/// The one line the `unmapped-structure-type` loss is described by on the page.
const UNMAPPED_LOSS: &str = "the source states PDF 2.0 and this document is written with a PDF \
     1.7 header; an element of this type is kept with its namespace, and no role mapping in the \
     source brings the type to one ISO 32000-1 defines, so a reader of PDF 1.7 reads it as no \
     standard structure type, and what the type means is read only by a reader of PDF 2.0";

/// The requirement whose header rewrite takes the loss `unmapped-structure-type`.
const UNMAPPED_SITE: &str = super::header::SITE;

/// Appends one entry per structure type the header's lowering keeps unmapped, the loss
/// [`super::Loss::UnmappedStructureType`], to a statement's `text`, the first numbered `index`
/// from zero, or the bound it would pass (ADR 4942).
///
/// Every fact is the lowering's own reading of the source ([`super::lowering`]): the type as the
/// element's `/S` spells it and how many elements are of it — the same two the report's line and
/// `xmpMM:History` name it by. The requirement is the header's, whose rewrite takes the loss, with
/// its identifier, citation and `asks` sentence from the table; the loss's line is
/// [`UNMAPPED_LOSS`].
pub(super) fn unmapped_entries(
    out: &mut String,
    target: Target,
    index: usize,
    unmapped: &[(String, usize)],
) -> Result<(), &'static str> {
    let requirement = table::requirements().find(|requirement| requirement.id == UNMAPPED_SITE);
    let citation = requirement
        .and_then(|requirement| requirement.clauses.citation(target))
        .unwrap_or_default();
    let asks = requirement.map_or("", |requirement| requirement.asks);
    for (offset, (element, places)) in unmapped.iter().enumerate() {
        if out.len() > MOST_STATEMENT_BYTES || element.len() > MOST_STATEMENT_BYTES {
            return Err(STATEMENT_TOO_LONG);
        }
        // Writing into a `String` cannot fail, so the `write!` result is discarded deliberately.
        let _ = write!(
            out,
            "\n{}. Requirement: {UNMAPPED_SITE} ({citation})\n   Asks: {asks}\n   Loss: \
             unmapped-structure-type, {UNMAPPED_LOSS}\n   Structure type: {}\n   Elements of \
             this type: {places}\n",
            index.saturating_add(offset).saturating_add(1),
            escaped(element),
        );
    }
    if out.len() > MOST_STATEMENT_BYTES {
        return Err(STATEMENT_TOO_LONG);
    }
    Ok(())
}

/// Appends one entry per font written from the outlines this viewer drew, the loss
/// [`super::Loss::ProgramRedrawn`], to a statement's `text`, the first numbered `index` from zero,
/// or the bound it would pass (ADR 9903).
///
/// Each entry names the font as the source and the archive state it and what of it the archive
/// holds, the facts the report's line and `xmpMM:History` name it by.
pub(super) fn redrawn_entries(
    out: &mut String,
    target: Target,
    index: usize,
    fonts: &[super::RedrawnFont],
) -> Result<(), &'static str> {
    const SITE: &str = super::config::STATED_FONTS;
    let requirement = table::requirements().find(|requirement| requirement.id == SITE);
    let citation = requirement
        .and_then(|requirement| requirement.clauses.citation(target))
        .unwrap_or_default();
    let asks = requirement.map_or("", |requirement| requirement.asks);
    for (offset, font) in fonts.iter().enumerate() {
        if out.len() > MOST_STATEMENT_BYTES || font.font.len() > MOST_STATEMENT_BYTES {
            return Err(STATEMENT_TOO_LONG);
        }
        let object = font.object.map_or_else(
            || "none; it stood inside a resource dictionary".to_owned(),
            |id| format!("{} {} R", id.number, id.generation),
        );
        let gone = if font.stand_in {
            "the source holds no program that can be read, and the outlines are those of the face \
             this viewer drew in its place"
        } else {
            "the producer's program and its hinting are gone"
        };
        // Writing into a `String` cannot fail, so the `write!` result is discarded deliberately.
        let _ = write!(
            out,
            "\n{}. Requirement: {SITE} ({citation})\n   Asks: {asks}\n   Loss: program-redrawn, \
             the font's program is built from the outlines this viewer drew, one glyph for each \
             character shown, at the source's widths and with its text; {gone}\n   Font: {}\n   \
             Object: {object}\n   Written as: {}\n   Glyphs: {}, of which {} state a \
             character\n",
            index.saturating_add(offset).saturating_add(1),
            escaped(&font.font),
            escaped(&font.written),
            font.glyphs,
            font.characters,
        );
        if font.counted > 0 {
            let _ = writeln!(
                out,
                "   No character: {} of the codes, which this viewer read one for by counting on past \
                 the end of a ToUnicode range of the source",
                font.counted
            );
        }
        if font.counted_written > 0 {
            let _ = writeln!(
                out,
                "   Character counted on to: {} of the codes, past the end of a ToUnicode range of the \
                 source, each written with the character this viewer read for it",
                font.counted_written
            );
        }
        if font.undrawn > 0 {
            let _ = writeln!(
                out,
                "   Not drawn: {} of the glyphs, which this viewer could not draw from the \
                 producer's program and the archive does not show",
                font.undrawn
            );
        }
        if font.unshaped > 0 {
            let _ = writeln!(
                out,
                "   No shape: {} of the glyphs, which the producer's program describes as made of \
                 themselves, so that no reader could draw them and the archive shows none",
                font.unshaped
            );
        }
        if !font.readings.is_empty() {
            let _ = writeln!(out, "   Beside it: {}", font.readings.words());
        }
    }
    if out.len() > MOST_STATEMENT_BYTES {
        return Err(STATEMENT_TOO_LONG);
    }
    Ok(())
}

/// The one line the `content-as-drawn` loss is described by on the page.
const RUN_LOSS: &str = "the content stream held a run of characters ISO 32000-2 7.2.3 makes one \
     token and 7.3.3 spells as no number, and the number this viewer draws for it is written in its \
     place; the characters after that number are gone";

/// Appends one entry per run the operator row wrote as the number this reader draws, the loss
/// [`super::Loss::ContentAsDrawn`], to a statement's `text`, the first numbered `index` from zero,
/// or the bound it would pass (`doc/adr/2638`).
///
/// Every fact is the rewrite's own record ([`super::WrittenRun`]): the pages the checker read the
/// run on, the content stream it stood in, the producer's bytes and the number written. A byte
/// outside printable ASCII is written `\xHH`, the report's spelling, so the page and the report
/// name one run alike.
pub(super) fn runs_entry(
    out: &mut String,
    target: Target,
    index: usize,
    runs: &[super::WrittenRun],
) -> Result<(), &'static str> {
    let requirement =
        table::requirements().find(|requirement| requirement.id == super::config::STATED_RUNS);
    let citation = requirement
        .and_then(|requirement| requirement.clauses.citation(target))
        .unwrap_or_default();
    let asks = requirement.map_or("", |requirement| requirement.asks);
    for (offset, written) in runs.iter().enumerate() {
        if out.len() > MOST_STATEMENT_BYTES {
            return Err(STATEMENT_TOO_LONG);
        }
        let pages = written
            .pages
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        // Writing into a `String` cannot fail, so the `write!` result is discarded deliberately.
        let _ = write!(
            out,
            "\n{}. Requirement: {} ({citation})\n   Asks: {asks}\n   Loss: content-as-drawn, \
             {RUN_LOSS}\n   Pages: {pages}\n   Object: content stream {} {}\n   Run as the producer \
             wrote it: {}\n   {}\n",
            index.saturating_add(offset).saturating_add(1),
            super::config::STATED_RUNS,
            written.object.number,
            written.object.generation,
            super::as_drawn::spelled(&written.run),
            if written.number.is_empty() {
                "Written as: white space (ISO 32000-2 7.2.3)".to_owned()
            } else {
                format!(
                    "Number written: {} (ISO 32000-2 7.3.3)",
                    super::as_drawn::spelled(&written.number)
                )
            },
        );
    }
    if out.len() > MOST_STATEMENT_BYTES {
        return Err(STATEMENT_TOO_LONG);
    }
    Ok(())
}

/// The one line the `tagging-of-preserved-marks` loss is described by on the page.
const MARKS_LOSS: &str = "the document describes its content in a structure tree, and the normal \
     appearance of this annotation, which the target does not admit, is drawn on a page this \
     conversion appended, enclosed as an artifact that no structure element describes (ISO 32000-2 \
     14.8.2.2.2); a reader that reads the page by its structure passes over these marks";

/// The one line the page describes the `forbidden-annotation` loss by, for an annotation whose
/// marks no page carries.
const UNKEPT_MARKS_LOSS: &str = "the target does not admit this annotation, so it is removed, and \
     what a window showed of it is on no page of this file: the file states no appearance of it \
     that a page could carry, or the target admits none outside the document's structure tree";

/// The one line the page describes the `tagging-of-preserved-marks` loss by, for an attached file's pages.
const FILE_PAGES_LOSS: &str = "the document describes its content in a structure tree, and the pages of \
     this attached file, which the target does not admit as a file, are drawn on pages this conversion \
     appended, enclosed as an artifact that no structure element describes (ISO 32000-2 14.8.2.2.2); a \
     reader that reads the document by its structure passes over them";

/// One thing whose marks the page names: kept outside a tagged document's structure tree, or on no page.
#[derive(Debug, Clone, Copy)]
pub(super) struct MarksStated<'a> {
    /// The requirement the row answers.
    pub(super) site: &'static str,
    /// Whose marks they are.
    pub(super) of: MarksOf<'a>,
}

/// Whose marks a [`MarksStated`] names.
#[derive(Debug, Clone, Copy)]
pub(super) enum MarksOf<'a> {
    /// A removed annotation's.
    Annotation {
        /// The annotation, as the removal recorded it.
        removed: &'a super::prepare::RemovedAnnotation,
        /// Whether a page carries its marks; the loss is the annotation's own where none does.
        kept: bool,
    },
    /// An attached file's, drawn on appended pages.
    File {
        /// The file specification, in the source's numbering.
        at: ObjectId,
        /// The name it gives the file.
        name: &'a str,
    },
}

/// Appends one entry per annotation or attached file whose marks stand outside the structure tree, the loss
/// [`super::Loss::TaggingOfPreservedMarks`], and per annotation whose marks are on no page, the loss
/// [`super::Loss::ForbiddenAnnotation`], to a statement's `text`, the first numbered `index` from
/// zero, or the bound it would pass (`doc/adr/3518`, ADR 9871, ADR 11617).
///
/// Every fact is the removal's own record: an annotation's object, its `/Subtype` as the file spells it, and
/// the producer's page it was on — the same three the report's row subject names it by — or a file's
/// specification and name. The requirement's identifier, citation and `asks` sentence are the table's.
pub(super) fn marks_entries(
    out: &mut String,
    target: Target,
    index: usize,
    marks: &[MarksStated<'_>],
) -> Result<(), &'static str> {
    for (offset, stated) in marks.iter().enumerate() {
        let said = match stated.of {
            MarksOf::Annotation { removed, .. } => removed.subtype.as_str(),
            MarksOf::File { name, .. } => name,
        };
        if out.len() > MOST_STATEMENT_BYTES || said.len() > MOST_STATEMENT_BYTES {
            return Err(STATEMENT_TOO_LONG);
        }
        let requirement = table::requirements().find(|requirement| requirement.id == stated.site);
        let citation = requirement
            .and_then(|requirement| requirement.clauses.citation(target))
            .unwrap_or_default();
        let asks = requirement.map_or("", |requirement| requirement.asks);
        let (loss, line) = match stated.of {
            MarksOf::Annotation { kept: true, .. } => {
                (super::Loss::TaggingOfPreservedMarks, MARKS_LOSS)
            }
            MarksOf::Annotation { kept: false, .. } => {
                (super::Loss::ForbiddenAnnotation, UNKEPT_MARKS_LOSS)
            }
            MarksOf::File { .. } => (super::Loss::TaggingOfPreservedMarks, FILE_PAGES_LOSS),
        };
        let loss = loss.word();
        // Writing into a `String` cannot fail, so the `write!` result is discarded deliberately.
        let _ = write!(
            out,
            "\n{}. Requirement: {} ({citation})\n   Asks: {asks}\n   Loss: {loss}, {line}\n",
            index.saturating_add(offset).saturating_add(1),
            stated.site,
        );
        let _ = match stated.of {
            MarksOf::Annotation { removed, .. } => writeln!(
                out,
                "   Object: {} annotation {} {}\n   Page it was on: {}",
                escaped(said),
                removed.at.number,
                removed.at.generation,
                removed.page.saturating_add(1),
            ),
            MarksOf::File { at, .. } => writeln!(
                out,
                "   Object: embedded file {}, file specification {} {}",
                escaped(said),
                at.number,
                at.generation,
            ),
        };
    }
    if out.len() > MOST_STATEMENT_BYTES {
        return Err(STATEMENT_TOO_LONG);
    }
    Ok(())
}

/// The one line the `type3-width-as-drawn` loss is described by on the page.
const TYPE3_WIDTH_LOSS: &str = "the glyph procedure's d0 or d1 stated a horizontal width other \
     than the one its font's Widths array gives the glyph, which ISO 32000-2 Table 111 asks it to be \
     consistent with, and the font's width, the one ISO 32000-2 9.2.4 lays the page out by, is \
     written in its place; the width the procedure stated is gone from it";

/// Appends one entry per width the Type 3 width row wrote into a glyph procedure, the loss
/// [`super::Loss::Type3WidthAsDrawn`], to a statement's `text`, the first numbered `index` from
/// zero, or the bound it would pass (`doc/adr/2917`).
///
/// Every fact is the rewrite's own record ([`super::RestatedType3Width`]): the font whose
/// `/Widths` states the width, the glyph name, the procedure the producer wrote and the copy where
/// one was made, the operator, the operand as the producer's bytes spell it and the width written
/// in ISO 32000-2 §7.3.3's spelling — the same words `xmpMM:History` and the report name it by,
/// a byte outside printable ASCII written `\xHH` as the operator row's page writes one.
pub(super) fn type3_widths_entry(
    out: &mut String,
    target: Target,
    index: usize,
    widths: &[super::RestatedType3Width],
) -> Result<(), &'static str> {
    let site = super::config::STATED_TYPE3_WIDTHS;
    let requirement = table::requirements().find(|requirement| requirement.id == site);
    let citation = requirement
        .and_then(|requirement| requirement.clauses.citation(target))
        .unwrap_or_default();
    let asks = requirement.map_or("", |requirement| requirement.asks);
    for (offset, written) in widths.iter().enumerate() {
        if out.len() > MOST_STATEMENT_BYTES {
            return Err(STATEMENT_TOO_LONG);
        }
        let font = written.font.map_or_else(
            || "a font dictionary written directly in a resource dictionary".to_owned(),
            |font| format!("dictionary {} {}", font.number, font.generation),
        );
        let copy = if written.written_at == written.procedure {
            String::new()
        } else {
            format!(
                "\n   Copy written for this font: stream {} {}",
                written.written_at.number, written.written_at.generation
            )
        };
        // Writing into a `String` cannot fail, so the `write!` result is discarded deliberately.
        let _ = write!(
            out,
            "\n{}. Requirement: {site} ({citation})\n   Asks: {asks}\n   Loss: type3-width-as-drawn, \
             {TYPE3_WIDTH_LOSS}\n   Font: {font}\n   Glyph: /{}\n   Procedure: stream {} {}{copy}\n   \
             Width as the producer wrote it: {} {}\n   Width written: {} (the font's Widths, \
             ISO 32000-2 9.6.4)\n",
            index.saturating_add(offset).saturating_add(1),
            super::as_drawn::spelled(written.glyph.as_bytes()),
            written.procedure.number,
            written.procedure.generation,
            super::as_drawn::spelled(written.was.as_bytes()),
            written.operator,
            super::type3_widths::spelled(written.width),
        );
    }
    if out.len() > MOST_STATEMENT_BYTES {
        return Err(STATEMENT_TOO_LONG);
    }
    Ok(())
}

/// What a row whose statement is its first step says was tried: nothing.
static NOTHING_TRIED: Statement = Statement {
    before: None,
    skipped: Vec::new(),
};

/// One object's lines.
fn entry(
    out: &mut String,
    document: &Document,
    target: Target,
    index: usize,
    outcome: &AttachmentOutcome,
    asked: &Statement,
) {
    let requirement = table::requirements().find(|requirement| requirement.id == outcome.site);
    let citation = requirement
        .and_then(|requirement| requirement.clauses.citation(target))
        .unwrap_or_default();
    let asks = requirement.map_or("", |requirement| requirement.asks);
    let (media_type, bytes) = embedded(document, outcome.object);
    // Writing into a `String` cannot fail, so each `write!` result is discarded deliberately.
    let _ = write!(
        out,
        "\n{}. Requirement: {} ({citation})\n   Asks: {asks}\n   Loss: embedded-file, {EMBEDDED_FILE_LOSS}\n   \
         Object: file specification {} {}\n   Name: {}\n",
        index.saturating_add(1),
        outcome.site,
        outcome.object.number,
        outcome.object.generation,
        escaped(&outcome.name),
    );
    match &bytes {
        Some(bytes) => {
            let _ = write!(
                out,
                "   Decoded length: {} bytes\n   SHA-256: {}\n",
                bytes.len(),
                hex(&Sha256::digest(bytes))
            );
        }
        None => out.push_str("   Decoded length: the stream does not decode\n"),
    }
    let _ = writeln!(
        out,
        "   Media type: {}",
        media_type
            .as_deref()
            .map_or_else(|| "not stated".to_owned(), escaped)
    );
    match (&asked.before, &outcome.answer) {
        (Some(step), AttachmentAnswer::Removed(because)) => {
            let _ = writeln!(
                out,
                "   Tried before: {step}, which did not hold: {because}"
            );
        }
        _ => out.push_str("   Tried before: no step\n"),
    }
    for (step, why) in &asked.skipped {
        let _ = writeln!(out, "   Not admitted at this target: {step}, because {why}");
    }
}

/// One entry a halftone row's or the `ActualText` row's step took from one object, to be stated
/// (`doc/adr/2562`, `doc/adr/2892`).
pub(super) struct GraphicsEntry<'a> {
    /// The row whose words the entry is stated in, one of [`super::config::STATED_GRAPHICS`].
    pub(super) site: &'static str,
    /// The requirement whose rewrite takes the entry: the row's own, or the header's for a key
    /// the lowering to a `%PDF-1.7` header takes off (ADR 6949).
    pub(super) requirement: &'static str,
    /// The graphics state or halftone the entry is taken from, in the source's numbering.
    pub(super) object: ObjectId,
    /// What the row says was tried before the loss.
    pub(super) asked: &'a Statement,
}

/// What the page says of one halftone row's entry: the object the entry is in, the key, what is
/// written in its place, the loss word and its one line — all fixed here, so the page states
/// nothing a reader could not check against the source and this table.
struct Taken {
    site: &'static str,
    holder: &'static str,
    key: &'static str,
    written: Option<&'static str>,
    loss: &'static str,
    line: &'static str,
}

/// The entries of the rows [`super::config::STATED_GRAPHICS`] names, in its order.
///
/// `super::halftones` is what the first three populations are: a halftone stating `HalftoneName`
/// (ISO 32000-2 §10.6.5.1's pointer into a device's own halftones), a graphics state whose Table
/// 57 `HT` names a halftone of a type other than 1 or 5 and is written `Default`, and a graphics
/// state stating Table 57's `HTO`. The loss words are [`super::Loss::HalftoneName`]'s and
/// [`super::Loss::Halftone`]'s. `super::actual_text` is the fourth: a structure element or a
/// marked-content property list whose `ActualText` holds a Private Use character (ISO 19005-4
/// section 6.2.10.8), the loss [`super::Loss::ActualTextPrivateUse`], whose line says what ISO
/// 32000-2 §14.9.4 leaves of the content once the optional entry is gone (`doc/adr/2892`). The
/// value the page writes is the source's string as it is stated, so the page names the characters
/// without composing any.
const TAKEN: [Taken; 4] = [
    Taken {
        site: "graphics/no-halftone-name",
        holder: "halftone",
        key: "HalftoneName",
        written: None,
        loss: "halftone-name",
        line: "the halftone's name is no longer in this document, so a press holding a halftone of \
               that name screens with the entries this halftone states instead",
    },
    Taken {
        site: "graphics/halftone-type-is-one-or-five",
        holder: "graphics state",
        key: "HT",
        written: Some("Default"),
        loss: "halftone",
        line: "the graphics state names the halftone in effect at the start of the page, and the \
               halftone it named left the file with every object only it reached",
    },
    Taken {
        site: "graphics/no-halftone-origin-in-a-graphics-state",
        holder: "graphics state",
        key: "HTO",
        written: None,
        loss: "halftone",
        line: "the graphics state's halftone origin is no longer in this document, so a press \
               places its screen at its own origin",
    },
    Taken {
        site: "fonts/actual-text-states-no-private-use",
        holder: "dictionary",
        key: "ActualText",
        written: None,
        loss: "actual-text-private-use",
        line: "the replacement text, which held a character of the Unicode Private Use Area, is no \
               longer in this document, so the content it covered is read as its own text",
    },
];

/// Why an entry whose row the table above does not hold is not stated.
const NOT_A_STATED_ROW: &str = "the statement of what this conversion removed was asked to list \
     an entry of a row whose loss it does not state, so no statement page is composed";

/// Why an entry the source does not state is not listed.
const NOT_IN_THE_SOURCE: &str = "the statement of what this conversion removed was asked to list \
     an entry the source's object does not state, so no statement page is composed";

/// One halftone row's lines, every value read from the source here rather than handed in.
fn graphics_entry(
    out: &mut String,
    document: &Document,
    target: Target,
    index: usize,
    stated: &GraphicsEntry<'_>,
    pages: &[usize],
) -> Result<(), &'static str> {
    let taken = TAKEN
        .iter()
        .find(|taken| taken.site == stated.site)
        .ok_or(NOT_A_STATED_ROW)?;
    let object = document.get(stated.object);
    let dict = match &object {
        Object::Dictionary(dict) => dict,
        Object::Stream(stream) => &stream.dict,
        _ => return Err(NOT_IN_THE_SOURCE),
    };
    let value = dict.get(taken.key).ok_or(NOT_IN_THE_SOURCE)?;
    let written = if taken.written.is_none() {
        // What the archive no longer states is stated here with every object it reaches: the page
        // is read without the source, where an object number says nothing (ADR 9607).
        super::transfer::entry_and_reach(
            document,
            taken.key,
            value,
            &mut BTreeSet::new(),
            &mut super::transfer::Budget::default(),
            &VALUE_BOUNDS,
        )
        .map_err(|why| match why {
            super::decision::Because::NotBuiltYet(why) => why,
            _ => NOT_IN_THE_SOURCE,
        })?
        .split_off(taken.key.len().saturating_add(2))
        .into_bytes()
    } else {
        // Which halftone the entry named; the objects it reaches are the screen's own data.
        let mut written = Vec::new();
        pdf_syntax::write::object(value, &mut written).map_err(|_| UNWRITABLE_REAL)?;
        written
    };
    if written.len() > MOST_STATEMENT_BYTES {
        return Err(STATEMENT_TOO_LONG);
    }
    let requirement =
        table::requirements().find(|requirement| requirement.id == stated.requirement);
    let citation = requirement
        .and_then(|requirement| requirement.clauses.citation(target))
        .unwrap_or_default();
    let asks = requirement.map_or("", |requirement| requirement.asks);
    let _ = write!(
        out,
        "\n{}. Requirement: {} ({citation})\n   Asks: {asks}\n   Loss: {}, {}\n   Object: {} {} {}\n",
        index.saturating_add(1),
        stated.requirement,
        taken.loss,
        taken.line,
        taken.holder,
        stated.object.number,
        stated.object.generation,
    );
    match taken.written {
        Some(now) => {
            let _ = writeln!(out, "   Entry written {now}: {}", taken.key);
        }
        None => {
            let _ = writeln!(out, "   Entry removed: {}", taken.key);
        }
    }
    // `pdf_syntax::write::object` writes a string in hexadecimal and a name with its `#xx`
    // escapes, so the value is printable ASCII as written; `escaped` holds that if it changes.
    let _ = writeln!(
        out,
        "   Value in the source: {}",
        escaped(&String::from_utf8_lossy(&written))
    );
    if pages.is_empty() {
        out.push_str("   In the resources of: no page\n");
    } else {
        let _ = writeln!(
            out,
            "   In the resources of page(s): {}",
            pages
                .iter()
                .map(|page| page.saturating_add(1).to_string())
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    out.push_str("   Tried before: ");
    match &stated.asked.before {
        Some(step) => {
            let _ = writeln!(out, "{step}");
        }
        None => out.push_str("no step\n"),
    }
    for (step, why) in &stated.asked.skipped {
        let _ = writeln!(out, "   Not admitted at this target: {step}, because {why}");
    }
    Ok(())
}

/// The most objects [`pages_naming`] visits over every page of the document, each page and each
/// value inside a dictionary or array counted as one.
///
/// `CLAUDE.md` principle 3's explicit budget: the walk is per page, so a document whose pages
/// share one resource graph pays for it once a page, and a page count the tree only claims costs
/// a visit per page asked for. A walk past it refuses the loss by name rather than stating pages
/// it did not finish looking at.
pub(super) const MOST_VISITS: usize = 1 << 20;

/// Why the pages using an entry were not worked out.
pub(super) const PAGES_NOT_WALKED: &str = "the statement of what this conversion removed would \
     visit more than the 1 048 576 objects and values (MOST_VISITS) it may visit to name the pages \
     whose resources reach each object it lists, so no statement page is composed";

/// The zero-based pages whose resources reach each of `objects`, one list per object.
///
/// A page reaches an object where it is reachable from §7.8.3's resource dictionary in force for
/// the page (Table 31's `Resources`, inherited where the page states none) or from the appearance
/// dictionary of one of the page's annotations (§12.5.5), through any chain of references — a
/// graphics state named by a form `XObject`'s own resources, or a halftone named by a graphics
/// state, among them. Nothing else on a page is followed, so a page naming another page's
/// annotation or destination does not reach that page's resources.
fn pages_naming(
    document: &Document,
    objects: &[ObjectId],
) -> Result<Vec<Vec<usize>>, &'static str> {
    pages_naming_within(document, objects, MOST_VISITS)
}

/// [`pages_naming`] under a budget of `most` visits, so that a test can stand at the bound.
fn pages_naming_within(
    document: &Document,
    objects: &[ObjectId],
    most: usize,
) -> Result<Vec<Vec<usize>>, &'static str> {
    let mut out = vec![Vec::new(); objects.len()];
    if objects.is_empty() {
        return Ok(out);
    }
    let mut visits = Visits { done: 0, most };
    // One walk of the tree for every page: `Pages::get` per index reads a flat `/Kids` array from
    // its start each time, n²/2 node reads for a root holding n leaves (ADR 1953), and those reads
    // are not visits this budget counts.
    for (index, page) in pdf_model::Pages::new(document)
        .every()
        .into_iter()
        .enumerate()
    {
        visit(&mut visits)?;
        let Some(page) = page else {
            continue;
        };
        let mut pending = Vec::new();
        for (_, value) in page.resources.iter() {
            references_in(value, &mut pending, &mut visits, 0)?;
        }
        if let Object::Array(annotations) = pdf_model::page_annots(document, &page.dict) {
            for annotation in annotations.iter() {
                let annotation = match annotation {
                    Object::Reference(id) => document.get(*id),
                    direct => direct.clone(),
                };
                if let Some(appearance) = annotation.as_dict().and_then(|dict| dict.get("AP")) {
                    references_in(appearance, &mut pending, &mut visits, 0)?;
                }
            }
        }
        let mut seen = BTreeSet::new();
        while let Some(id) = pending.pop() {
            if !seen.insert(id) {
                continue;
            }
            if let Some(at) = objects.iter().position(|object| *object == id) {
                out[at].push(index);
            }
            references_in(&document.get(id), &mut pending, &mut visits, 0)?;
        }
    }
    Ok(out)
}

/// The deepest a direct value is followed into, `pdf_syntax::Limits::DEFAULT`'s `max_depth`: the
/// parser admitted nothing deeper, so a value past it is not one this document holds.
const MOST_DEPTH: usize = 256;

/// The visits [`pages_naming_within`] has made, and the most it may.
struct Visits {
    done: usize,
    most: usize,
}

/// One more visit, or [`PAGES_NOT_WALKED`] past the budget.
fn visit(visits: &mut Visits) -> Result<(), &'static str> {
    visits.done = visits.done.saturating_add(1);
    if visits.done > visits.most {
        return Err(PAGES_NOT_WALKED);
    }
    Ok(())
}

/// Every reference inside one value, its direct dictionaries, arrays and stream dictionary
/// included, each value counted as a visit.
fn references_in(
    value: &Object,
    into: &mut Vec<ObjectId>,
    visits: &mut Visits,
    depth: usize,
) -> Result<(), &'static str> {
    visit(visits)?;
    if depth > MOST_DEPTH {
        return Err(PAGES_NOT_WALKED);
    }
    let below = depth.saturating_add(1);
    match value {
        Object::Reference(id) => into.push(*id),
        Object::Dictionary(dict) => {
            for (_, value) in dict.iter() {
                references_in(value, into, visits, below)?;
            }
        }
        Object::Stream(stream) => {
            for (_, value) in stream.dict.iter() {
                references_in(value, into, visits, below)?;
            }
        }
        Object::Array(items) => {
            for item in items.iter() {
                references_in(item, into, visits, below)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// §7.11.4's embedded file stream a specification names, `/UF` before `/F`: its `/Subtype` and
/// its decoded bytes, decoded under the document's own limits.
fn embedded(
    document: &Document,
    specification: ObjectId,
) -> (Option<String>, Option<std::sync::Arc<[u8]>>) {
    let object = document.get(specification);
    let Some(files) = object.as_dict().map(|dict| document.get_key(dict, "EF")) else {
        return (None, None);
    };
    let Some(files) = files.as_dict() else {
        return (None, None);
    };
    for key in ["UF", "F"] {
        if let Object::Stream(stream) = document.get_key(files, key) {
            let media_type = match document.get_key(&stream.dict, "Subtype") {
                Object::Name(name) => Some(String::from_utf8_lossy(name.as_bytes()).into_owned()),
                _ => None,
            };
            return (media_type, document.decoded_stream_data(&stream));
        }
    }
    (None, None)
}

/// A file's characters with everything outside printable ASCII written `<U+XXXX>`.
pub(super) fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        if character.is_ascii_graphic() || character == ' ' {
            out.push(character);
        } else {
            let _ = write!(out, "<U+{:04X}>", u32::from(character));
        }
    }
    out
}

/// Lower-case hexadecimal.
pub(super) fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().saturating_mul(2));
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use pdf_archive::{Level, Target};
    use pdf_syntax::Document;
    use pdf_syntax::object::ObjectId;

    use super::super::config::Statement;
    use super::super::report::{AttachmentAnswer, AttachmentOutcome};
    use super::{
        GraphicsEntry, MOST_STATED_OBJECTS, MOST_VISITS, PAGES_NOT_WALKED, STATEMENT_TOO_LONG,
        TOO_MANY_STATED, escaped, graphics_entry, pages_naming_within, text,
    };

    fn a_document() -> Document {
        Document::open(
            b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type \
              /Pages /Kids [] /Count 0 >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n"
                .to_vec(),
        )
        .expect("the fixture opens")
    }

    fn removed(number: u32, name: String) -> AttachmentOutcome {
        AttachmentOutcome {
            site: "embedded-files/embedded-file-is-itself-pdfa",
            object: ObjectId::new(number, 0),
            name,
            answer: AttachmentAnswer::Removed("the row discards it".to_owned()),
            annotations: Vec::new(),
            stated_on: None,
            lost: Vec::new(),
        }
    }

    const NOTHING_TRIED: Statement = Statement {
        before: None,
        skipped: Vec::new(),
    };

    #[test]
    fn one_object_past_the_count_is_refused_before_any_is_read() {
        let document = a_document();
        let outcomes: Vec<AttachmentOutcome> = (0..=MOST_STATED_OBJECTS)
            .map(|index| removed(u32::try_from(index).expect("small"), format!("f{index}")))
            .collect();
        let listed: Vec<&AttachmentOutcome> = outcomes.iter().collect();
        assert_eq!(
            text(
                &document,
                Target::Two(Level::B),
                Some((&listed, &NOTHING_TRIED)),
                &[]
            ),
            Err(TOO_MANY_STATED)
        );
        assert!(
            text(
                &document,
                Target::Two(Level::B),
                Some((&listed[..MOST_STATED_OBJECTS], &NOTHING_TRIED)),
                &[]
            )
            .is_ok(),
            "the bound itself is stated"
        );
    }

    #[test]
    fn a_name_longer_than_the_statement_is_refused_before_it_is_written() {
        let document = a_document();
        let long = removed(9, "n".repeat(64 * 1024 + 1));
        assert_eq!(
            text(
                &document,
                Target::Two(Level::B),
                Some((&[&long], &NOTHING_TRIED)),
                &[]
            ),
            Err(STATEMENT_TOO_LONG)
        );
    }

    /// One page whose graphics state is named through a form `XObject`'s own resources, and whose
    /// resources reach a cycle back to themselves.
    fn a_page_reaching_a_graphics_state() -> Document {
        Document::open(
            b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type \
              /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n3 0 obj\n<< /Type /Page /Parent 2 0 R \
              /MediaBox [0 0 10 10] /Resources 4 0 R >>\nendobj\n4 0 obj\n<< /XObject << /X0 \
              5 0 R >> /Again 4 0 R >>\nendobj\n5 0 obj\n<< /Type /XObject /Subtype /Form \
              /BBox [0 0 1 1] /Resources << /ExtGState << /G0 6 0 R >> >> /Length 0 >>\nstream\n\
              \nendstream\nendobj\n6 0 obj\n<< /Type /ExtGState /HTO [0 0] >>\nendobj\n\
              7 0 obj\n<< /Type /ExtGState /HTO [1 1] >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n\
              %%EOF\n"
                .to_vec(),
        )
        .expect("the fixture opens")
    }

    #[test]
    fn the_pages_naming_an_object_are_walked_under_the_budget_and_refused_past_it() {
        let document = a_page_reaching_a_graphics_state();
        let objects = [ObjectId::new(6, 0), ObjectId::new(7, 0)];
        let named = pages_naming_within(&document, &objects, MOST_VISITS);
        assert_eq!(
            named,
            Ok(vec![vec![0], Vec::new()]),
            "6 through the form, 7 by nothing"
        );
        // The smallest budget the walk fits in, found from below: one fewer is refused by name.
        let fits = (1..MOST_VISITS)
            .find(|most| pages_naming_within(&document, &objects, *most).is_ok())
            .expect("the walk fits in the budget");
        assert_eq!(pages_naming_within(&document, &objects, fits), named);
        assert_eq!(
            pages_naming_within(&document, &objects, fits - 1),
            Err(PAGES_NOT_WALKED)
        );
    }

    #[test]
    fn a_character_outside_printable_ascii_is_written_as_its_code_point() {
        assert_eq!(escaped("Grün\tdatei.txt"), "Gr<U+00FC>n<U+0009>datei.txt");
    }

    /// An entry stated by reference (ISO 32000-2 §7.3.10) is on the page with what it reaches,
    /// since the page is read without the source (ADR 9607).
    #[test]
    fn a_removed_entry_stated_by_reference_is_stated_as_its_value() {
        let document = Document::open(
            b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog >>\nendobj\n2 0 obj\n<< /Type /Halftone \
              /HalftoneType 1 /HalftoneName 3 0 R >>\nendobj\n3 0 obj\n(Default)\nendobj\n\
              trailer\n<< /Root 1 0 R >>\n%%EOF\n"
                .to_vec(),
        )
        .expect("the fixture opens");
        let stated = GraphicsEntry {
            site: "graphics/no-halftone-name",
            requirement: "graphics/no-halftone-name",
            object: ObjectId::new(2, 0),
            asked: &NOTHING_TRIED,
        };
        let mut out = String::new();
        graphics_entry(&mut out, &document, Target::Two(Level::B), 0, &stated, &[])
            .expect("the entry is stated");
        assert!(
            out.contains("Value in the source: 3 0 R, where 3 0 obj <44656661756C74>\n"),
            "{out}"
        );
    }
}
