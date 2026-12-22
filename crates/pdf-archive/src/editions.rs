//! Where a clause of ISO 32000-2 is in ISO 32000-1:2008, for the rows that bind a PDF/A-2 target.
//!
//! # Two base standards, one convention, and a sweep that used to be prose
//!
//! Every `§` in this crate is an ISO 32000-2 number — `doc/habits.md`'s convention, and what lets
//! `cargo test -p conformance` check each one against `doc/md/`. PDF/A-4 adheres to that edition
//! and PDF/A-2 to ISO 32000-1:2008 (ISO 19005-2 section 5.1), so a reader checking a part 2
//! verdict against the edition the file actually adheres to resolves each number *there*. Most
//! resolve to the same subclause under the same title. **The ones that do not resolve to a
//! different real subclause rather than failing to resolve**, which is worse than a dangling
//! pointer: ISO 32000-2 removed *Font subsets* as a subclause of its own, so everything after
//! ISO 32000-1's 9.6.4 moved up one, and §9.6.4 names Type 3 fonts in one edition and font subsets
//! in the other. Eight such numbers were found by hand (ADR 0986 section 4), and a module comment
//! saying that the rest of its file's citations were checked and agree is a claim about a sweep
//! nobody can re-run.
//!
//! This module is that sweep made a table and a test. [`SHIFTS`] records every cited number whose
//! counterpart in ISO 32000-1:2008 is not the same number under the same title, and
//! `tests::every_citation_resolves_in_the_edition_a_part_two_file_adheres_to` holds it against
//! **every** `§` in this crate's sources, both ways: a citation not in the table has to resolve in
//! the 2008 edition to a heading of the same title, and an entry in the table has to still be
//! needed. So the sentence *every citation in this crate resolves in the edition it names* is a
//! test rather than a claim, and it fails by name — with both editions' titles printed — when a
//! round cites a number that shifted without saying so, or when an entry here goes stale.
//!
//! # What the table does not do
//!
//! It does not rename a single citation. Each `§` in this crate is correct as an ISO 32000-2
//! number, and repeating the 2008 number at every site would be many copies of one fact. The
//! per-file tables in `crate::table::fonts`, `crate::table::graphics` and `crate::survey` stay
//! where a reader meets the numbers; this is the one place that holds all of them and the only
//! place a test reads.
//!
//! The numbers are stored without their `§`, because a section sign here would be one more
//! citation for the conformance gate to count and it would count it correctly for nothing.

/// Where one ISO 32000-2 subclause is in ISO 32000-1:2008.
///
/// Four shapes, and the difference between them is what a test can check: a number that moved
/// has to exist at its new place, a title that changed has to differ, and a subject with no
/// counterpart has to be absent — or present under another subject, which is the trap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Earlier {
    /// The same subject at another number, under the same title.
    Numbered(&'static str),
    /// The same subject at another number, under a title the 2008 edition words differently.
    NumberedAndRetitled(&'static str),
    /// No counterpart in the 2008 edition.
    ///
    /// Where the *number* exists there, it names something else, and [`Shift::subject`] says
    /// what — that is the dangerous case, because the citation resolves.
    Absent,
}

/// One cited number whose counterpart in the earlier edition is not the same number and title.
#[derive(Debug, Clone, Copy)]
pub struct Shift {
    /// The ISO 32000-2 number, as this crate cites it, without its `§`.
    pub clause: &'static str,
    /// Where it is in ISO 32000-1:2008.
    pub earlier: Earlier,
    /// What the subclause is about, and what the 2008 number names instead where it names
    /// anything.
    pub subject: &'static str,
}

/// Every cited number that does not resolve, in ISO 32000-1:2008, to the same number under the
/// same title.
///
/// In ISO 32000-2's order. The test below is what keeps this complete in one direction and
/// current in the other; a round adding a citation of a number that shifted adds a row here or
/// fails the build by name.
pub static SHIFTS: &[Shift] = &[
    Shift {
        clause: "7.2.3",
        earlier: Earlier::Numbered("7.2.2"),
        subject: "the character set; ISO 32000-1's own 7.2.3 is *Comments*",
    },
    Shift {
        clause: "7.7.2",
        earlier: Earlier::NumberedAndRetitled("7.7.2"),
        subject: "the document catalog dictionary, which ISO 32000-1:2008 states at the same                   number under the title *Document Catalog*; the number resolves and the title                   does not, which is the shape a reader checking a citation notices last",
    },
    Shift {
        clause: "9.6.2.2",
        earlier: Earlier::NumberedAndRetitled("9.6.2.2"),
        subject: "the standard fourteen fonts, which ISO 32000-1:2008 states at the same number \
                  under the title *Standard Type 1 Fonts (Standard 14 Fonts)*; ISO 32000-2 \
                  retitles it and limits it to PDF 1.0 to 1.7",
    },
    Shift {
        clause: "9.6.4",
        earlier: Earlier::Numbered("9.6.5"),
        subject: "Type 3 fonts; ISO 32000-1's own 9.6.4 is *Font subsets*, the subclause \
                  ISO 32000-2 removed, which is why everything after it moved up one",
    },
    Shift {
        clause: "9.6.5",
        earlier: Earlier::Numbered("9.6.6"),
        subject: "character encoding; ISO 32000-1's own 9.6.5 is *Type 3 fonts*",
    },
    Shift {
        clause: "9.6.5.1",
        earlier: Earlier::Numbered("9.6.6.1"),
        subject: "the general subclause of character encoding; ISO 32000-1 has no 9.6.5.1",
    },
    Shift {
        clause: "9.6.5.2",
        earlier: Earlier::Numbered("9.6.6.2"),
        subject: "encodings for Type 1 fonts; ISO 32000-1 has no 9.6.5.2",
    },
    Shift {
        clause: "9.6.5.3",
        earlier: Earlier::Numbered("9.6.6.3"),
        subject: "encodings for Type 3 fonts; ISO 32000-1 has no 9.6.5.3",
    },
    Shift {
        clause: "9.6.5.4",
        earlier: Earlier::Numbered("9.6.6.4"),
        subject: "encodings for TrueType fonts; ISO 32000-1 has no 9.6.5.4",
    },
    Shift {
        clause: "9.9.1",
        earlier: Earlier::NumberedAndRetitled("9.9"),
        subject: "the general subclause of embedded font programs, which ISO 32000-1 states \
                  unnumbered under 9.9 itself, *Embedded font programs*",
    },
    Shift {
        clause: "10.5",
        earlier: Earlier::Numbered("10.4"),
        subject: "transfer functions; ISO 32000-1's own 10.5 is *Halftones*",
    },
    Shift {
        clause: "10.6.5",
        earlier: Earlier::Numbered("10.5.5"),
        subject: "halftone dictionaries; ISO 32000-1's own 10.6.5 is *Automatic stroke \
                  adjustment*",
    },
    Shift {
        clause: "10.6.5.6",
        earlier: Earlier::Numbered("10.5.5.6"),
        subject: "type 5 halftones, whose table is 134 there and 132 here; ISO 32000-1 has no \
                  10.6.5.6",
    },
    Shift {
        clause: "11.6.5.1",
        earlier: Earlier::Numbered("11.6.5.2"),
        subject: "soft-mask dictionaries, whose G entry names the transparency group the survey \
                  walks; ISO 32000-1's own 11.6.5.1 is *General*, the subclause ISO 32000-2 folded \
                  into 11.6.5",
    },
    Shift {
        clause: "12.6.4.17",
        earlier: Earlier::NumberedAndRetitled("12.6.4.16"),
        subject: "ECMAScript actions, which ISO 32000-1 calls *JavaScript actions*; its own \
                  12.6.4.17 does not exist",
    },
    Shift {
        clause: "12.7.3",
        earlier: Earlier::Numbered("12.7.2"),
        subject: "the interactive form dictionary, which ISO 32000-1 states one number earlier; \
                  its own 12.7.3 is *Field Dictionaries*, so the citation resolves there and \
                  names something else",
    },
    Shift {
        clause: "12.7.4.1",
        earlier: Earlier::Numbered("12.7.3.1"),
        subject: "field dictionaries' *General*, which ISO 32000-1 states one number earlier; its \
                  own 12.7.4.1 is the *General* of *Field Types*, so the citation resolves there \
                  under the same title and names something else",
    },
    Shift {
        clause: "12.7.5.2.3",
        earlier: Earlier::Numbered("12.7.4.2.3"),
        subject: "check boxes; ISO 32000-1 has no 12.7.5.2.3",
    },
    Shift {
        clause: "12.7.5.5",
        earlier: Earlier::Numbered("12.7.4.5"),
        subject: "signature fields, which ISO 32000-1 states one number earlier; it has no \
                  12.7.5.5",
    },
    Shift {
        clause: "12.7.7",
        earlier: Earlier::Numbered("12.7.6"),
        subject: "named pages, which ISO 32000-1 states one number earlier; its own 12.7.7 is \
                  *Forms Data Format*, so the citation resolves there and names something else",
    },
    Shift {
        clause: "12.10",
        earlier: Earlier::Absent,
        subject: "geospatial features, which ISO 32000-1 does not describe; its own 12.10 is \
                  *Document requirements*, the subject ISO 32000-2 numbers 12.11, and the one \
                  citation of it serves a PDF/A-4 subclause",
    },
    Shift {
        clause: "12.8.3.4",
        earlier: Earlier::Absent,
        subject: "CAdES signatures, which are PDF 2.0's; ISO 32000-1 has no 12.8.3.4, and the \
                  rows that cite it bind PDF/A-4 alone",
    },
    Shift {
        clause: "12.8.3.3.1",
        earlier: Earlier::NumberedAndRetitled("12.8.3.3.1"),
        subject: "the general rules of a CMS signature, at the same number under the title \
                  *PKCS#7 Signatures as used in ISO 32000, General*; both editions have the \
                  hexadecimal string of a byte range signature fit its gap precisely",
    },
    Shift {
        clause: "12.8.3.3.2",
        earlier: Earlier::NumberedAndRetitled("12.8.3.3.2"),
        subject: "the revocation information of a CMS signature, at the same number under the \
                  title *Revocation Information*; both editions define the same attribute and \
                  print its identifier",
    },
    Shift {
        clause: "12.8.5",
        earlier: Earlier::Absent,
        subject: "the document timestamp dictionary, which is PDF 2.0's; ISO 32000-1's own \
                  12.8.5 is *Legal content attestations*, and the rows that cite it bind \
                  PDF/A-4 alone",
    },
    Shift {
        clause: "12.8.5.2",
        earlier: Earlier::Absent,
        subject: "the initial document timestamp dictionary, which is PDF 2.0's; ISO 32000-1 has \
                  no 12.8.5.2, and the PDF/A-4 row that reads it is the one that cites it",
    },
    Shift {
        clause: "12.8.5.3",
        earlier: Earlier::Absent,
        subject: "subsequent document timestamp dictionaries, which are PDF 2.0's; ISO 32000-1 \
                  has no 12.8.5.3, and the PDF/A-4 row that cites it is 12.8.5.2's",
    },
    Shift {
        clause: "14.7.4",
        earlier: Earlier::Absent,
        subject: "namespaces, which are PDF 2.0's; ISO 32000-1's own 14.7.4 is *Structure \
                  Content*, and the names row reads a namespace's role map at PDF/A-4 alone",
    },
    Shift {
        clause: "14.7.4.2",
        earlier: Earlier::Absent,
        subject: "the namespace dictionary, which is PDF 2.0's; ISO 32000-1's own 14.7.4.2 is \
                  *Marked-Content Sequences as Content Items*, which 14.7.5.2 became",
    },
    Shift {
        clause: "14.7.5.1.1",
        earlier: Earlier::NumberedAndRetitled("14.7.4.1"),
        subject: "content items, which ISO 32000-1 states in its structure content's *General* \
                  rather than under a heading of their own",
    },
    Shift {
        clause: "14.7.5.2",
        earlier: Earlier::Numbered("14.7.4.2"),
        subject: "marked-content sequences as content items; ISO 32000-1's own 14.7.5.2 is \
                  *Attribute Classes*",
    },
    Shift {
        clause: "14.7.5.3",
        earlier: Earlier::Numbered("14.7.4.3"),
        subject: "PDF objects as content items; ISO 32000-1's own 14.7.5.3 is *Attribute Revision \
                  Numbers*",
    },
    Shift {
        clause: "14.7.5.4",
        earlier: Earlier::Numbered("14.7.4.4"),
        subject: "finding structure elements from content items; ISO 32000-1's own 14.7.5.4 \
                  is *User properties*",
    },
    Shift {
        clause: "14.13.1",
        earlier: Earlier::Absent,
        subject: "associated files, which are PDF 2.0's; ISO 32000-1 has no clause 14.13, and \
                  the rows that cite it bind PDF/A-4 alone",
    },
    Shift {
        clause: "14.13.2",
        earlier: Earlier::Absent,
        subject: "embedded associated files, which are PDF 2.0's; ISO 32000-1 has no clause \
                  14.13, and the rows that cite it bind PDF/A-4 alone",
    },
    Shift {
        clause: "14.13.5",
        earlier: Earlier::Absent,
        subject: "associated files linked to graphics objects, which are PDF 2.0's; ISO 32000-1 \
                  has no clause 14.13, and the rows that cite it bind PDF/A-4 alone",
    },
    Shift {
        clause: "14.13.7",
        earlier: Earlier::Absent,
        subject: "associated files linked to XObjects, which are PDF 2.0's; ISO 32000-1 has no \
                  clause 14.13, and the rows that cite it bind PDF/A-4 alone",
    },
    Shift {
        clause: "14.8.6.1",
        earlier: Earlier::Absent,
        subject: "the standard structure namespaces, which are PDF 2.0's; ISO 32000-1 has one \
                  vocabulary and no namespaces, and the citation serves the part 2 role map row \
                  only to say that ISO 32000-1's own types are the default namespace's (ADR 1990)",
    },
    Shift {
        clause: "Q.2",
        earlier: Earlier::Absent,
        subject: "the page-content step of Annex Q's transparency method; ISO 32000-1 has no \
                  Annex Q, which is why ISO 19005-2 states the method in an Annex A of its own \
                  (ADR 0972)",
    },
];

/// Where a cited ISO 32000-2 number is in ISO 32000-1:2008, if it is not simply there under the
/// same number and title.
#[must_use]
pub fn shift_of(clause: &str) -> Option<&'static Shift> {
    SHIFTS.iter().find(|shift| shift.clause == clause)
}

/// One row of the requirement table whose clauses were read in both editions.
#[derive(Debug, Clone, Copy)]
pub struct Reading {
    /// The row's [`crate::Requirement::id`].
    pub row: &'static str,
    /// What the reading found: that the row is written against ISO 32000-1:2008, or that the
    /// difference between the editions reaches no verdict it gives, and why.
    pub finding: &'static str,
}

/// The finding of a row whose cited clauses differ between the editions only in how a dictionary
/// is written: ISO 32000-1:2008, 7.3.7 treats a null value as an absent entry in the same words,
/// and what ISO 32000-2 adds to 7.3.7 and 7.3.10 (direct keys, a stream by reference) no
/// key-presence verdict reaches.
const SYNTAX_ONLY: &str = "differs only in 7.3.7 and 7.3.10's dictionary syntax; ISO 32000-1:2008, 7.3.7 \
     makes a null value an absent entry in the same words, which is all a key-presence verdict asks";

/// The finding of a row whose verdict ISO 19005-2 states in its own words, the base standard's
/// clause supplying only the objects the sentence is about, which both editions define alike.
const PART_TWO_STATES_IT: &str = "ISO 19005-2 states the verdict in its own words; the cited clause \
     supplies the objects it is about, which ISO 32000-1:2008 defines alike, and its differences \
     are PDF 2.0 additions or a reader's duties no row judges";

/// The part 2 rows somebody has read in ISO 32000-1:2008 as well as in ISO 32000-2.
///
/// The other half of [`SHIFTS`]: that table says where a cited number is in the earlier edition,
/// and this one says which rows have been *judged* there. `python3 tools/pdfa-editions.py`
/// subtracts it from the rows whose cited clauses differ between the editions, and prints what
/// is left; `--count` is the number. A row is added here when it has been read in both, never to
/// shorten that list.
pub static READ_IN_BOTH: &[Reading] = &[
    Reading {
        row: "logical-structure/role-map-terminates-at-a-standard-type",
        finding: "its doc comment reads the standard structure types of ISO 32000-1:2008 for part 2",
    },
    Reading {
        row: "file-structure/file-identifier",
        finding: "its doc comment reads ISO 32000-1:2008's Annex F for the first-page trailer",
    },
    Reading {
        row: "file-structure/cross-reference-keyword-line-endings",
        finding: "its doc comment reads the character set at ISO 32000-1:2008, 7.2.2",
    },
    Reading {
        row: "file-structure/document-signature-states-no-digest",
        finding: "its doc comment reads ISO 32000-1:2008's Table 253 for part 2",
    },
    Reading {
        row: "file-structure/hexadecimal-string-digits",
        finding: "its doc comment finds ISO 32000-1:2008, 7.3.4.3 in the same terms",
    },
    Reading {
        row: "file-structure/inline-image-filters",
        finding: "its doc comment reads ISO 32000-1:2008's Table 6 of standard filters",
    },
    Reading {
        row: "implementation-limits/name-lengths",
        finding: "its doc comment reads ISO 32000-1:2008's Annex C limit",
    },
    Reading {
        row: "fonts/simple-font-states-its-widths",
        finding: "its doc comment reads ISO 32000-1:2008's Table 111 for part 2, where the editions differ",
    },
    Reading {
        row: "fonts/truetype-codes-reach-glyphs-by-the-standard-route",
        finding: "its doc comment reads the TrueType encoding procedure part 2 cites from ISO 32000-1:2008",
    },
    Reading {
        row: "graphics/only-operators-the-base-standard-defines",
        finding: "each part is held to its own base standard's operator summary",
    },
    Reading {
        row: "graphics/jpeg2000-one-best-colour-space-specification",
        finding: "its doc comment reads ISO 32000-1:2008, 8.6.5.5, which part 2 names",
    },
    Reading {
        row: "annotations/subtype-defined-in-iso-32000-1",
        finding: "the subtypes are ISO 32000-1:2008's, less those ISO 32000-2 added",
    },
    Reading {
        row: "annotations/normal-appearance-shape",
        finding: "its doc comment reads ISO 32000-1:2008, 12.7.4.2.3 for part 2",
    },
    Reading {
        row: "signatures/digest-covers-the-whole-file",
        finding: "its doc comment reads ISO 32000-1:2008, 12.8.1 for part 2",
    },
    Reading {
        row: "logical-structure/catalog-language-identifier",
        finding: "written against ISO 32000-1:2008, 14.9.2.2: an RFC 3066 tag, where ISO 32000-2 narrows it to BCP 47",
    },
    Reading {
        row: "logical-structure/element-and-property-list-language-identifiers",
        finding: "written against ISO 32000-1:2008, 14.9.2.2, as the catalog row",
    },
    Reading {
        row: "file-structure/page-tree-node-kids-is-an-array",
        finding: "ISO 32000-1:2008's Table 29 states the row this judges in the same terms; what ISO 32000-2 adds to 7.7.3.2 — the writer's Count sentence, and that no node is referenced twice — is judged by no part 2 row",
    },
    Reading {
        row: "file-structure/page-tree-root-states-no-parent",
        finding: "ISO 32000-1:2008's Table 29 states the row this judges in the same terms; what ISO 32000-2 adds to 7.7.3.2 — the writer's Count sentence, and that no node is referenced twice — is judged by no part 2 row",
    },
    Reading {
        row: "file-structure/page-tree-kids-name-dictionaries",
        finding: "ISO 32000-1:2008's Table 29 states the row this judges in the same terms; what ISO 32000-2 adds to 7.7.3.2 — the writer's Count sentence, and that no node is referenced twice — is judged by no part 2 row",
    },
    Reading {
        row: "file-structure/page-tree-node-count-is-an-integer",
        finding: "ISO 32000-1:2008's Table 29 states the row this judges in the same terms; what ISO 32000-2 adds to 7.7.3.2 — the writer's Count sentence, and that no node is referenced twice — is judged by no part 2 row",
    },
    Reading {
        row: "file-structure/page-tree-node-count-counts-its-leaves",
        finding: "ISO 32000-1:2008's Table 29 states the row this judges in the same terms; what ISO 32000-2 adds to 7.7.3.2 — the writer's Count sentence, and that no node is referenced twice — is judged by no part 2 row",
    },
    Reading {
        row: "file-structure/page-object-states-type-page",
        finding: "ISO 32000-1:2008's Table 30 states the Type row in the same terms, Page for a page object; the Template value and the named pages sentence keeping such a page out of the tree, 12.7.6 there, are in both editions",
    },
    Reading {
        row: "file-structure/page-tree-holds-a-page-it-counts",
        finding: "ISO 32000-1:2008's Table 29 states the row this judges in the same terms; what ISO 32000-2 adds to 7.7.3.2 — the writer's Count sentence, and that no node is referenced twice — is judged by no part 2 row",
    },
    Reading {
        row: "graphics/graphics-state-blend-modes-are-defined",
        finding: "ISO 32000-1:2008, 11.3.5 lists the same seventeen modes, Compatible among them, and 8.4.5 admits the array form part 2 judges, which ISO 32000-2 only deprecates",
    },
    Reading {
        row: "graphics/device-gray-needs-a-default-or-an-output-intent",
        finding: "8.9.7's differences are the inline image's Length and size; the abbreviated colour space names the survey reads are Table 94's in ISO 32000-1:2008",
    },
    Reading {
        row: "annotations/appearance-dictionary-present",
        finding: "the exempt subtypes and the degenerate Rect are ISO 19005-2 section 6.3.3's own; ISO 32000-2 12.5.2's two cases, absent from ISO 32000-1:2008, are not what the row reads",
    },
    Reading {
        row: "annotations/appearance-dictionary-holds-only-normal",
        finding: SYNTAX_ONLY,
    },
    Reading {
        row: "graphics/spot-colourants-appear-in-the-colorants-dictionary",
        finding: "ISO 32000-1:2008 reserves Cyan, Magenta, Yellow and Black only within NChannel's restrictions, but its 10.5.5.6 names them DeviceCMYK's primary components and others the spot colorants, and states NChannel's exclusion rule and None in the same terms",
    },
    Reading {
        row: "fonts/to-unicode-present",
        finding: "ISO 32000-1:2008, 9.10.3 puts ToUnicode on the Type 0 dictionary as ISO 32000-2 does; the one-byte sentence and 9.6.3's BaseFont naming reach no exemption",
    },
    Reading {
        row: "fonts/to-unicode-values-are-usable",
        finding: "ISO 32000-2's one-byte sentence for simple fonts is a writer's rule on code length; the values the row judges are read alike",
    },
    Reading {
        row: "implementation-limits/indirect-object-count",
        finding: "ISO 19005-2 section 6.1.13 states the limit; ISO 32000-1:2008 defines the counted objects alike, and what ISO 32000-2 adds — a box clipped to the media box, a real where an integer is expected — is a reader's rule or another row's",
    },
    Reading {
        row: "implementation-limits/devicen-colourants",
        finding: "ISO 19005-2 section 6.1.13 states the limit; ISO 32000-1:2008 defines the counted objects alike, and what ISO 32000-2 adds — a box clipped to the media box, a real where an integer is expected — is a reader's rule or another row's",
    },
    Reading {
        row: "implementation-limits/page-boundary-sizes",
        finding: "ISO 19005-2 section 6.1.13 states the limit; ISO 32000-1:2008 defines the counted objects alike, and what ISO 32000-2 adds — a box clipped to the media box, a real where an integer is expected — is a reader's rule or another row's",
    },
    Reading {
        row: "implementation-limits/character-identifiers",
        finding: "ISO 19005-2 section 6.1.13 states the limit; ISO 32000-1:2008 defines the counted objects alike, and what ISO 32000-2 adds — a box clipped to the media box, a real where an integer is expected — is a reader's rule or another row's",
    },
    Reading {
        row: "implementation-limits/integer-values",
        finding: "ISO 19005-2 section 6.1.13 states the limit; ISO 32000-1:2008 defines the counted objects alike, and what ISO 32000-2 adds — a box clipped to the media box, a real where an integer is expected — is a reader's rule or another row's",
    },
    Reading {
        row: "implementation-limits/real-values",
        finding: "ISO 19005-2 section 6.1.13 states the limit; ISO 32000-1:2008 defines the counted objects alike, and what ISO 32000-2 adds — a box clipped to the media box, a real where an integer is expected — is a reader's rule or another row's",
    },
    Reading {
        row: "graphics/content-streams-have-an-explicit-resources-dictionary",
        finding: "ISO 32000-1:2008, 7.8.3 asks for Resources in a Type 3 glyph stream's own dictionary where ISO 32000-2 asks it of the font dictionary; TechNote 0010 A003 resolves for parts 2 and 3 that the font dictionary is the one, which is the row's reading",
    },
    Reading {
        row: "graphics/named-resources-are-defined",
        finding: "7.8.3 differs only in where a Type 3 font states its Resources, which TechNote 0010 A003 settles for parts 2 and 3 as the font dictionary",
    },
    Reading {
        row: "fonts/font-programs-embedded",
        finding: "ISO 32000-1:2008, 9.6.5 makes a Type 3 font's glyphs content streams in the font dictionary, as ISO 32000-2 9.6.4 does; 9.9 and 9.8.1 differ in writers' table lists no verdict reads",
    },
    Reading {
        row: "fonts/font-programs-filed-by-their-format",
        finding: "ISO 32000-1:2008's Table 126 admits the same keys and FontFile3 names under the same dictionaries; its FontFile2 row names the TrueType Reference Manual where ISO 32000-2's Table 124 lists six tables, and the Manual requires all six",
    },
    Reading {
        row: "fonts/embedded-programs-define-every-glyph-shown",
        finding: "both editions put a failed selection at .notdef or CID 0, which is the failure the row reports; ISO 32000-2 adds only that a code past a CIDToGIDMap does the same",
    },
    Reading {
        row: "fonts/no-notdef-glyph-shown",
        finding: "both editions substitute .notdef for a name the program lacks and CID 0 for an unmapped code",
    },
    Reading {
        row: "fonts/non-symbolic-truetype-program-maps-every-code",
        finding: "ISO 32000-1:2008, 9.6.6.4 reads a TrueType font's codes as ISO 32000-2 9.6.5.4 does; the one difference is a pointer to Annex D's notes",
    },
    Reading {
        row: "fonts/non-symbolic-truetype-uses-a-standard-encoding",
        finding: "ISO 32000-1:2008, 9.6.6.4 reads a TrueType font's codes as ISO 32000-2 9.6.5.4 does; the one difference is a pointer to Annex D's notes",
    },
    Reading {
        row: "fonts/non-symbolic-truetype-differences-are-listed-names",
        finding: "ISO 32000-1:2008, 9.6.6.4 reads a TrueType font's codes as ISO 32000-2 9.6.5.4 does; the one difference is a pointer to Annex D's notes",
    },
    Reading {
        row: "fonts/non-symbolic-truetype-differences-need-the-unicode-cmap",
        finding: "ISO 32000-1:2008, 9.6.6.4 reads a TrueType font's codes as ISO 32000-2 9.6.5.4 does; the one difference is a pointer to Annex D's notes",
    },
    Reading {
        row: "fonts/symbolic-truetype-states-no-encoding",
        finding: "ISO 32000-1:2008, 9.6.6.4 reads a TrueType font's codes as ISO 32000-2 9.6.5.4 does; the one difference is a pointer to Annex D's notes",
    },
    Reading {
        row: "fonts/symbolic-truetype-program-has-a-usable-cmap",
        finding: "ISO 32000-1:2008, 9.6.6.4 reads a TrueType font's codes as ISO 32000-2 9.6.5.4 does; the one difference is a pointer to Annex D's notes",
    },
    Reading {
        row: "fonts/actual-text-covers-private-use-characters",
        finding: "14.9.4, 14.7.2 and 14.6.1 differ in ActualText's prose, namespaces and tag registration; where the row looks for ActualText is the same in both",
    },
    Reading {
        row: "fonts/cidset-lists-every-cid-in-the-program",
        finding: "9.8.3.1's Lang tag and 9.7.4.2's CFF filing are not what the row reads; a CIDFont's CID 0 is required in both",
    },
    Reading {
        row: "fonts/charset-lists-every-glyph-in-the-program",
        finding: "9.8.1 differs in the sign of ItalicAngle and the word for units; CharSet is read alike",
    },
    Reading {
        row: "fonts/widths-agree-with-the-program",
        finding: "ISO 32000-1:2008 lets a standard 14 font omit Widths, and part 2 embeds every font; where Widths is stated it is read alike",
    },
    Reading {
        row: "fonts/cid-system-info-agrees-with-the-cmap",
        finding: PART_TWO_STATES_IT,
    },
    Reading {
        row: "fonts/cmap-embedded-or-predefined",
        finding: "ISO 32000-1:2008's Table 118 names the same predefined CMaps; the differences are the character collections a reader supports",
    },
    Reading {
        row: "fonts/cmap-uses-only-predefined-cmaps",
        finding: "ISO 32000-1:2008's Table 118 names the same predefined CMaps; the differences are the character collections a reader supports",
    },
    Reading {
        row: "fonts/cid-to-gid-map-present",
        finding: PART_TWO_STATES_IT,
    },
    Reading {
        row: "graphics/second-transfer-function-is-default",
        finding: "8.4.5 differs in the blend-mode array's deprecation and the overprint sentences; TR, TR2 and HT are Table 58's in ISO 32000-1:2008 alike, and its 10.5 halftones are ISO 32000-2's 10.6",
    },
    Reading {
        row: "graphics/halftone-transfer-function-only-where-required",
        finding: "8.4.5 differs in the blend-mode array's deprecation and the overprint sentences; TR, TR2 and HT are Table 58's in ISO 32000-1:2008 alike, and its 10.5 halftones are ISO 32000-2's 10.6",
    },
    Reading {
        row: "graphics/halftone-type-is-one-or-five",
        finding: "8.4.5 differs in the blend-mode array's deprecation and the overprint sentences; TR, TR2 and HT are Table 58's in ISO 32000-1:2008 alike, and its 10.5 halftones are ISO 32000-2's 10.6",
    },
    Reading {
        row: "graphics/no-halftone-name",
        finding: "8.4.5 differs in the blend-mode array's deprecation and the overprint sentences; TR, TR2 and HT are Table 58's in ISO 32000-1:2008 alike, and its 10.5 halftones are ISO 32000-2's 10.6",
    },
    Reading {
        row: "graphics/no-transfer-function-in-a-graphics-state",
        finding: "8.4.5 differs in the blend-mode array's deprecation and the overprint sentences; TR, TR2 and HT are Table 58's in ISO 32000-1:2008 alike, and its 10.5 halftones are ISO 32000-2's 10.6",
    },
    Reading {
        row: "graphics/destination-profile-states-a-correct-profile-id",
        finding: "the edition a profile is judged by is the ICC texts' key, not 8.6.5.5's: ISO 32000-1:2008 ties a profile to the PDF version, a reader's rule, and Issue #839 strikes ISO 32000-2's header sentence (ADR 0964)",
    },
    Reading {
        row: "graphics/icc-profiles-carry-the-tags-a-permitted-edition-requires",
        finding: "ISO 19005-2 section 6.2.4.2 names the four ICC texts; the version a profile states does not enter the row, so 8.6.5.5's difference reaches it in neither edition",
    },
    Reading {
        row: "graphics/pdfa-output-intent-states-a-destination-profile",
        finding: "ISO 32000-1:2008's Table 365 states DestOutputProfile as ISO 32000-2 does; 14.11.5's differences are PDF 2.0's page-level intents, mixing hints, spectral data and profile references, and the GTS_PDFA1 key is part 2's",
    },
    Reading {
        row: "graphics/destination-profile-carries-the-tags-its-class-requires",
        finding: "ISO 32000-1:2008's Table 365 states DestOutputProfile as ISO 32000-2 does; 14.11.5's differences are PDF 2.0's page-level intents, mixing hints, spectral data and profile references, and the GTS_PDFA1 key is part 2's",
    },
    Reading {
        row: "graphics/destination-profile-class-and-colour-space",
        finding: "ISO 32000-1:2008's Table 365 states DestOutputProfile as ISO 32000-2 does; 14.11.5's differences are PDF 2.0's page-level intents, mixing hints, spectral data and profile references, and the GTS_PDFA1 key is part 2's",
    },
    Reading {
        row: "graphics/one-destination-profile-per-output-intents-array",
        finding: "ISO 32000-1:2008's Table 365 states DestOutputProfile as ISO 32000-2 does; 14.11.5's differences are PDF 2.0's page-level intents, mixing hints, spectral data and profile references, and the GTS_PDFA1 key is part 2's",
    },
    Reading {
        row: "graphics/no-destination-profile-reference-in-a-pdfx-output-intent",
        finding: SYNTAX_ONLY,
    },
    Reading {
        row: "graphics/no-image-alternates-or-opi",
        finding: SYNTAX_ONLY,
    },
    Reading {
        row: "graphics/image-interpolation-is-off",
        finding: SYNTAX_ONLY,
    },
    Reading {
        row: "graphics/inline-image-interpolation-is-off",
        finding: SYNTAX_ONLY,
    },
    Reading {
        row: "file-structure/permissions-dictionary-keys",
        finding: SYNTAX_ONLY,
    },
    Reading {
        row: "graphics/no-form-xobject-opi",
        finding: SYNTAX_ONLY,
    },
    Reading {
        row: "graphics/no-postscript-passthrough-in-a-form-xobject",
        finding: SYNTAX_ONLY,
    },
    Reading {
        row: "forms/no-xfa-key",
        finding: SYNTAX_ONLY,
    },
    Reading {
        row: "forms/no-needs-rendering",
        finding: SYNTAX_ONLY,
    },
    Reading {
        row: "optional-content/no-automatic-states",
        finding: SYNTAX_ONLY,
    },
    Reading {
        row: "graphics/no-reference-xobjects",
        finding: SYNTAX_ONLY,
    },
    Reading {
        row: "alternate-presentations/none-in-the-name-dictionary",
        finding: SYNTAX_ONLY,
    },
    Reading {
        row: "alternate-presentations/no-presentation-steps",
        finding: SYNTAX_ONLY,
    },
    Reading {
        row: "document-requirements/no-requirements-dictionary",
        finding: SYNTAX_ONLY,
    },
    Reading {
        row: "graphics/rendering-intent-entries-name-one-of-four",
        finding: SYNTAX_ONLY,
    },
    Reading {
        row: "file-structure/no-external-stream-data",
        finding: SYNTAX_ONLY,
    },
    Reading {
        row: "graphics/jpeg2000-uses-the-baseline-feature-set",
        finding: "ISO 32000-1:2008, 7.4.9 admits CIEJab where ISO 32000-2 excludes it, and the row forbids it by ISO 19005-2 section 6.2.8.3's own sentence; the depths, methods and baseline are part 2's and T.801's",
    },
    Reading {
        row: "graphics/jpeg2000-channel-count",
        finding: "ISO 32000-1:2008, 7.4.9 admits CIEJab where ISO 32000-2 excludes it, and the row forbids it by ISO 19005-2 section 6.2.8.3's own sentence; the depths, methods and baseline are part 2's and T.801's",
    },
    Reading {
        row: "graphics/jpeg2000-colour-specification-method",
        finding: "ISO 32000-1:2008, 7.4.9 admits CIEJab where ISO 32000-2 excludes it, and the row forbids it by ISO 19005-2 section 6.2.8.3's own sentence; the depths, methods and baseline are part 2's and T.801's",
    },
    Reading {
        row: "graphics/jpeg2000-no-ciejab-colour-space",
        finding: "ISO 32000-1:2008, 7.4.9 admits CIEJab where ISO 32000-2 excludes it, and the row forbids it by ISO 19005-2 section 6.2.8.3's own sentence; the depths, methods and baseline are part 2's and T.801's",
    },
    Reading {
        row: "graphics/jpeg2000-bit-depth",
        finding: "ISO 32000-1:2008, 7.4.9 admits CIEJab where ISO 32000-2 excludes it, and the row forbids it by ISO 19005-2 section 6.2.8.3's own sentence; the depths, methods and baseline are part 2's and T.801's",
    },
    Reading {
        row: "graphics/no-overprint-mode-one-under-icc-cmyk",
        finding: "ISO 32000-1:2008, 8.6.7 states the DeviceCMYK and implicit-conversion sentence the row reads in the same words; its device-colourant sentences are a reader's",
    },
    Reading {
        row: "forms/no-action-on-widget-or-field",
        finding: PART_TWO_STATES_IT,
    },
    Reading {
        row: "actions/no-additional-actions-dictionary",
        finding: PART_TWO_STATES_IT,
    },
    Reading {
        row: "forms/need-appearances-absent-or-false",
        finding: PART_TWO_STATES_IT,
    },
    Reading {
        row: "signatures/signature-widgets-meet-the-annotation-rules",
        finding: PART_TWO_STATES_IT,
    },
    Reading {
        row: "metadata/catalog-metadata-stream",
        finding: "ISO 32000-1:2008's Table 315 states the metadata stream's Type and Subtype as ISO 32000-2 does; 14.3.2's differences are the information dictionary's precedence, and 7.7.3.3's are template pages",
    },
    Reading {
        row: "metadata/metadata-streams-state-their-type",
        finding: "ISO 32000-1:2008's Table 315 states the metadata stream's Type and Subtype as ISO 32000-2 does; 14.3.2's differences are the information dictionary's precedence, and 7.7.3.3's are template pages",
    },
    Reading {
        row: "metadata/xmp-packets-well-formed",
        finding: "ISO 32000-1:2008's Table 315 states the metadata stream's Type and Subtype as ISO 32000-2 does; 14.3.2's differences are the information dictionary's precedence, and 7.7.3.3's are template pages",
    },
    Reading {
        row: "metadata/xmp-packets-state-one-rdf-element",
        finding: "ISO 32000-1:2008's Table 315 states the metadata stream's Type and Subtype as ISO 32000-2 does; 14.3.2's differences are the information dictionary's precedence, and 7.7.3.3's are template pages",
    },
    Reading {
        row: "metadata/xmp-character-data-only-in-simple-values",
        finding: "ISO 32000-1:2008's Table 315 states the metadata stream's Type and Subtype as ISO 32000-2 does; 14.3.2's differences are the information dictionary's precedence, and 7.7.3.3's are template pages",
    },
    Reading {
        row: "metadata/xmp-packets-use-only-the-rdf-xmp-presents",
        finding: "ISO 32000-1:2008's Table 315 states the metadata stream's Type and Subtype as ISO 32000-2 does; 14.3.2's differences are the information dictionary's precedence, and 7.7.3.3's are template pages",
    },
    Reading {
        row: "metadata/xmp-packet-header-attributes",
        finding: "ISO 32000-1:2008's Table 315 states the metadata stream's Type and Subtype as ISO 32000-2 does; 14.3.2's differences are the information dictionary's precedence, and 7.7.3.3's are template pages",
    },
    Reading {
        row: "file-structure/file-header",
        finding: "written against ISO 32000-1:2008, 7.5.2: part 2 admits %PDF-1.0 to %PDF-1.7, the 1.N form that edition states, and refuses 2.0",
    },
    Reading {
        row: "file-structure/indirect-object-syntax",
        finding: "ISO 32000-1:2008, 7.5.7 lists the same objects an object stream shall not hold; the rest is Table 16's layout",
    },
    Reading {
        row: "file-structure/no-encryption",
        finding: PART_TWO_STATES_IT,
    },
    Reading {
        row: "file-structure/bound-names-are-valid-utf8",
        finding: "7.3.5 differs in its examples and the name-length limit, which is another row's",
    },
    Reading {
        row: "annotations/flags-entry-present",
        finding: "ISO 32000-1:2008's Table 165 states the same flag bits; 12.5.3's differences are how a reader places or ignores a flagged annotation",
    },
    Reading {
        row: "annotations/printable-and-visible",
        finding: "ISO 32000-1:2008's Table 165 states the same flag bits; 12.5.3's differences are how a reader places or ignores a flagged annotation",
    },
    Reading {
        row: "graphics/separation-alternate-spaces-obey-the-colour-rules",
        finding: "8.6.6.4's one difference is how an additive device paints All; the alternate space and tint transform are read alike",
    },
    Reading {
        row: "graphics/separations-of-one-name-agree",
        finding: "8.6.6.4's one difference is how an additive device paints All; the alternate space and tint transform are read alike",
    },
    Reading {
        row: "graphics/a-transparent-page-has-a-blending-space",
        finding: "11.4.7's differences are how a reader composites a page group and picks its default blending space; the page Group entry the row asks for is Table 30's in ISO 32000-1:2008 alike",
    },
    Reading {
        row: "graphics/rendering-intent-operator-names-one-of-four",
        finding: "ISO 32000-1:2008's Table 70 names the same four intents",
    },
    Reading {
        row: "logical-structure/structure-tree-root",
        finding: "14.7.2's differences are PDF 2.0's namespaces and pronunciation lexicons; StructTreeRoot is read alike",
    },
    Reading {
        row: "optional-content/configuration-names",
        finding: PART_TWO_STATES_IT,
    },
    Reading {
        row: "optional-content/order-lists-every-group",
        finding: PART_TWO_STATES_IT,
    },
    Reading {
        row: "embedded-files/file-and-unicode-names",
        finding: "ISO 32000-1:2008, 7.11.3's Table 44 states F, UF and EF as ISO 32000-2's Table 43 does, and the DOS, Mac and Unix keys read under EF are 2008's own; the differing clauses its helpers cite (12.5.6.15's icon names, 14.13.1, 7.9.6's Limits) reach no verdict",
    },
    Reading {
        row: "embedded-files/embedded-file-is-itself-pdfa",
        finding: "the verdict is ISO 19005-2's about the embedded file; ISO 32000-1:2008, 7.11.3 and 7.11.4 define the file specification and its EF streams alike, and the differing clauses its helpers cite (12.5.6.15, 14.13.1, 7.9.6) reach no verdict",
    },
    Reading {
        row: "file-structure/hexadecimal-string-holds-only-digits",
        finding: "ISO 32000-1:2008, 7.3.4.3 states the digit sentence in the same words; its white space 'such as' five bytes and ISO 32000-2's Table 1 both mean 7.2.2's Table 1, whose six bytes are the ones the lexer skips",
    },
    Reading {
        row: "fonts/font-dictionary-states-type-font",
        finding: "ISO 32000-1:2008's Tables 111, 112, 117 and 121 each make Type required and Font, as ISO 32000-2's cited tables do; the editions differ in other entries (the standard 14's exemption, 9.6.3's name, Type 3 resources)",
    },
    Reading {
        row: "fonts/cidfonttype0-glyphs-selected-by-cid",
        finding: "ISO 32000-1:2008, 9.7.4.2 states the CIDs-as-GIDs sentence for a CFF program without CIDFont operators in the same words; its Table 117 keeps CIDToGIDMap to Type 2 CIDFonts, a wider ground this row does not judge",
    },
    Reading {
        row: "fonts/compact-font-reals-state-a-number",
        finding: "ISO 32000-1:2008's Table 126 has a Type1C or CIDFontType0C program represented in CFF as Technical Note #5176 describes, where ISO 32000-2's Table 124 says it shall conform to it; a real with no digit is no number the note describes, so the same file is judged the same",
    },
    Reading {
        row: "fonts/type1-programs-follow-their-format",
        finding: "ISO 32000-1:2008's Table 126 has a FontFile Type 1 program in the original format the Adobe Type 1 Font Format describes, where ISO 32000-2's Table 124 says it shall conform to that format and/or Technical Note #5015; a program whose structure or charstrings the format does not describe is no Type 1 program either edition admits, so the same file is judged the same",
    },
    Reading {
        row: "fonts/sfnt-programs-follow-their-format",
        finding: "ISO 32000-1:2008's Table 126 has a FontFile2 program as the TrueType Reference Manual describes one and a FontFile3 OpenType program as the OpenType Specification v.1.4 describes one, where ISO 32000-2's Table 124 says each shall conform to the Manual and to ISO/IEC 14496-22:2019; this row reads OpenType 1.9.1 for the latter (A2310) and has not read v.1.4, so the editions are taken to judge the same file the same until it is read",
    },
    Reading {
        row: "fonts/compact-font-programs-follow-their-format",
        finding: "ISO 32000-1:2008's Table 126 has a Type1C or CIDFontType0C program represented in CFF as Technical Note #5176 describes, where ISO 32000-2's Table 124 says it shall conform to it, and its 9.9 asks the same one font of an embedded CFF file; a layout the note does not describe, or a Type 2 charstring Technical Note #5177 does not, is no CFF either edition admits, so the same file is judged the same",
    },
    Reading {
        row: "fonts/font-dictionary-states-its-subtype",
        finding: "ISO 32000-1:2008's Tables 111, 112, 117 and 121, 9.6.2.3 and 9.6.3 name the same seven Subtype values; the editions differ in other entries",
    },
    Reading {
        row: "fonts/base-font-is-a-name",
        finding: "ISO 32000-1:2008's Tables 111, 117 and 121, 9.6.2.3 and 9.6.3 make BaseFont a name in each; where the editions differ, in 9.6.3's derivation of the name, its type is not what differs",
    },
    Reading {
        row: "fonts/descendant-fonts-holds-one-cidfont",
        finding: "ISO 32000-1:2008's Table 121 states DescendantFonts as a one-element array naming the CIDFont in the same words; the one difference, CIDToGIDMap's requiredness, is no key this row judges",
    },
    Reading {
        row: "fonts/widths-array-covers-character-range",
        finding: "ISO 32000-1:2008's Table 111 states the count of Widths, LastChar - FirstChar + 1, in the same words; the editions differ in 9.6.3's BaseFont and the standard 14's exemption, which a stated, readable range does not reach",
    },
    Reading {
        row: "fonts/font-maps-read-as-written",
        finding: "ISO 32000-1:2008, 9.10.3, 9.6.6.1 and Annex D state the sentences behind the repair classes it reports (a ToUnicode that is no stream or is damaged, a malformed Differences, an unknown base encoding); ISO 32000-2's added one-byte sentence is 2008's one-byte codespace and has no class",
    },
    Reading {
        row: "signatures/signature-object-conforms-to-pkcs7",
        finding: "read against ISO 32000-1:2008, 12.7.3.1 and 12.8.3.3.1: the field tree, FT, V and Contents are the same entries; what the row judges in Contents is RFC 2315's grammar, which neither edition restates",
    },
    Reading {
        row: "signatures/signature-is-a-single-signer-cms-object",
        finding: "read against ISO 32000-1:2008, 12.7.3.1 (the `SHIFTS` row for ISO 32000-2's 12.7.4.1) and 12.8.3.3.1: the field tree, FT, V and Contents are the same entries, and DER, the signer's certificate and the zero padding are stated in the same terms",
    },
];

/// The reading recorded for a row, if one is.
#[must_use]
pub fn reading_of(row: &str) -> Option<&'static Reading> {
    READ_IN_BOTH.iter().find(|reading| reading.row == row)
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::{Path, PathBuf};

    use super::{Earlier, READ_IN_BOTH, SHIFTS, shift_of};

    /// The section sign, spelled by its code point so that the conformance gate's scanner —
    /// which reads this file too — does not meet a bare one in a character literal.
    const SIGN: char = '\u{a7}';

    /// Where `doc/md/` holds a converted specification.
    fn in_doc_md(file: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../doc/md")
            .join(file)
    }

    /// A text the `doc/specs` submodule carries, read through its link in `doc/md/`.
    ///
    /// **Fails rather than skips where it is absent**, which is what the owner decided for
    /// `doc/md/` (`doc/habits/reading-the-specification.md`): the file is gitignored and unpacked
    /// from the encrypted archive every developer and CI can open, and a machine without it is a
    /// machine that skipped the unpacking rather than one that lacks the text.
    fn markdown(file: &str) -> String {
        let path = in_doc_md(file);
        std::fs::read_to_string(&path).unwrap_or_else(|error| {
            panic!(
                "{} is not readable ({error}); check out the doc/specs submodule",
                path.display()
            )
        })
    }

    /// A clause number as either edition writes one: digits and full stops, or an annex letter
    /// followed by them.
    fn is_clause_number(text: &str) -> bool {
        let mut parts = text.split('.');
        let Some(first) = parts.next() else {
            return false;
        };
        let first_is_annex = first.len() == 1 && first.bytes().all(|b| b.is_ascii_uppercase());
        let first_is_number = !first.is_empty() && first.bytes().all(|b| b.is_ascii_digit());
        if !(first_is_annex || first_is_number) {
            return false;
        }
        let rest: Vec<&str> = parts.collect();
        if rest
            .iter()
            .any(|part| part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()))
        {
            return false;
        }
        // A bare clause number is a number; a bare annex letter is a word.
        first_is_number || !rest.is_empty()
    }

    /// Two titles compared the way a reader compares them: case, punctuation and spacing aside.
    fn folded(title: &str) -> String {
        let mut out = String::new();
        let mut space = false;
        for c in title.chars() {
            if c.is_ascii_alphanumeric() {
                if space && !out.is_empty() {
                    out.push(' ');
                }
                space = false;
                out.push(c.to_ascii_lowercase());
            } else {
                space = true;
            }
        }
        out
    }

    /// ISO 32000-2's headings, number to title, first occurrence winning: one number
    /// (`14.8.4.7.3`) is printed twice.
    /// A heading's title, with its parent's in front where the title is *General*.
    ///
    /// A *General* subclause names nothing on its own, so two editions agreeing on it says nothing
    /// about whether the number moved: ISO 32000-2's 12.7.4.1 is *General* of *Field dictionaries*
    /// and ISO 32000-1:2008's 12.7.4.1 is *General* of *Field Types*, the field dictionaries'
    /// *General* there being 12.7.3.1.
    fn qualified(headings: &BTreeMap<String, String>, number: &str) -> Option<String> {
        let title = headings.get(number)?;
        if folded(title) != folded("General") {
            return Some(title.clone());
        }
        let parent = number
            .rsplit_once('.')
            .and_then(|(parent, _)| headings.get(parent));
        Some(parent.map_or_else(|| title.clone(), |parent| format!("{parent}, {title}")))
    }

    fn headings_of_iso_32000_2() -> BTreeMap<String, String> {
        let mut headings = BTreeMap::new();
        for line in markdown("ISO_32000-2_sponsored_EC3.md").lines() {
            let rest = line.trim_start_matches('#');
            if rest.len() == line.len() {
                continue;
            }
            let Some((number, title)) = rest.trim_start().split_once(' ') else {
                continue;
            };
            if is_clause_number(number) {
                headings
                    .entry(number.to_owned())
                    .or_insert_with(|| title.trim().to_owned());
            }
        }
        headings
    }

    /// ISO 32000-1:2008's headings, whose conversion has no `#` markers at all.
    ///
    /// A heading there is a line that is a clause number, a space and a title; the table of
    /// contents repeats each with dot leaders and a page number. A body line that merely
    /// *starts* with a number — "14.7.4.4, "Finding …" —, a comma, a lower-case continuation —
    /// is left out by requiring the title to open the way a title does. **A bare clause number
    /// is taken from the table of contents alone**: a body line opening with a bare number is
    /// far more often a table row ("14 PNG prediction …" is Table 8's) than clause 14, and the
    /// contents page lists every top-level clause.
    fn headings_of_iso_32000_1() -> BTreeMap<String, String> {
        let text = markdown("ISO_32000-1_2008.md");
        let mut headings = BTreeMap::new();
        for line in text.lines() {
            let line = line.trim_end();
            if line.contains(" . ") {
                let Some((number, rest)) = line.split_once(char::is_whitespace) else {
                    continue;
                };
                if number.contains('.') || !is_clause_number(number) {
                    continue;
                }
                let title = rest.split(" . ").next().unwrap_or("").trim();
                headings
                    .entry(number.to_owned())
                    .or_insert_with(|| title.trim_end_matches('.').trim().to_owned());
                continue;
            }
            if line.len() > 120 {
                continue;
            }
            let Some((number, title)) = line.split_once(' ') else {
                continue;
            };
            if !is_clause_number(number) || !number.contains('.') {
                continue;
            }
            let opens_like_a_title = match title.as_bytes() {
                [first, ..] if first.is_ascii_uppercase() => true,
                [first, second, ..] if first.is_ascii_digit() => second.is_ascii_uppercase(),
                _ => false,
            };
            if !opens_like_a_title {
                continue;
            }
            headings
                .entry(number.to_owned())
                .or_insert_with(|| title.trim().to_owned());
        }
        headings
    }

    /// Every Rust source of this crate.
    fn sources() -> Vec<PathBuf> {
        fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
            let entries = std::fs::read_dir(dir)
                .unwrap_or_else(|error| panic!("{} is not listable: {error}", dir.display()));
            for entry in entries {
                let path = entry.expect("a directory entry is readable").path();
                if path.is_dir() {
                    walk(&path, out);
                } else if path.extension().is_some_and(|ext| ext == "rs") {
                    out.push(path);
                }
            }
        }
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut out = Vec::new();
        for dir in ["src", "examples", "tests"] {
            walk(&root.join(dir), &mut out);
        }
        out.sort();
        out
    }

    /// Every distinct clause number a `§` in this crate names, and every line that puts a `§`
    /// after the spelled-out earlier edition, which `doc/habits.md`'s convention forbids.
    ///
    /// A `§` with a backtick on each side is the character being named rather than a citation
    /// (ADR 0997 section 1), and is passed over.
    fn citations() -> (BTreeSet<String>, Vec<String>) {
        let mut cited = BTreeSet::new();
        let mut after_the_earlier_edition = Vec::new();
        for path in sources() {
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("{} is not readable: {error}", path.display()));
            for (line_number, line) in (1..).zip(text.lines()) {
                for (at, _) in line.match_indices(SIGN) {
                    let before = &line[..at];
                    let (_, after) = line[at..].split_at(SIGN.len_utf8());
                    if before.ends_with('`') && after.starts_with('`') {
                        continue;
                    }
                    let number: String = after
                        .chars()
                        .take_while(|c| c.is_ascii_alphanumeric() || *c == '.')
                        .collect();
                    let number = number.trim_end_matches('.');
                    if !is_clause_number(number) {
                        continue;
                    }
                    if before.trim_end().ends_with("ISO 32000-1:2008")
                        || before.trim_end().ends_with("ISO 32000-1")
                    {
                        after_the_earlier_edition.push(format!(
                            "{}:{}: `{}`",
                            path.display(),
                            line_number,
                            line.trim()
                        ));
                    }
                    cited.insert(number.to_owned());
                }
            }
        }
        (cited, after_the_earlier_edition)
    }

    /// The table is what makes the sentence *every citation resolves in the edition it names*
    /// true, and this holds it in both directions.
    ///
    /// **Forward**: every `§` in this crate either resolves in ISO 32000-1:2008 to a heading of
    /// the same title, or is a row of [`SHIFTS`] whose entry the 2008 headings bear out — the
    /// number it names exists there, under the same title for [`Earlier::Numbered`] and a
    /// different one for [`Earlier::NumberedAndRetitled`], and for [`Earlier::Absent`] the cited
    /// number is missing there or titled otherwise. **Backward**: a row of the table is still
    /// needed, so a corrected conversion of either text, or a citation that stopped being made,
    /// fails here rather than leaving a stale entry to mislead the next reader.
    ///
    /// Both directions need ISO 32000-1:2008, which the specifications carry since the
    /// archive was rebuilt with it (ADR 1152 section 1); a machine without it is one
    /// that has not checked out `doc/specs`, and [`markdown`] fails loudly for it as for the other texts.
    #[test]
    fn every_citation_resolves_in_the_edition_a_part_two_file_adheres_to() {
        // The half that reads no specification runs first, so that a machine without the 2008
        // text still holds this crate to the spelling convention.
        let (cited, after_the_earlier_edition) = citations();
        assert!(
            after_the_earlier_edition.is_empty(),
            "a `§` after the spelled-out ISO 32000-1 is checked against ISO 32000-2 (ADR 0997 \
             section 2); write the 2008 number without a sign:\n{}",
            after_the_earlier_edition.join("\n")
        );
        let earlier = headings_of_iso_32000_1();
        let later = headings_of_iso_32000_2();
        assert!(
            later.len() > 900 && earlier.len() > 700,
            "{} and {} headings read, so the parser is wrong rather than the table",
            later.len(),
            earlier.len()
        );
        let same = |a: &str, b: &str| folded(a) == folded(b);
        let mut problems = Vec::new();
        for number in &cited {
            let Some(title) = qualified(&later, number) else {
                problems.push(format!("{SIGN}{number} is not a heading of ISO 32000-2"));
                continue;
            };
            let there = qualified(&earlier, number);
            match shift_of(number).map(|shift| shift.earlier) {
                None => match there {
                    Some(other) if same(&title, &other) => {}
                    Some(other) => problems.push(format!(
                        "{SIGN}{number} is *{title}* in ISO 32000-2 and *{other}* in \
                         ISO 32000-1:2008, and `editions::SHIFTS` has no row for it"
                    )),
                    None => problems.push(format!(
                        "{SIGN}{number} (*{title}*) is no heading of ISO 32000-1:2008, and \
                         `editions::SHIFTS` has no row for it"
                    )),
                },
                Some(Earlier::Numbered(moved) | Earlier::NumberedAndRetitled(moved)) => {
                    let retitled = matches!(
                        shift_of(number).map(|shift| shift.earlier),
                        Some(Earlier::NumberedAndRetitled(_))
                    );
                    match qualified(&earlier, moved) {
                        None => problems.push(format!(
                            "{SIGN}{number} is recorded as {moved} in ISO 32000-1:2008, which has \
                             no such heading"
                        )),
                        Some(other) if same(&title, &other) == retitled => problems.push(format!(
                            "{SIGN}{number} (*{title}*) is recorded as {moved} in ISO 32000-1:2008 \
                             (*{other}*): the titles {}, so the row's shape is wrong",
                            if retitled { "agree" } else { "differ" }
                        )),
                        Some(_) => {}
                    }
                    if there.as_deref().is_some_and(|other| same(&title, other)) {
                        problems.push(format!(
                            "{SIGN}{number} carries the same number and title in both editions, so \
                             its `editions::SHIFTS` row is stale"
                        ));
                    }
                }
                Some(Earlier::Absent) => {
                    if there.as_deref().is_some_and(|other| same(&title, other)) {
                        problems.push(format!(
                            "{SIGN}{number} (*{title}*) is a heading of ISO 32000-1:2008 under that \
                             title, so its `editions::SHIFTS` row is stale"
                        ));
                    }
                }
            }
        }
        for shift in SHIFTS {
            if !cited.contains(shift.clause) {
                problems.push(format!(
                    "`editions::SHIFTS` records {SIGN}{}, which nothing in this crate cites",
                    shift.clause
                ));
            }
        }
        assert!(problems.is_empty(), "\n{}", problems.join("\n"));
    }

    #[test]
    fn each_shift_is_recorded_once() {
        let mut seen = BTreeSet::new();
        for shift in SHIFTS {
            assert!(
                seen.insert(shift.clause),
                "{SIGN}{} is recorded twice",
                shift.clause
            );
        }
    }

    #[test]
    fn a_clause_number_is_digits_or_an_annex_letter_followed_by_them() {
        for number in ["7", "7.2.3", "14.7.5.4", "Q.2", "F.3.11"] {
            assert!(is_clause_number(number), "{number}");
        }
        for text in ["", "Q", "x.1", "7.", "7.a", "AB.1", "1.3.x"] {
            assert!(!is_clause_number(text), "{text:?}");
        }
    }

    #[test]
    fn titles_are_compared_case_and_punctuation_aside() {
        assert_eq!(folded("Character Set"), folded("Character set"));
        assert_eq!(
            folded("Colour Space: Special Considerations"),
            folded("colour space  special considerations")
        );
        assert_ne!(folded("Type 3 fonts"), folded("Font subsets"));
    }

    /// A reading names a row that exists, binds part 2 and decides a verdict, and names it once:
    /// a reading of a row that is gone, or of one no edition difference can move, would shorten
    /// the sieve's list for nothing.
    #[test]
    fn each_reading_names_one_implemented_part_two_row() {
        let mut seen = BTreeSet::new();
        for reading in READ_IN_BOTH {
            assert!(seen.insert(reading.row), "{} is read twice", reading.row);
            let row = crate::table::requirements()
                .find(|row| row.id == reading.row)
                .unwrap_or_else(|| panic!("{} is no row of the table", reading.row));
            assert!(
                row.clauses.two.is_some(),
                "{} binds no part 2 target",
                row.id
            );
            assert!(
                matches!(row.check, crate::requirement::Check::Implemented(_)),
                "{} decides no verdict",
                row.id
            );
        }
    }
}
