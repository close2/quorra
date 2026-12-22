//! The package's part names, namespaces and relationship types, written once for both halves.
//!
//! The namespaces and types are ECMA-388 Annex D's (Tables D–4 and D–6); the part names follow
//! section 9.1's recommendations ("/Documents/1/FixedDocument.fdoc", a job's `PrintTicket` under
//! "/Metadata/", section 9.1.9's [S2.32]).
//!
//! A part name is where a part is; markup that references a part writes [`reference()`]'s
//! relative-path form of it, never the name itself (ADR 4549).

/// ECMA-388 Annex D's `OpenXPS` Document markup namespace.
pub(crate) const NAMESPACE: &str = "http://schemas.openxps.org/oxps/v1.0";
/// The namespace of a resource's `x:Key` (section 14.2).
pub(crate) const KEY_NAMESPACE: &str =
    "http://schemas.openxps.org/oxps/v1.0/resourcedictionary-key";
/// Table D–6's `StartPart` relationship.
pub(crate) const START_PART: &str = "http://schemas.openxps.org/oxps/v1.0/fixedrepresentation";
/// Table D–6's `PrintTicket` relationship.
pub(crate) const PRINT_TICKET: &str = "http://schemas.openxps.org/oxps/v1.0/printticket";
/// Table D–6's Required Resource relationship.
pub(crate) const REQUIRED_RESOURCE: &str = "http://schemas.openxps.org/oxps/v1.0/required-resource";

pub(crate) const CONTENT_TYPES: &str = "/[Content_Types].xml";
pub(crate) const ROOT_RELATIONSHIPS: &str = "/_rels/.rels";
pub(crate) const SEQUENCE: &str = "/FixedDocumentSequence.fdseq";
pub(crate) const SEQUENCE_RELATIONSHIPS: &str = "/_rels/FixedDocumentSequence.fdseq.rels";
pub(crate) const TICKET: &str = "/Metadata/Job_PT.xml";
pub(crate) const DOCUMENT: &str = "/Documents/1/FixedDocument.fdoc";
pub(crate) const DOCUMENT_RELATIONSHIPS: &str = "Documents/1/_rels/FixedDocument.fdoc.rels";
/// The one empty `PrintTicket` the fixed document and every page that states no setting share
/// (section 17.1 \[S10.4], section 17.1.1 \[S10.6]; ADR 4806): four segments under
/// `/Documents/1/Metadata/`, section 9.1.11's \[S2.32] name for a ticket associated with a
/// particular fixed document or page.
pub(crate) const EMPTY_TICKET: &str = "/Documents/1/Metadata/Empty_PT.xml";

/// Whether the ticket in the part `name` states a setting: every ticket this writer makes does but
/// the one empty one its parts share. A caller that copies the package's pages one by one asks it
/// for each page's ticket, since the empty one is the same as none there (ADR 9670).
#[must_use]
pub fn ticket_states_a_setting(name: &str) -> bool {
    name != EMPTY_TICKET
}

/// Section 10.3's page unit is 1/96 inch, and a point is 1/72 inch.
pub(crate) const UNITS_PER_POINT: f64 = 96.0 / 72.0;

/// The part name of page `number`, counted from one.
pub(crate) fn page(number: usize) -> String {
    format!("/Documents/1/Pages/{number}.fpage")
}

/// The part name of page `number`'s own `PrintTicket`: four segments under
/// `/Documents/n/Metadata/`, the name section 9.1.11's \[S2.32] gives a `PrintTicket` part
/// associated with a particular fixed page.
pub(crate) fn page_ticket(number: usize) -> String {
    format!("/Documents/1/Metadata/Page{number}_PT.xml")
}

/// The ZIP item name of page `number`'s relationships part (OPC: `_rels/` beside the part).
pub(crate) fn page_relationships(number: usize) -> String {
    format!("Documents/1/Pages/_rels/{number}.fpage.rels")
}

/// The ZIP item name of the job's image `index`.
pub(crate) fn image(index: usize) -> String {
    format!("{RESOURCES}Images/{index}.png")
}

/// The ending of every JPEG part's name: the extension section 9.1.5.1 recommends [S2.6], spelt
/// exactly as the writer spells it, since the reader reads only the names the writer makes.
pub(crate) const JPEG_ENDING: &str = ".jpg";

/// The ZIP item name of the job's image `index` where it is a passed-through JPEG.
pub(crate) fn jpeg_image(index: usize) -> String {
    format!("{RESOURCES}Images/{index}{JPEG_ENDING}")
}

/// Table D–4's content type of an obfuscated font part (section 9.1.7.3 step 3).
pub(crate) const OBFUSCATED_FONT: &str = "application/vnd.ms-package.obfuscated-opentype";

/// The extension section 9.1.7.3 step 2 recommends for an obfuscated font, by which the content
/// types part gives every font part [`OBFUSCATED_FONT`].
pub(crate) const FONT_EXTENSION: &str = "odttf";

/// Where the job's resources are named, without the leading `/`: section 9.1.11's "A resource
/// that is specific to a particular document SHOULD have a part name that begins with the three
/// segments `/Documents/n/Resources/`" \[S2.27], and a job is one fixed document, so each of its
/// fonts and images is that document's (ADR 4811).
const RESOURCES: &str = "Documents/1/Resources/";

/// The part name of a font whose last segment is `segment` (`font::part_segment`).
pub(crate) fn font(segment: &str) -> String {
    format!("/{RESOURCES}Fonts/{segment}")
}

/// The reference markup in the part `from` writes for the part `to`, both part names: a
/// relative-path reference (RFC 3986 section 4.2), which OPC resolves against `from`.
///
/// ECMA-388 sections 9.1.2 to 9.1.4 require `DocumentReference`, `PageContent`, `Glyphs` and
/// `ImageBrush` to reference their parts by relative URI (\[M2.80] to \[M2.82]). Windows'
/// `OpenXPS` object model reads that as a relative-path reference and refuses a package whose
/// markup names a part by its absolute path (`XPS_E_ABSOLUTE_REFERENCE`); a relative path meets
/// the clause on either reading, and it is the form every one of the standard's own examples
/// writes.
pub(crate) fn reference(from: &str, to: &str) -> String {
    let mut from_directories: Vec<&str> = from.split('/').skip(1).collect();
    from_directories.pop();
    let to_segments: Vec<&str> = to.split('/').skip(1).collect();
    let (to_file, to_directories) = to_segments.split_last().unwrap_or((&"", &[]));
    let shared = from_directories
        .iter()
        .zip(to_directories)
        .take_while(|(a, b)| a == b)
        .count();
    let mut out = "../".repeat(from_directories.len().saturating_sub(shared));
    for directory in to_directories.iter().skip(shared) {
        out.push_str(directory);
        out.push('/');
    }
    out.push_str(to_file);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each reference the writer makes, from the part that holds it.
    #[test]
    fn a_reference_is_the_relative_path_from_its_part() {
        assert_eq!(
            reference(SEQUENCE, DOCUMENT),
            "Documents/1/FixedDocument.fdoc"
        );
        assert_eq!(reference(DOCUMENT, &page(3)), "Pages/3.fpage");
        assert_eq!(
            reference(&page(3), &font("a.odttf")),
            "../Resources/Fonts/a.odttf"
        );
        assert_eq!(
            reference(&page(1), &format!("/{}", image(0))),
            "../Resources/Images/0.png"
        );
        assert_eq!(
            reference(&page(1), "/Resources/Fonts/a.odttf"),
            "../../../Resources/Fonts/a.odttf"
        );
        assert_eq!(
            reference("/Documents/1/a.x", "/Documents/2/b.y"),
            "../2/b.y"
        );
    }
}
