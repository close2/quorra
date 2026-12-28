//! Clause 6.1: the file's own shape — its trailer, its filters, its object numbering.
//!
//! The cheapest tranche and the one with the most shared rules: both parts forbid encryption,
//! forbid `LZWDecode` and forbid a stream whose data lives outside the file, in almost the same
//! words. Where they differ they differ sharply — part 2 sets implementation limits and part 4
//! states none, part 4 forbids the document information dictionary that part 2 merely ignores —
//! and each of those is a row of its own.
//!
//! # The three populations this tranche reads, and why they are different sizes
//!
//! Most of clause 6.1 is about *objects*, and those rules read [`Examination::objects`]: the
//! population both parts' own exemption describes, an indirect object no cross-reference section
//! names being exempt from everything (ISO 19005-2 section 6.1.4, ISO 19005-4 section 6.1.4).
//!
//! Two rules are about *bytes* rather than objects — the indirect object's own `N G obj … endobj`
//! shape, and the header — and those read the file through [`pdf_syntax::FileBytes`] at the
//! offsets the cross-reference table gives. That costs a small read per object, which is written
//! down where it is spent rather than hidden.
//!
//! One rule is about what a *content stream* does: an inline image's filter, which
//! [`crate::survey`] already collects while it walks the pages.
//!
//! # ISO 19005-2 section 6.1.13 is many requirements, and it is many rows
//!
//! The clause is a list of independent limits — on integers, on real numbers, on the length of a
//! string and of a name, on how many indirect objects a file may have, on how deep `q` and `Q`
//! may nest, on a `DeviceN`'s colourants, on a CID, on the size of a page boundary — and this
//! tree answers all but one of them, from the objects, the page tree and [`crate::survey`]'s
//! walk of the content. One row per limit is what makes that difference legible: a single row
//! would either claim the checks it does not make or throw away the ones it does.
//! `doc/questions/Q20`'s discipline applied at the granularity the clause itself uses.
//!
//! The one left is the CID, and it is not left for want of a field: a CID is stated by a `CMap`
//! program, and reading one is a parser this crate does not reach.
//!
//! The two rows that fold two of the clause's sentences together do so because the sentences are
//! two halves of one bound — an integer's ceiling and its floor, a real number's largest
//! magnitude and its smallest — and a document that broke one of a pair would be told the same
//! thing either way.
//!
//! **Part 4 states no implementation limits at all**, which is why every one of those rows is a
//! [`Clauses::only_two`] — see `doc/pdf-a-conversion-limits.md`, and the PDF Association's own
//! issue 626 recording that section 6.1.13 was dropped rather than renumbered.

use pdf_model::content::reader::PartLexing;
use pdf_syntax::repair::OBJECT_UNPARSABLE;
use pdf_syntax::{
    Dictionary, Document, Lexer, Location, Name, Object, ObjectId, Site, Stream, Token,
};

use crate::Examination;
use crate::table::{stated_keys, states, states_name};
use crate::target::{Flavour, Part};

use crate::finding::{Findings, Where};
use crate::requirement::{Applies, Check, Clauses, Requirement};

mod parent_tree;

/// The rows this module contributes, which `super::REQUIREMENTS` concatenates.
pub(super) static REQUIREMENTS: &[Requirement] = &[
    Requirement {
        id: "file-structure/no-encryption",
        asks: "The trailer shall not contain an Encrypt key, which forbids encryption and \
               password-protected access permissions.",
        clauses: Clauses::both("6.1.3", "6.1.3"),
        applies: Applies::Always,
        check: Check::Implemented(no_encryption),
    },
    Requirement {
        id: "conformance/adheres-to-the-base-standard",
        asks: "A conforming file shall adhere to every requirement of the base standard, as \
               modified by this part of ISO 19005.",
        clauses: Clauses::both("5.1", "5.1"),
        applies: Applies::Always,
        // Over the reader's log of repairs (ADR 3477): a file the reader had to mend departs
        // from ISO 32000-2 where it was mended. What it cannot see is a departure the reader
        // reads without mending, which the rows ISO 19005 adds and the reader crates' own
        // refusals are for; `crate::repairs` has the mapping.
        check: Check::Implemented(crate::repairs::adheres_to_the_base_standard),
    },
    Requirement {
        id: "conformance/no-deprecated-features",
        asks: "A conforming file shall not use a feature the base standard describes as \
               deprecated.",
        clauses: Clauses::only_four("5.1"),
        applies: Applies::Always,
        check: Check::Unchecked(
            "unimplemented, and not one field away. `pdf_spec`'s Arlington-derived model \
             carries `deprecated_in` on key rows, most of them deprecated at 2.0 — but the field \
             is per *key of a named object type*, and asking it about a document's dictionary \
             needs a resolver from that dictionary to its Arlington object, which no crate in \
             this tree has: \
             `pdf_spec::object` takes Arlington's own name, and the one consumer that walks the \
             model (`pdf-model`'s `integer_entry_census`) iterates the whole table rather than \
             resolving a document's objects against it. So the blocker is a type inference, not \
             a field. And the population would be wrong even with one, on the part's own \
             evidence: ISO 32000-2 marks `UR3` deprecated in PDF 2.0, while ISO 19005-4 \
             section 6.1.11 names `UR3` as one of the only two keys a permissions dictionary may \
             hold — a mechanical per-key reading of section 5.1 would make that sentence forbid \
             two keys and permit none. The clause's subject is a *feature*, and ISO 32000-2 \
             deprecates constructs no single key stands for: encryption revisions 2 to 4, the \
             `adbe.x509.rsa_sha1` and `adbe.pkcs7.sha1` subfilters, SHA-1 as a digest, an array \
             of blend mode names, two character collections. Part 2 states no equivalent \
             sentence",
        ),
    },
    Requirement {
        id: "conformance/the-version-number-does-not-decide-conformance",
        asks: "The version number in the header shall not be used in deciding whether a file \
               conforms.",
        clauses: Clauses::only_two("5.1"),
        applies: Applies::Always,
        check: Check::Processor(
            "addressed to whoever judges the file rather than to the file, and this crate is \
             one of them: no row here reads the header's version digit except \
             `file-structure/file-header`, which asks the shape section 6.1.2 states and not \
             whether the digit suits the target. Part 4 states no equivalent sentence, because \
             its own section 6.1.2 admits every PDF 2.0 revision",
        ),
    },
    Requirement {
        id: "conformance/processor-behaviour",
        asks: "A conforming processor shall meet every requirement this part states about \
               processor behaviour, and shall render and otherwise process a conforming file as \
               the base standard defines.",
        clauses: Clauses::both("5.5", "5.2"),
        applies: Applies::Always,
        check: Check::Processor(
            "the subclause that makes every other processor row of this table binding on a \
             program, and it is the one place ISO 19005 says what a conforming reader *is*. \
             Nothing in a document bears on it; what this project's own reading of it amounts \
             to is `doc/PLAN.md` section 5a's ledger. This row carried a third clause — that a \
             processor ignores features the base standard does not describe — until the \
             sentence-level reading in `crate::coverage` found that part 4 states that one as a \
             recommendation and part 2 as a requirement; it is now \
             `conformance/undescribed-features-are-ignored`, which binds part 2 alone",
        ),
    },
    Requirement {
        id: "conformance/undescribed-features-are-ignored",
        asks: "A conforming reader shall ignore features described in PDF specifications that \
               the base standard does not describe.",
        clauses: Clauses::only_two("5.5"),
        applies: Applies::Always,
        check: Check::Processor(
            "an obligation on the program. Part 2's section 5.5 states it with `shall` and part \
             4's section 5.2 states the same thing with `should`, so it is a requirement of one \
             part and a recommendation of the other — which is why this row cites part 2 alone \
             rather than both. Distinct from \
             `file-structure/undescribed-data-never-renders`, whose subject is *data carried in \
             the file* rather than a feature some other specification describes",
        ),
    },
    Requirement {
        id: "conformance/processor-reads-every-conforming-file",
        asks: "A conforming processor shall read and appropriately process every file that \
               conforms to this part.",
        clauses: Clauses::both("5.5", "5.2"),
        applies: Applies::Always,
        check: Check::Processor(
            "the sentence that makes a conforming processor's *coverage* an obligation rather \
             than its behaviour on the files it happens to open: a program that declines a \
             conforming file is not a conforming processor, whatever it does with the rest. \
             Nothing in a document bears on it, and what this project can claim under it is \
             `doc/PLAN.md` section 5a's ledger",
        ),
    },
    Requirement {
        id: "conformance/a-part-two-reader-also-reads-part-one",
        asks: "A conforming PDF/A-2 reader shall also read and appropriately process every \
               PDF/A-1 file.",
        clauses: Clauses::only_two("5.5"),
        applies: Applies::Always,
        check: Check::Processor(
            "an obligation on the program, and the one sentence of either part that reaches \
             outside the two this crate holds: a PDF/A-2 conforming reader owes ISO 19005-1 as \
             well. Part 4 states no equivalent. It bears on no document, and it is worth a row \
             because a claim to be a conforming PDF/A-2 reader is a claim about part 1 too — \
             while `doc/questions/A17` settles that part 1 is not a *target* of this crate, \
             which is a different question and does not discharge this one",
        ),
    },
    Requirement {
        id: "conformance/an-embedded-files-processor-reads-the-plain-profile",
        asks: "A PDF/A-4f conforming processor shall read and appropriately process every \
               PDF/A-4f file, and every file a PDF/A-4 conforming processor is required to read.",
        clauses: Clauses::only_four("A.1"),
        applies: Applies::Flavours(&[Flavour::F]),
        check: Check::Processor(
            "an obligation on the program, stated by the annex that defines the flavour rather \
             than by clause 5, which is why the subclause-level audit recorded ISO 19005-4 \
             Annex A.1 as scoping and no row reached its processor sentences",
        ),
    },
    Requirement {
        id: "conformance/an-engineering-processor-reads-the-plain-profile",
        asks: "A PDF/A-4e conforming processor shall read and appropriately process every \
               PDF/A-4e file, and every file a PDF/A-4 conforming processor is required to read.",
        clauses: Clauses::only_four("B.1"),
        applies: Applies::Flavours(&[Flavour::E]),
        check: Check::Processor(
            "the same obligation as `conformance/an-embedded-files-processor-reads-the-plain-\
             profile`, stated separately by the engineering annex. Two rows rather than one \
             because a row cites one clause per part and these are two clauses of the same part",
        ),
    },
    Requirement {
        id: "conformance/an-embedded-files-writer-writes-the-flavour",
        asks: "A PDF/A-4f conforming writer shall be able to write files that meet the PDF/A-4f \
               requirements.",
        clauses: Clauses::only_four("A.1"),
        applies: Applies::Flavours(&[Flavour::F]),
        check: Check::Processor(
            "an obligation on a writing program, which a file in front of a validator has \
             already met or not; what such a writer writes is judged by every other row of this \
             table, and this project's writer is `pdf-archive-convert`, whose output its \
             `archive_corpus` test holds to them",
        ),
    },
    Requirement {
        id: "conformance/an-engineering-writer-writes-the-flavour",
        asks: "A PDF/A-4e conforming writer shall be able to write files that meet the PDF/A-4e \
               requirements.",
        clauses: Clauses::only_four("B.1"),
        applies: Applies::Flavours(&[Flavour::E]),
        check: Check::Processor(
            "the same obligation as `conformance/an-embedded-files-writer-writes-the-flavour`, \
             stated separately by the engineering annex, and two rows for the reason the two \
             processor rows above are two",
        ),
    },
    Requirement {
        id: "file-structure/undescribed-data-never-renders",
        asks: "Data in a conforming file that neither the base standard nor ISO 19005 describes \
               shall not be used to render content on a page.",
        clauses: Clauses::both("6.1.1", "6.1.1"),
        applies: Applies::Always,
        check: Check::Processor(
            "the sentence permits a file to carry such data and forbids a *processor* to draw \
             with it, so no property of a document satisfies or breaks it. What a file may not \
             carry is every other row of this table; this one is the standing instruction about \
             what is left over",
        ),
    },
    Requirement {
        id: "file-structure/file-header",
        asks: "The header shall begin at byte zero and state the base standard's version, and \
               shall be followed by a comment line of at least four bytes above 127.",
        clauses: Clauses::both("6.1.2", "6.1.2"),
        applies: Applies::Always,
        check: Check::Implemented(file_header),
    },
    Requirement {
        id: "file-structure/nothing-after-the-last-end-of-file-marker",
        asks: "No data shall follow the last end-of-file marker.",
        clauses: Clauses::only_four("6.1.3"),
        applies: Applies::Always,
        check: Check::Implemented(nothing_after_the_end),
    },
    Requirement {
        id: "file-structure/file-identifier",
        asks: "The trailer dictionary shall contain an ID key whose value is the pair of file \
               identifiers the base standard defines.",
        // Part 2 states it itself. Part 4 does not — and it does not have to, because its base
        // standard requires it of every PDF 2.0 file and section 5.1 makes that binding. ISO
        // 32000-2 Table 15:
        //
        // > (Required in PDF 2.0 and later, or if an Encrypt entry is present; optional
        // > otherwise; PDF 1.1) An array of two byte-strings constituting a PDF file identifier
        //
        // Cited at section 5.1 for part 4 so that a reader who looks up section 6.1.3 and finds
        // nothing is not left thinking this crate invented the rule.
        clauses: Clauses::both("6.1.3", "5.1"),
        applies: Applies::Always,
        check: Check::Implemented(file_identifier),
    },
    Requirement {
        id: "file-structure/document-information-dictionary-needs-piece-info",
        asks: "The trailer shall not state an Info key unless the document catalog states a \
               PieceInfo entry.",
        clauses: Clauses::only_four("6.1.3"),
        applies: Applies::Always,
        check: Check::Implemented(document_information_dictionary_needs_piece_info),
    },
    Requirement {
        id: "file-structure/document-information-dictionary-holds-only-a-modification-date",
        asks: "A document information dictionary that is present shall contain no entry other \
               than ModDate.",
        clauses: Clauses::only_four("6.1.3"),
        applies: Applies::Always,
        check: Check::Implemented(document_information_dictionary_holds_only_a_modification_date),
    },
    Requirement {
        id: "file-structure/cross-reference-keyword-line-endings",
        asks: "The xref keyword and the cross-reference subsection header that follows it shall \
               be separated by a single end-of-line marker.",
        clauses: Clauses::both("6.1.4", "6.1.4"),
        applies: Applies::Always,
        check: Check::Implemented(cross_reference_keyword_line_endings),
    },
    Requirement {
        id: "file-structure/unreferenced-objects-never-influence-rendering",
        asks: "An indirect object no cross-reference section names is exempt from every \
               requirement, and a processor that does not ignore it shall never let it \
               influence what is rendered.",
        clauses: Clauses::both("6.1.4", "6.1.4"),
        applies: Applies::Always,
        check: Check::Processor(
            "two sentences, and neither is a property of a document. The first is an exemption \
             this crate obeys in its own populations rather than reports on — the object walks \
             this module and `super::fonts` run visit only what a cross-reference section names \
             — and the second binds a processor that chooses to read such an object anyway",
        ),
    },
    Requirement {
        id: "file-structure/no-lzw-filter",
        asks: "No stream shall use the LZWDecode filter.",
        clauses: Clauses::both("6.1.7.2", "6.1.6.2"),
        applies: Applies::Always,
        check: Check::Implemented(no_lzw_filter),
    },
    Requirement {
        id: "file-structure/stream-filters-are-standard",
        asks: "No stream shall use a filter the base standard does not list among its standard \
               filters.",
        clauses: Clauses::both("6.1.7.2", "6.1.6.2"),
        applies: Applies::Always,
        check: Check::Implemented(stream_filters_are_standard),
    },
    Requirement {
        id: "file-structure/crypt-filter-is-identity",
        asks: "A stream shall not use the Crypt filter unless the Name in its decode parameters \
               is Identity.",
        clauses: Clauses::both("6.1.7.2", "6.1.6.2"),
        applies: Applies::Always,
        check: Check::Implemented(crypt_filter_is_identity),
    },
    Requirement {
        id: "file-structure/no-external-stream-data",
        asks: "A stream dictionary shall not contain the F, FFilter or FDecodeParams keys, \
               which would put its data outside the file — nor FDecodeParms, which is the key \
               ISO 32000 gives that third name to.",
        clauses: Clauses::both("6.1.7.1", "6.1.6.1"),
        applies: Applies::Always,
        check: Check::Implemented(no_external_stream_data),
    },
    Requirement {
        id: "file-structure/stream-length-matches-the-data",
        asks: "A stream dictionary's Length shall be the number of bytes actually standing \
               between the stream and endstream keywords.",
        clauses: Clauses::both("6.1.7.1", "6.1.6.1"),
        applies: Applies::Always,
        check: Check::Implemented(stream_length_matches_the_data),
    },
    Requirement {
        id: "file-structure/stream-keyword-line-endings",
        asks: "The stream keyword shall be followed by a carriage return and line feed or by a \
               single line feed, and the endstream keyword shall be preceded by an end-of-line \
               marker.",
        // Part 4 dropped both sentences: its section 6.1.6.1 keeps only the Length rule and the ban
        // on external data. The row is `only_two` for that reason and not for want of looking.
        clauses: Clauses::only_two("6.1.7.1"),
        applies: Applies::Always,
        check: Check::Implemented(stream_keyword_line_endings),
    },
    Requirement {
        id: "file-structure/permissions-dictionary-keys",
        asks: "A permissions dictionary shall contain no keys other than UR3 and DocMDP.",
        clauses: Clauses::both("6.1.12", "6.1.11"),
        applies: Applies::Always,
        check: Check::Implemented(permissions_dictionary_keys),
    },
    Requirement {
        id: "file-structure/document-signature-states-no-digest",
        asks: "Where a permissions dictionary states DocMDP, no signature reference dictionary \
               of that signature shall state DigestLocation, DigestMethod or DigestValue.",
        // The second sentence of part 2's section 6.1.12. Part 4's section 6.1.11 carries the first
        // sentence and drops this one, so it binds part 2 alone.
        clauses: Clauses::only_two("6.1.12"),
        applies: Applies::Always,
        check: Check::Implemented(document_signature_states_no_digest),
    },
    Requirement {
        id: "file-structure/catalog-version-key",
        asks: "A Version key in the document catalog shall be exactly three characters: a 2, a \
               full stop, and one decimal digit.",
        clauses: Clauses::only_four("6.1.12"),
        applies: Applies::Always,
        check: Check::Implemented(catalog_version_key),
    },
    Requirement {
        id: "file-structure/hexadecimal-string-digits",
        asks: "A hexadecimal string shall always have an even number of digits.",
        clauses: Clauses::both("6.1.6", "6.1.5"),
        applies: Applies::Always,
        check: Check::Implemented(hexadecimal_string_digits),
    },
    Requirement {
        id: "file-structure/hexadecimal-string-holds-only-digits",
        asks: "A hexadecimal string shall hold nothing but hexadecimal digits and white space.",
        // Neither part states this one: it is the base standard's, and section 5.1 is what binds
        // it. ISO 32000-2 §7.3.4.3, and ISO 32000-1:2008, 7.3.4.3 in the same words for part 2:
        //
        // > A hexadecimal string shall be written as a sequence of hexadecimal digits (0 -9 and
        // > A -F or a -f) encoded as ASCII characters and enclosed within angle brackets
        //
        // followed by the one exemption, that white-space characters "shall be ignored". Cited at
        // Section 5.1 in both parts rather than at ISO 19005's own section 6.1.6/section 6.1.5,
        // which state the digit *count* and say nothing about what a digit is — attributing this to
        // those clauses would be this crate inventing a rule and citing somebody else for it.
        clauses: Clauses::both("5.1", "5.1"),
        applies: Applies::Always,
        check: Check::Implemented(hexadecimal_string_holds_only_digits),
    },
    Requirement {
        id: "file-structure/ascii-data-ends-at-its-end-of-data-marker",
        asks: "A stream's ASCIIHexDecode or ASCII85Decode data shall end with that filter's \
               end-of-data marker.",
        // Section 5.1 binds this one too, through ISO 32000-2 §7.4.2 and §7.4.3 (ISO 32000-1:2008,
        // 7.4.2 and 7.4.3, in the same words for part 2). §7.4.3 gives the encoding its marker
        // and makes a partial group the encoding of the last bytes only where the marker
        // follows it:
        //
        // > The ASCII base-85 encoding shall use the ASCII characters ! through u ((21h) - (75h))
        // > and the character z (7Ah), with the 2-character sequence ~> (7Eh)(3Eh) as its EOD
        // > marker.
        //
        // > These characters shall be immediately followed by the ~> EOD marker.
        //
        // and §7.4.2 says "A GREATER-THAN SIGN (3Eh) indicates EOD (End Of Data)." Data that
        // stops before the marker is not correctly encoded, and the last characters of a cut
        // group state no bytes. Narrowed to the one requirement of the base standard's filter
        // clauses this crate can judge by decoding (ADR 3462).
        clauses: Clauses::both("5.1", "5.1"),
        applies: Applies::Always,
        check: Check::Implemented(ascii_data_ends_at_its_end_of_data_marker),
    },
    Requirement {
        id: "file-structure/page-tree-node-kids-is-an-array",
        asks: "Every page tree node shall state Kids, and its value shall be an array.",
        // Neither part states this one either: section 5.1 binds it, through ISO 32000-2
        // §7.7.3.2's Table 30 (and ISO 32000-1:2008's Table 29, in the same words for part 2),
        // whose `/Kids` row is "( Required ) An array of indirect references to the immediate
        // children of this node." Narrowed to the entry's presence and type, which is what a
        // reader needs to reach a child at all; the form of each element is not judged here.
        clauses: Clauses::both("5.1", "5.1"),
        applies: Applies::Always,
        check: Check::Implemented(page_tree_node_kids_is_an_array),
    },
    Requirement {
        id: "file-structure/page-tree-root-states-no-parent",
        asks: "The root node of the page tree shall not state Parent.",
        // Section 5.1 again, through the same table's `/Parent` row: "( Required except in root
        // node; not permitted in the root node; shall be an indirect reference ) The page tree
        // node that is the immediate parent of this one." Narrowed to the root, the one node a
        // reader can name without trusting the tree's own `/Parent` entries (ADR 2583).
        clauses: Clauses::both("5.1", "5.1"),
        applies: Applies::Always,
        check: Check::Implemented(page_tree_root_states_no_parent),
    },
    Requirement {
        id: "file-structure/page-tree-kids-name-dictionaries",
        asks: "Every entry of a page tree node's Kids shall name a dictionary.",
        // The `/Kids` row's second sentence, "The children shall only be page objects or other
        // page tree nodes.", narrowed to what a reader needs to open a child at all: an entry
        // that resolves to no dictionary — a reference to an object the file does not hold is
        // §7.3.10's null — is no child of either kind. Which kind a dictionary is, and whether
        // it is written by reference, are not judged here (ADR 2583).
        clauses: Clauses::both("5.1", "5.1"),
        applies: Applies::Always,
        check: Check::Implemented(page_tree_kids_name_dictionaries),
    },
    Requirement {
        id: "file-structure/page-tree-node-count-is-an-integer",
        asks: "Every page tree node shall state Count, and its value shall be an integer.",
        // The same table's `/Count` row, "( Required ) The number of leaf nodes (page objects)
        // that are descendants of this node within the page tree.", with `integer` in its type
        // column; narrowed to presence and type, so a `/Count` that disagrees with the leaves is
        // not judged here (ADR 2456).
        clauses: Clauses::both("5.1", "5.1"),
        applies: Applies::Always,
        check: Check::Implemented(page_tree_node_count_is_an_integer),
    },
    Requirement {
        id: "file-structure/page-tree-node-count-counts-its-leaves",
        asks: "Every page tree node's integer Count shall equal the number of page objects \
               beneath it.",
        // The same table's `/Count` row, "( Required ) The number of leaf nodes (page objects)
        // that are descendants of this node within the page tree.", and the NOTE under the table
        // that makes the consistency the writer's: "A PDF writer shall ensure that the value of
        // the Count key is consistent with the number of entries in the Kids array and its
        // descendants which definitively determines the number of descendant pages." That
        // sentence is ISO 32000-2's alone; for part 2, ISO 32000-1:2008's Table 29 `/Count` row
        // asks the same number of a file by itself. A `/Count` that is no integer is the row
        // above's (ADR 2819).
        clauses: Clauses::both("5.1", "5.1"),
        applies: Applies::Always,
        check: Check::Implemented(page_tree_node_count_counts_its_leaves),
    },
    Requirement {
        id: "file-structure/page-object-states-type-page",
        asks: "Every page object a page tree node's Kids names shall state Type with the value \
               Page.",
        // ISO 32000-2 §7.7.3.3's Table 31 `/Type` row, "( Required ) The type of PDF object that
        // this dictionary describes; shall be Page for a page object or Template for an invisible
        // Template page", and §12.7.7 keeps the second value out of the tree: an invisible page
        // "shall have an object type of Template rather than Page and shall have no Parent". A
        // leaf is what `pdf_model::Pages` draws as a page, a `/Kids` dictionary stating no
        // `/Kids` and not declaring `/Type /Pages` (ADR 5870).
        clauses: Clauses::both("5.1", "5.1"),
        applies: Applies::Always,
        check: Check::Implemented(page_object_states_type_page),
    },
    Requirement {
        id: "file-structure/page-tree-holds-a-page-it-counts",
        asks: "A document whose page tree root states a Count of one or more shall hold at \
               least one page.",
        // The same table's `/Count` row, "( Required ) The number of leaf nodes (page objects)
        // that are descendants of this node within the page tree.", narrowed to the one
        // disagreement that leaves nothing to read: a root counting a page where this reader
        // draws none. A count that disagrees with a tree holding some pages is the converter's
        // loss `page-not-held` and is not judged here (ADR 2456, ADR 2596, ADR 2670).
        clauses: Clauses::both("5.1", "5.1"),
        applies: Applies::Always,
        check: Check::Implemented(page_tree_holds_a_page_it_counts),
    },
    Requirement {
        id: "logical-structure/content-items-find-their-elements-through-the-parent-tree",
        asks: "In a document with a structure tree, every page, stream and object holding a \
               structure element's content item shall state its key in the parent tree, and the \
               entry under that key shall name an element claiming the item.",
        // Neither part states this: section 5.1 binds it, through ISO 32000-2 §14.7.5.4 and Table
        // 359 (ISO 32000-1 section 14.7.4.4 in the same words for part 2). Cited there rather than at
        // ISO 19005-2 section 6.7.3.3, whose structure hierarchy binds Level A alone, because the
        // base standard binds every file that has a structure tree (`doc/adr/2673`).
        clauses: Clauses::both("5.1", "5.1"),
        applies: Applies::Always,
        check: Check::Implemented(parent_tree::content_items_find_their_elements),
    },
    Requirement {
        id: "file-structure/bound-names-are-valid-utf8",
        asks: "Font names, the colourant names of Separation and DeviceN colour spaces, and \
               structure type names shall be valid UTF-8 once their number-sign escapes are \
               expanded.",
        clauses: Clauses::both("6.1.8", "6.1.7"),
        applies: Applies::Always,
        check: Check::Implemented(bound_names_are_valid_utf8),
    },
    Requirement {
        id: "file-structure/indirect-object-syntax",
        asks: "An indirect object's number and generation, and its generation and the obj \
               keyword, shall each be separated by a single white-space character; its object \
               number and its endobj keyword shall each be preceded by an end-of-line marker, \
               and its obj and endobj keywords each followed by one.",
        clauses: Clauses::both("6.1.9", "6.1.8"),
        applies: Applies::Always,
        check: Check::Implemented(indirect_object_syntax),
    },
    Requirement {
        id: "file-structure/inline-image-filters",
        asks: "An inline image's F entry shall not name LZW, Crypt, or any filter outside the \
               set the base standard allows an inline image.",
        clauses: Clauses::both("6.1.10", "6.1.9"),
        applies: Applies::Always,
        check: Check::Implemented(inline_image_filters),
    },
    Requirement {
        id: "file-structure/linearization-permitted",
        asks: "Linearization shall be permitted, and a processor should ignore any \
               linearization information the file carries.",
        clauses: Clauses::both("6.1.11", "6.1.10"),
        applies: Applies::Always,
        check: Check::Processor(
            "the only `shall` here is addressed to whoever judges the file — linearization is \
             permitted, so a validator that reported a linearized file would itself be wrong — \
             and the rest of the subclause is a recommendation to a processor. Carried as a row \
             because a permission the standard states explicitly is a thing this table can be \
             *checked against*, and silence here would read as an unexamined subclause",
        ),
    },
    Requirement {
        id: "implementation-limits/integer-values",
        asks: "No integer in the file shall be greater than 2147483647 or less than -2147483648.",
        clauses: Clauses::only_two("6.1.13"),
        applies: Applies::Always,
        check: Check::Implemented(integer_values),
    },
    Requirement {
        id: "implementation-limits/real-values",
        asks: "No real number in the file shall lie outside ±3.403×10^38, nor be nearer to zero \
               than ±1.175×10^-38.",
        clauses: Clauses::only_two("6.1.13"),
        applies: Applies::Always,
        check: Check::Implemented(real_values),
    },
    Requirement {
        id: "implementation-limits/string-lengths",
        asks: "No string in the file shall be longer than 32767 bytes.",
        clauses: Clauses::only_two("6.1.13"),
        applies: Applies::Always,
        check: Check::Implemented(string_lengths),
    },
    Requirement {
        id: "implementation-limits/name-lengths",
        asks: "No name in the file shall be longer than 127 bytes once its number-sign escapes \
               are expanded.",
        clauses: Clauses::only_two("6.1.13"),
        applies: Applies::Always,
        check: Check::Implemented(name_lengths),
    },
    Requirement {
        id: "implementation-limits/indirect-object-count",
        asks: "A file shall not contain more than 8388607 indirect objects.",
        clauses: Clauses::only_two("6.1.13"),
        applies: Applies::Always,
        check: Check::Implemented(indirect_object_count),
    },
    Requirement {
        id: "implementation-limits/devicen-colourants",
        asks: "A DeviceN colour space shall not have more than 32 colourants.",
        clauses: Clauses::only_two("6.1.13"),
        applies: Applies::Always,
        check: Check::Implemented(devicen_colourants),
    },
    Requirement {
        id: "implementation-limits/page-boundary-sizes",
        asks: "Every page boundary shall measure at least 3 and at most 14400 units in each \
               direction.",
        clauses: Clauses::only_two("6.1.13"),
        applies: Applies::Always,
        check: Check::Implemented(page_boundary_sizes),
    },
    Requirement {
        id: "implementation-limits/character-identifiers",
        asks: "No CID in the file shall be greater than 65535.",
        clauses: Clauses::only_two("6.1.13"),
        applies: Applies::Always,
        check: Check::Implemented(character_identifiers),
    },
    Requirement {
        id: "implementation-limits/graphics-state-nesting",
        asks: "A file shall not nest q and Q pairs more than 28 levels deep.",
        clauses: Clauses::only_two("6.1.13"),
        applies: Applies::Always,
        check: Check::Implemented(graphics_state_nesting),
    },
    Requirement {
        id: "implementation-limits/values-written-in-content-streams",
        asks: "The limits on integers, real numbers, strings and names shall hold for the values \
               written inside content streams as well as for the file's objects.",
        clauses: Clauses::only_two("6.1.13"),
        applies: Applies::Always,
        check: Check::Implemented(values_written_in_content_streams),
    },
];

/// ISO 19005-2 section 6.1.3, ISO 19005-4 section 6.1.3.
///
/// Encryption is ISO 32000-2 §7.6.1's, stated by the trailer's `Encrypt` entry.
fn no_encryption(exam: &Examination<'_>, findings: &mut Findings) {
    // What the reader repaired here is read from its log (ADR 3477), beside the bytes.
    crate::repairs::record_logged(exam, "file-structure/no-encryption", findings);
    let document = exam.document;
    if document.trailer().get("Encrypt").is_some() {
        findings.record(
            Where::file().named("Encrypt"),
            "the trailer states an Encrypt key",
        );
    }
}

/// ISO 19005-2 section 6.1.2, ISO 19005-4 section 6.1.2.
///
/// Three separate requirements in one clause, and each is checked: the header is at byte zero,
/// it states the version its part admits — `1.0` to `1.7` for part 2, `2.0` to `2.9` for part 4
/// — and a comment of at least four bytes above 127 follows it, which is what marks the file as
/// binary to the tools that copy it.
///
/// **The version digit differs by part**, which is why this predicate reads `Examination::target`:
/// a file whose header says `%PDF-1.7` fails a PDF/A-4 check and passes a PDF/A-2 one, and a
/// predicate that accepted either would under-report both.
///
/// The header is the one ISO 32000-2 §7.5.2 describes.
fn file_header(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let target = exam.target;
    let head = document.bytes().read(0..1024);
    let Some(marker) = head.get(..5) else {
        findings.record(Where::file(), "the file is too short to carry a header");
        return;
    };
    if marker != b"%PDF-" {
        findings.record(
            Where::file(),
            "the file does not begin with a header at byte zero",
        );
        return;
    }
    // The digit each part admits, which is why this predicate needs the target: ISO 19005-2 section
    // 6.1.2 admits 1.0 to 1.7 and ISO 19005-4 section 6.1.2 admits 2.0 to 2.9, and a header stating
    // the other part's version is a failure rather than a curiosity.
    let (major, top) = match target.part() {
        Part::Two => (b'1', b'7'),
        Part::Four => (b'2', b'9'),
    };
    let version = head.get(5..8).unwrap_or_default();
    let shaped = matches!(version, [stated, b'.', minor]
        if *stated == major && minor.is_ascii_digit() && *minor <= top);
    if !shaped {
        findings.record(
            Where::file().named(String::from_utf8_lossy(version).into_owned()),
            "the header does not state a version this part admits",
        );
    }
    // **Both clauses say "followed by a single EOL marker", and the word doing the work is
    // "single".** The version is three characters and the next byte is the marker: a fourth
    // digit, or a space before the line ends, is a header the clause does not admit even though
    // its first eight bytes are right.
    let Some(&byte) = head.get(8) else {
        findings.record(
            Where::file(),
            "the file ends before the header's end-of-line marker",
        );
        return;
    };
    if !is_end_of_line(byte) {
        findings.record(
            Where::file(),
            "the header is not followed immediately by a single end-of-line marker",
        );
        return;
    }
    // A carriage return and line feed together are one marker, not two.
    let marker = if head.get(8..10) == Some(b"\r\n".as_slice()) {
        2
    } else {
        1
    };
    // The binary comment: the clause has that marker "immediately followed by a % (25h)
    // character followed by at least four bytes" each above 127. Immediately, so the comment is
    // read at the byte the marker ends on rather than looked for further down the file.
    let after = head
        .get(8_usize.saturating_add(marker)..)
        .unwrap_or_default();
    let comment = after
        .split_first()
        .and_then(|(first, rest)| (*first == b'%').then_some(rest));
    let binary = comment
        .is_some_and(|bytes| bytes.len() >= 4 && bytes.iter().take(4).all(|byte| *byte > 127));
    if !binary {
        findings.record(
            Where::file(),
            "no comment of four bytes above 127 follows the header, so a tool copying this file \
             may treat it as text",
        );
    }
}

/// ISO 19005-4 section 6.1.3, through ISO 32000-2 §7.5.5.
///
/// Part 2 says the same thing in a NOTE rather than a requirement, which is why this binds part
/// 4 alone: a NOTE states no obligation, and a row that bound part 2 on one would be inventing a
/// rule.
///
/// The clause forbids data after the last end-of-file marker "as described in" §7.5.5, and that
/// clause places the marker:
///
/// > The last line of the file shall contain only the end-of-file marker, %%EOF.
///
/// So the file ends with the marker, or with the marker and the one end-of-line marker that ends
/// its line (§7.2.3: a CARRIAGE RETURN, a LINE FEED, or the two together). Anything else after it
/// — a second end-of-line marker, a space, a NUL, data of any length — is a line or a byte that is
/// not the marker, and a file that has no marker at its end has no last line that holds one. The
/// rule reads the end of the file itself, so how far past the marker the data runs does not
/// matter (ADR 3977).
fn nothing_after_the_end(exam: &Examination<'_>, findings: &mut Findings) {
    /// Every ending the clause admits, longest first only for legibility: each is tested whole.
    const ENDINGS: [&[u8]; 4] = [b"%%EOF\r\n", b"%%EOF\r", b"%%EOF\n", b"%%EOF"];
    let bytes = exam.document.bytes();
    let length = bytes.len();
    let tail = bytes.read(length.saturating_sub(ENDINGS[0].len())..length);
    if !ENDINGS.iter().any(|ending| tail.ends_with(ending)) {
        findings.record(
            Where::file(),
            "the file does not end with its end-of-file marker, alone or followed by one \
             end-of-line marker",
        );
    }
}

/// The fewest bytes ISO 32000-2 §7.5.5's Table 15 lets one half of a file identifier have.
const SHORTEST_IDENTIFIER: usize = 16;

/// ISO 19005-2 section 6.1.3, and ISO 19005-4 section 5.1 through ISO 32000-2 Table 15.
///
/// The value is ISO 32000-2 §14.4's file identifier, which that clause makes "an array of two
/// byte-strings".
///
/// # Why an empty identifier is a failure and not a curiosity
///
/// §14.4 states two `shall`s, and the second is the one an empty string breaks:
///
/// > The value of this entry shall be an array of two byte strings. The first byte string shall
/// > be a permanent identifier
///
/// Issue #328 (published on pdf-issues.pdfa.org) writes the rest as *based on the PDF file at
/// the time it was originally created and shall not change when the PDF file is updated*.
///
/// A zero-length string is a byte string, so the first sentence alone would admit `[<> <>]`. It
/// cannot be based on the PDF file, though — every file would produce it — so
/// the second sentence rules it out. The reading is stated here because it is a *derivation*
/// rather than a quotation: the clause never uses the word "empty".
///
/// # Which trailer, when a file has several
///
/// [`pdf_syntax::Document::trailer`] is the **merge** of every section on the `/Prev` chain,
/// which is right for a reader resolving `/Root` and wrong for this question. ISO 32000-1:2008,
/// 7.5.6 and ISO 32000-2 §7.5.6 both require each appended trailer to restate its predecessor's
/// entries itself —
///
/// > The added trailer shall contain all the entries except the Prev entry (if present) from the
/// > previous trailer, whether modified or not.
///
/// — so "the file trailer dictionary shall contain the ID keyword" is a question about the
/// newest section's own dictionary. The merge answers it wrongly in one direction only, and it
/// is the direction that matters: a file whose newest trailer states nothing and whose oldest
/// stated everything passes the merge and has broken the rule.
///
/// A **linearised** file is where the corpus finds one, and it is not an exotic case.
/// ISO 32000-1:2008, F.3.4 makes the first-page trailer the one `startxref` names and says a
/// reader "interprets the first-page cross-reference table as an update to an original document
/// that is indexed by the main cross-reference table"; its F.3.11 then says the main trailer
/// shall not contain any entries other than `Size` — a *shall* in that edition, and a *should*
/// in ISO 32000-2 §F.3.11, which changes nothing here because the argument needs only the
/// first sentence. So in a conforming linearised file the identifier is in the *first-page*
/// trailer, and a producer that leaves it only in the main one has written a file whose newest
/// trailer does not state it.
///
/// Where the chain cannot be read at all — a table [`pdf_syntax::xref::rebuild`] recovered by
/// scanning states no sections — the merge is used instead. That is deliberately the weaker
/// test: the alternative is to fail a document over a trailer this crate synthesised.
///
/// # What a stated value is, and how long
///
/// The entry is read as any other, through a reference where it is one: ISO 32000-2 §7.5.5's
/// Table 15 asks for direct objects only where the trailer states `/Encrypt`, which this part
/// forbids. A reference that reaches nothing states no identifier (§7.3.10).
///
/// ISO 32000-2 §7.5.5's Table 15 also states a length, which section 5.1 of ISO 19005-4 makes
/// binding and ISO 32000-1 does not state, so it is asked at part 4 alone:
///
/// > Each PDF file identifier byte-string shall have a minimum length of 16 bytes.
fn file_identifier(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let governing = stated_trailer(exam);
    let stated = document.get_key(&governing, "ID");
    if stated.is_null() {
        findings.record(Where::file().named("ID"), "the trailer states no ID");
        return;
    }
    let Some(parts) = stated.as_array().filter(|parts| parts.len() == 2) else {
        findings.record(
            Where::file().named("ID"),
            "the trailer's ID is not an array of two strings",
        );
        return;
    };
    let part_four = matches!(exam.target, crate::Target::Four(_));
    for part in parts {
        match document.resolve(part).as_string() {
            None => findings.record(
                Where::file().named("ID"),
                "one half of the trailer's ID is not a byte string",
            ),
            Some([]) => findings.record(
                Where::file().named("ID"),
                "one half of the trailer's ID is empty, so it identifies no contents",
            ),
            Some(half) if part_four && half.len() < SHORTEST_IDENTIFIER => findings.record(
                Where::file().named("ID"),
                format!(
                    "one half of the trailer's ID is {} bytes long, where the base standard asks \
                     for {SHORTEST_IDENTIFIER}",
                    half.len()
                ),
            ),
            Some(_) => {}
        }
    }
}

/// ISO 19005-4 section 6.1.3.
///
/// **A prohibition with one exception, and the exception is the reason the rule is worth
/// stating.** ISO 32000-2 §14.3.3 deprecates the document information dictionary in favour of
/// XMP metadata, and part 4 makes that deprecation binding — except where a `/PieceInfo` entry
/// in the catalog needs it, which is the one case the clause carves out.
fn document_information_dictionary_needs_piece_info(
    exam: &Examination<'_>,
    findings: &mut Findings,
) {
    let document = exam.document;
    if !states(document, document.trailer(), "Info") {
        return;
    }
    let carries_piece_info = document
        .catalog()
        .is_ok_and(|catalog| states(document, &catalog, "PieceInfo"));
    if !carries_piece_info {
        findings.record(
            Where::file().named("Info"),
            "the trailer states an Info key and the document catalog states no PieceInfo entry",
        );
    }
}

/// ISO 19005-4 section 6.1.3.
///
/// The second half of the same clause, and a separate row because it binds a different document:
/// this one fails where the first passes, a file whose `/PieceInfo` earns it an information
/// dictionary but which then fills that dictionary with more than the clause allows.
fn document_information_dictionary_holds_only_a_modification_date(
    exam: &Examination<'_>,
    findings: &mut Findings,
) {
    let document = exam.document;
    let Object::Dictionary(info) = document.get_key(document.trailer(), "Info") else {
        return;
    };
    for name in stated_keys(document, &info) {
        if name != "ModDate" {
            findings.record(
                Where::file().named(name),
                "the document information dictionary states an entry other than ModDate",
            );
        }
    }
}

/// Every filter name a stream states, however the entry is written.
///
/// ISO 32000-2 §7.4.1 lets the entry be one name or an array of them, applied in order, so a
/// rule about which filters may appear has to read every element rather than the first.
fn filters(document: &Document, stream: &Stream) -> Vec<String> {
    let named = |object: &Object| {
        object
            .as_name()
            .map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned())
    };
    match document.get_key(&stream.dict, "Filter") {
        Object::Array(chain) => chain
            .iter()
            .filter_map(|entry| named(&document.resolve(entry)))
            .collect(),
        object => named(&object).into_iter().collect(),
    }
}

/// ISO 32000-2 §7.4's Table 6, the ten filters a stream may name.
///
/// Held as the standard prints it rather than as the set this tree can decode, because the rule
/// is about what a *file* may state: a filter outside the table is forbidden whether or not
/// anybody could have read it.
const STANDARD_FILTERS: &[&str] = &[
    "ASCIIHexDecode",
    "ASCII85Decode",
    "LZWDecode",
    "FlateDecode",
    "RunLengthDecode",
    "CCITTFaxDecode",
    "JBIG2Decode",
    "DCTDecode",
    "JPXDecode",
    "Crypt",
];

/// Whether `name` is one of the filters ISO 19005-2 section 6.1.7.2 and ISO 19005-4 section
/// 6.1.6.2 admit: ISO 32000-2 §7.4's standard filters, as the standard prints them.
///
/// The converter asks it of a font program's filters, to know which programs it writes absent
/// before the validator's findings reach the font routes.
#[must_use]
pub fn is_standard_filter(name: &str) -> bool {
    STANDARD_FILTERS.contains(&name)
}

/// Walks every stream the cross-reference table reaches.
///
/// Bounded by that table rather than by a traversal of the page tree, and deliberately: both parts
/// exempt an indirect object no cross-reference section names — ISO 19005-2 section 6.1.4 and ISO
/// 19005-4 section 6.1.4 — so what this iterates is exactly the population the requirements bind.
fn for_each_stream(exam: &Examination<'_>, mut visit: impl FnMut(ObjectId, &Stream)) {
    for (id, object) in exam.objects() {
        if let Object::Stream(stream) = object {
            visit(*id, stream);
        }
    }
}

/// ISO 19005-2 section 6.1.7.2, ISO 19005-4 section 6.1.6.2.
fn no_lzw_filter(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_stream(exam, |id, stream| {
        for name in filters(document, stream) {
            if name == "LZWDecode" || name == "LZW" {
                findings.record(
                    Where::object(id).named(name),
                    "a stream uses the LZWDecode filter",
                );
            }
        }
    });
}

/// ISO 19005-2 section 5.1, ISO 19005-4 section 5.1, through ISO 32000-2 §7.4.2 and §7.4.3.
fn ascii_data_ends_at_its_end_of_data_marker(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_stream(exam, |id, stream| {
        if let Some(stage) = ascii_stage_cut_short(document, stream) {
            findings.record(
                Where::object(id).named(stage),
                "a stream's ASCII-armoured data ends before its end-of-data marker",
            );
        }
    });
}

/// The `ASCIIHexDecode` or `ASCII85Decode` stage of a stream's filter chain whose data ends before
/// that filter's end-of-data marker, by the name the stream states it under.
///
/// The chain is decoded stage by stage in front of the last ASCII stage, because a stage behind
/// another one reads what that one produced; nothing past it is decoded, and nothing past an image
/// codec, whose bytes this tree does not decode as a chain. A stage in front of it that refuses, or
/// whose own bytes are in doubt, answers `None`: the cut is then that stage's, or the bytes the
/// ASCII stage met were not the file's. A stream whose data lives outside the file or did not
/// decrypt is not judged either. So the answer is the stage's own [`Damage::Truncated`] over bytes
/// the file states — §7.4.3's `~>` end-of-data marker missing — and the converter asks this same
/// question of the same stream (ADR 3462).
///
/// [`Damage::Truncated`]: pdf_syntax::filter::Damage::Truncated
#[must_use]
pub fn ascii_stage_cut_short(document: &Document, stream: &Stream) -> Option<String> {
    let names = filters(document, stream);
    let through_the_last = names
        .iter()
        .rposition(|name| is_ascii_stage(name))?
        .saturating_add(1);
    if stream.decryption_failed || document.is_external(stream) {
        return None;
    }
    let mut data: std::sync::Arc<[u8]> = stream.data.to_arc();
    // One budget across the chain's stages, as the reader's own chain spends it (ADR 3949).
    let mut budget = pdf_syntax::filter::ChainBudget::new(document.limits());
    for (index, name) in names.iter().enumerate().take(through_the_last) {
        if pdf_syntax::filter::is_image_codec(name.as_bytes()) {
            return None;
        }
        let parms = match document.get_key(&stream.dict, "DecodeParms") {
            Object::Array(list) => list
                .get(index)
                .map(|entry| document.resolve(entry))
                .and_then(|entry| entry.as_dict().cloned()),
            Object::Dictionary(parameters) => Some(parameters),
            _ => None,
        };
        let stage = budget
            .decode_stage(name.as_bytes(), &data, parms.as_ref())
            .ok()?;
        match stage.damage {
            Some(pdf_syntax::filter::Damage::Truncated) if is_ascii_stage(name) => {
                return Some(name.clone());
            }
            Some(damage) if damage.questions_the_bytes() => return None,
            _ => data = stage.data,
        }
    }
    None
}

/// Whether a filter name is §7.4.2's or §7.4.3's, under either spelling Table 6 gives it.
fn is_ascii_stage(name: &str) -> bool {
    matches!(name, "ASCIIHexDecode" | "AHx" | "ASCII85Decode" | "A85")
}

/// ISO 19005-2 section 6.1.7.2, ISO 19005-4 section 6.1.6.2.
///
/// A separate row from the `LZWDecode` one because the two sentences forbid different things:
/// `LZWDecode` *is* one of Table 6's filters and is banned by name, while this bans everything
/// the table never listed. A document can fail either without failing the other.
fn stream_filters_are_standard(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_stream(exam, |id, stream| {
        for name in filters(document, stream) {
            if !STANDARD_FILTERS.contains(&name.as_str()) {
                findings.record(
                    Where::object(id).named(name),
                    "a stream names a filter the base standard does not define",
                );
            }
        }
    });
    // An object the reader could not parse is §7.3.10's null to every row that reads objects, so
    // a filter its stream dictionary names would reach section 5.1's repair alone. The filter is
    // still the file's, written in its bytes, and this row reads it there as section 6.1.7.1's
    // rows read the stream keywords (`doc/adr/6871`).
    exam.read_whole();
    for repair in crate::repairs::placed_at_the_value(document) {
        let Site::Object(id) = repair.at else {
            continue;
        };
        if repair.class.name != OBJECT_UNPARSABLE.name {
            continue;
        }
        for name in filters_the_bytes_name(document, id) {
            if !STANDARD_FILTERS.contains(&name.as_str()) {
                findings.record(
                    Where::object(id).named(name),
                    "an object that does not parse names, in its stream dictionary's bytes, a \
                     filter the base standard does not define",
                );
            }
        }
    }
}

/// The filters an indirect object's bytes name under `/Filter` before its `stream` keyword, read
/// token by token from its offset: what the stream dictionary of an object that does not parse
/// states, which no parsed object carries.
///
/// A name is taken as the value where it follows the key, and an array's names up to its close.
/// The lexer reads past a delimiter that closes nothing (§7.2.3) as a one-byte keyword, so the
/// damage that stopped the parser does not stop this reading.
fn filters_the_bytes_name(document: &Document, id: ObjectId) -> Vec<String> {
    let Some(Location::Offset(start)) = document.xref().location(id.number) else {
        return Vec::new();
    };
    let head = document
        .bytes()
        .read(start..start.saturating_add(WIDE_STREAM_HEADER_WINDOW));
    let mut lexer = Lexer::new(&head);
    let opened = matches!(lexer.next_token(), Some(Token::Integer(stated)) if stated == i64::from(id.number))
        && matches!(lexer.next_token(), Some(Token::Integer(_)))
        && lexer.next_token() == Some(Token::Keyword(b"obj"));
    if !opened {
        return Vec::new();
    }
    let named = |name: &[u8]| String::from_utf8_lossy(name).into_owned();
    let mut found = Vec::new();
    while let Some(token) = lexer.next_token() {
        match token {
            Token::Keyword(b"stream" | b"endobj") => break,
            Token::Name(key) if key == b"Filter" => match lexer.next_token() {
                Some(Token::Name(name)) => found.push(named(&name)),
                Some(Token::ArrayOpen) => {
                    while let Some(Token::Name(name)) = lexer.next_token() {
                        found.push(named(&name));
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
    found
}

/// ISO 19005-2 section 6.1.7.2, ISO 19005-4 section 6.1.6.2.
///
/// The `Crypt` filter is permitted, and only in the one form that decrypts nothing: both parts
/// require the `Name` of its decode parameters to be `Identity`. A stream that states `Crypt`
/// with no decode parameters at all takes ISO 32000-2 §7.4.10's default, which is `Identity`,
/// so the absence is a pass rather than a failure.
fn crypt_filter_is_identity(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_stream(exam, |id, stream| {
        let names = filters(document, stream);
        let Some(position) = names.iter().position(|name| name == "Crypt") else {
            return;
        };
        // §7.4.1 pairs `/DecodeParms` with `/Filter` element by element where both are arrays,
        // and one dictionary with one name.
        let parameters = match document.get_key(&stream.dict, "DecodeParms") {
            Object::Array(list) => list.get(position).map(|entry| document.resolve(entry)),
            object => Some(object),
        };
        let stated = parameters
            .as_ref()
            .and_then(Object::as_dict)
            .map(|dict| document.get_key(dict, "Name"));
        let identity = match stated {
            // No decode parameters, or none naming a filter: §7.4.10 makes `Identity` the
            // default, so silence here is the conforming case rather than an unknown one.
            None | Some(Object::Null) => true,
            Some(parameter) => parameter
                .as_name()
                .is_some_and(|name| name.as_bytes() == b"Identity"),
        };
        if !identity {
            findings.record(
                Where::object(id).named("Crypt"),
                "a stream uses the Crypt filter with decode parameters that name something other \
                 than Identity",
            );
        }
    });
}

/// ISO 19005-2 section 6.1.7.1, ISO 19005-4 section 6.1.6.1.
///
/// **Four key names for three keys, and the fourth is the part's own misprint.** Both parts
/// forbid the *presence* of the keys they list, and the third name they list is spelled
/// `FDecodeParams`, which names nothing in ISO 32000: §7.3.8.2's Table 5 spells it
/// `FDecodeParms`, and both parts' section 5.1 makes the base standard what a conforming file is
/// read against. So a stream stating `FDecodeParms` is stating the key the part means — the one
/// carrying the decode parameters for data outside the file — and its presence is what the
/// requirement forbids, on the requirement's own NOTE saying the listed keys point at external
/// data. A stream stating the part's literal spelling is reported as well, because the part
/// forbids that name as it is written; Table 5 gives it no meaning, so its only cost is its
/// presence, which is the thing this rule is about. `doc/adr/1199`.
fn no_external_stream_data(exam: &Examination<'_>, findings: &mut Findings) {
    for_each_stream(exam, |id, stream| {
        for key in EXTERNAL_DATA_KEYS {
            if states(exam.document, &stream.dict, key) {
                findings.record(
                    Where::object(id).named(key),
                    "a stream dictionary points at data outside the file",
                );
            }
        }
    });
}

/// The stream dictionary keys ISO 19005-2 section 6.1.7.1 and ISO 19005-4 section 6.1.6.1 forbid.
///
/// Public because a converter's answer to the requirement has to act at exactly the keys the
/// requirement is failed on, and a second list there would be a second reading of one sentence.
/// `no_external_stream_data` is where the fourth name comes from.
pub const EXTERNAL_DATA_KEYS: [&str; 4] = ["F", "FFilter", "FDecodeParms", "FDecodeParams"];

/// ISO 19005-2 section 6.1.7.1, ISO 19005-4 section 6.1.6.1.
///
/// **A bytes rule.** Both clauses tie Length to bytes in the file: those following the LINE FEED
/// after the `stream` keyword and preceding the end-of-line marker before `endstream`. So the
/// bytes standing at the stated end are an end-of-line marker and then the keyword, and nothing
/// else. The data `pdf_syntax` handed back cannot answer that: for viewing, the parser confirms a
/// stated length wherever `endstream` follows it after any whitespace, so a Length that counts the
/// end-of-line marker, or stops short of blanks the data ends with, or leaves a second marker
/// uncounted, reads the same as a right one (ADR 3978).
///
/// A CARRIAGE RETURN the Length counts, followed by a LINE FEED and the keyword, is read as data
/// ending in that byte and the LINE FEED as the marker: ISO 32000-2 §7.3.8.1 has the stream
/// dictionary specify "the exact number of bytes", and the stated count is the only witness of
/// where binary data ends.
///
/// Where the bytes cannot be read — the object is not at an offset the cross-reference table
/// gives, its dictionary runs past [`WIDE_STREAM_HEADER_WINDOW`], or no LINE FEED follows the
/// keyword to count from — the entry is held to the data the parser read instead, which is the
/// most that can be asked of it there.
///
/// Skipped where the file is encrypted, because a decrypted stream is not the length its bytes
/// were, and an encrypted file has already failed section 6.1.3.
fn stream_length_matches_the_data(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    if document.trailer().get("Encrypt").is_some() {
        return;
    }
    for_each_stream(exam, |id, stream| {
        let Some(stated) = document.get_key(&stream.dict, "Length").as_integer() else {
            return;
        };
        let place = || Where::object(id).named("Length");
        let Some(data_from) = stream_data_start(document, id) else {
            let actual = i64::try_from(stream.data.len()).unwrap_or(i64::MAX);
            if stated != actual {
                findings.record(
                    place(),
                    format!("a stream states a Length of {stated} and carries {actual} bytes"),
                );
            }
            return;
        };
        let Ok(count) = usize::try_from(stated) else {
            findings.record(place(), format!("a stream states a Length of {stated}"));
            return;
        };
        let at = data_from.saturating_add(count);
        let after = document
            .bytes()
            .read(at..at.saturating_add(STATED_END.len()));
        let ends = [&b"\r\nendstream"[..], b"\nendstream", b"\rendstream"]
            .iter()
            .any(|ending| after.starts_with(ending));
        if !ends {
            findings.record(
                place(),
                format!(
                    "a stream states a Length of {stated}, and the bytes after that many are not \
                     an end-of-line marker and the endstream keyword"
                ),
            );
        }
    });
}

/// The longest run of bytes [`stream_length_matches_the_data`] admits at a stream's stated end.
const STATED_END: &[u8] = b"\r\nendstream";

/// Where a stream object's data begins in the file: just after the LINE FEED that follows its
/// `stream` keyword, alone or after a CARRIAGE RETURN.
///
/// `None` where [`stream_keyword_end`] cannot find the keyword, and where no LINE FEED follows
/// it — a keyword followed by a CARRIAGE RETURN alone or by a space, which section 6.1.7.1's
/// other sentence and ISO 32000-2 §7.3.8.1 forbid, leaves no LINE FEED for Length to count from.
fn stream_data_start(document: &Document, id: ObjectId) -> Option<usize> {
    let Some(Location::Offset(start)) = document.xref().location(id.number) else {
        return None;
    };
    let opens = stream_keyword_end(document, start, id)?;
    let follows = document.bytes().read(opens..opens.saturating_add(2));
    match (follows.first(), follows.get(1)) {
        (Some(b'\n'), _) => Some(opens.saturating_add(1)),
        (Some(b'\r'), Some(b'\n')) => Some(opens.saturating_add(2)),
        _ => None,
    }
}

/// How many bytes are read at a stream object's header, looking for its `stream` keyword.
///
/// A stream dictionary is a few dozen bytes in almost every file, so the narrow window is what
/// is paid for nearly all of them; [`WIDE_STREAM_HEADER_WINDOW`] is tried only where the narrow
/// one did not reach the keyword, which keeps the common case one small read.
const STREAM_HEADER_WINDOW: usize = 512;

/// The same, for the stream dictionary the narrow window did not get to the end of.
///
/// A dictionary longer than this — a cross-reference stream with a long `/Index`, say — is left
/// unjudged rather than judged on bytes that are not its keyword's.
const WIDE_STREAM_HEADER_WINDOW: usize = 8192;

/// How many bytes are read at the end of a stream's data, looking for `endstream`.
///
/// §7.3.8 puts an end-of-line marker between the data and the keyword and nothing else, so the
/// keyword stands within two bytes of the data's end in a well-formed file and within a handful
/// in the malformed ones this rule exists to catch.
const ENDSTREAM_WINDOW: usize = 64;

/// ISO 19005-2 section 6.1.7.1.
///
/// **A bytes rule, like [`indirect_object_syntax`], and for the same reason**: the same document
/// written with a space where §7.3.8 requires an end-of-line marker parses to exactly the same
/// objects, so nothing in the object model can answer it. What makes it answerable is that
/// `pdf_syntax` keeps the file's bytes and the cross-reference table says where each object
/// begins — the two keywords are then found by lexing the dictionary through to `stream`, and by
/// stepping over the data `pdf_syntax` took to reach `endstream`.
///
/// Part 4 dropped both sentences, which is why the row that names this is [`Clauses::only_two`].
///
/// # Why an encrypted file is skipped
///
/// Its streams are decrypted before this crate sees them and are not the length their bytes
/// were, so stepping over the data would land in the wrong place. Such a file has already failed
/// Section 6.1.3, and the same reasoning skips [`stream_length_matches_the_data`].
///
/// # Where it stays silent
///
/// An object the cross-reference table places somewhere its header is not; a dictionary longer
/// than [`WIDE_STREAM_HEADER_WINDOW`]; a stream whose `endstream` is not within
/// [`ENDSTREAM_WINDOW`] of where the data ended. Each of those is a fact this rule could not read
/// rather than one it read as passing — the direction of error this crate keeps everywhere.
fn stream_keyword_line_endings(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    if document.trailer().get("Encrypt").is_some() {
        return;
    }
    for (id, object) in exam.objects() {
        let Object::Stream(stream) = object else {
            continue;
        };
        let Some(Location::Offset(start)) = document.xref().location(id.number) else {
            continue;
        };
        let Some(opens) = stream_keyword_end(document, start, *id) else {
            continue;
        };
        let follows = document.bytes().read(opens..opens.saturating_add(2));
        let opened = match (follows.first(), follows.get(1)) {
            (Some(b'\n'), _) | (Some(b'\r'), Some(b'\n')) => true,
            // No bytes at all is the file ending at the keyword, which says nothing this rule
            // can report: there is no data and no `endstream` either.
            (None, _) => continue,
            _ => false,
        };
        if !opened {
            findings.record(
                Where::object(*id),
                "a stream keyword is followed by neither a carriage return and line feed nor a \
                 single line feed",
            );
        }
        let ends = opens.saturating_add(stream.data.len());
        // One byte earlier, so that the byte before a keyword standing exactly at the data's end
        // is in the window; the search then starts one in, which is why no match can be the
        // data's own last bytes rather than the keyword.
        let tail = document
            .bytes()
            .read(ends.saturating_sub(1)..ends.saturating_add(ENDSTREAM_WINDOW));
        let Some(after) = tail.get(1..) else {
            continue;
        };
        let Some(at) = after.windows(9).position(|word| word == b"endstream") else {
            continue;
        };
        if !tail.get(at).copied().is_some_and(is_end_of_line) {
            findings.record(
                Where::object(*id),
                "an endstream keyword is not preceded by an end-of-line marker",
            );
        }
    }
}

/// Where one stream object's `stream` keyword ends, found by lexing from the object's header.
///
/// `None` where the offset does not lead to this object's header, or where the dictionary did
/// not finish inside the widest window — the same discipline as [`object_header`], which returns
/// false rather than report on bytes that are not the object's.
fn stream_keyword_end(document: &Document, start: usize, id: ObjectId) -> Option<usize> {
    for window in [STREAM_HEADER_WINDOW, WIDE_STREAM_HEADER_WINDOW] {
        let head = document.bytes().read(start..start.saturating_add(window));
        let mut lexer = Lexer::new(&head);
        let Some(Token::Integer(stated)) = lexer.next_token() else {
            return None;
        };
        if stated != i64::from(id.number) {
            return None;
        }
        let Some(Token::Integer(_)) = lexer.next_token() else {
            return None;
        };
        let Some(Token::Keyword(b"obj")) = lexer.next_token() else {
            return None;
        };
        // Every token of the dictionary is stepped over rather than skipped by scanning for the
        // word, because a literal string may spell `stream` and a name may be `/stream`.
        // `true`, `false` and `null` arrive here as keywords too, so only the one keyword ends
        // the search.
        while let Some(token) = lexer.next_token() {
            if token == Token::Keyword(b"stream") {
                return Some(start.saturating_add(lexer.position()));
            }
        }
    }
    None
}

/// ISO 19005-2 section 6.1.12, ISO 19005-4 section 6.1.11.
fn permissions_dictionary_keys(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let Ok(catalog) = document.catalog() else {
        return;
    };
    let Object::Dictionary(permissions) = document.get_key(&catalog, "Perms") else {
        return;
    };
    for name in stated_keys(document, &permissions) {
        if name != "UR3" && name != "DocMDP" {
            findings.record(
                Where::file().named(name),
                "a permissions dictionary states a key other than UR3 and DocMDP",
            );
        }
    }
}

/// ISO 19005-4 section 6.1.12.
///
/// ISO 32000-2 §7.5.2 lets a catalog's `/Version` override the header's version, and Table 29 makes
/// it a name; part 4 pins the shape of that name to the version it admits, which is what the
/// header's own rule does for the header. Part 2 states no such clause — its section 6.1.12 is the
/// permissions one — so this binds part 4 alone.
///
/// The value is compared after `#`-escapes are expanded, because `pdf_syntax` stores a name
/// decoded and because that is what the name *is*: `/#32#2E#30` and `/2.0` are the same name
/// written two ways, and the clause is about the characters of the value rather than about how a
/// producer chose to spell them.
fn catalog_version_key(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let Ok(catalog) = document.catalog() else {
        return;
    };
    let stated = document.get_key(&catalog, "Version");
    if stated.is_null() {
        return;
    }
    let Some(name) = stated.as_name() else {
        findings.record(
            Where::file().named("Version"),
            "the document catalog's Version is not a name",
        );
        return;
    };
    let shaped = matches!(name.as_bytes(), [b'2', b'.', digit] if digit.is_ascii_digit());
    if !shaped {
        findings.record(
            Where::file().named(shortened(name.as_bytes())),
            "the document catalog's Version is not a 2, a full stop and one decimal digit",
        );
    }
}

/// ISO 19005-2 section 6.1.12.
///
/// **Part 4 could not have kept this sentence, and the reason is worth knowing rather than
/// treating as an omission.** ISO 32000-2's Table 256 has dropped `DigestLocation` and
/// `DigestValue` from the signature reference dictionary altogether — so there is nothing left
/// there to forbid — and it has gone the other way on the third, making `DigestMethod`
/// "(Required)" with the note that it "was also corrected to be required as no default value is
/// defined". A part 4 rule forbidding it would contradict its own base standard. So this binds
/// part 2 alone, where ISO 32000-1's Table 253 is what the clause is written against.
fn document_signature_states_no_digest(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let Ok(catalog) = document.catalog() else {
        return;
    };
    let Object::Dictionary(permissions) = document.get_key(&catalog, "Perms") else {
        return;
    };
    let Object::Dictionary(signature) = document.get_key(&permissions, "DocMDP") else {
        return;
    };
    // §12.8.1's Table 255 makes the signature's `/Reference` an array of signature reference
    // dictionaries, which is where the three forbidden keys would stand.
    let listed = document.get_key(&signature, "Reference");
    let Some(references) = listed.as_array() else {
        return;
    };
    for entry in references {
        let resolved = document.resolve(entry);
        let Some(reference) = resolved.as_dict() else {
            continue;
        };
        for key in ["DigestLocation", "DigestMethod", "DigestValue"] {
            if states(document, reference, key) {
                findings.record(
                    Where::file().named(key),
                    "a signature reference dictionary of the DocMDP signature states a digest \
                     entry this part forbids",
                );
            }
        }
    }
}

/// How deep a value is followed when a rule looks inside every object in the file.
///
/// A document controls how deeply its own arrays and dictionaries nest, so the descent is
/// bounded rather than trusted — and the bound is the one the parser already applied when it
/// built the objects, one level past it so that the object itself counts. Nothing the parser
/// accepted lies beyond it, so ISO 19005-2 section 6.1.13's limits reach every value the file
/// holds, at whatever depth, and no value is passed for being too deep to look at (ADR 3980).
fn value_depth_bound(document: &Document) -> u32 {
    u32::try_from(document.limits().max_depth)
        .unwrap_or(u32::MAX)
        .saturating_add(1)
}

/// Visits every value inside one object, saying which dictionary key it was found under.
///
/// The key is what several of section 6.1.13's limits need — a name is as much a name for being a
/// dictionary's key as for being its value — and it is `None` for an array's element and for the
/// object handed in.
fn for_each_value(
    object: &Object,
    depth: u32,
    bound: u32,
    visit: &mut impl FnMut(Option<&Name>, &Object),
) {
    if depth == 0 {
        visit(None, object);
    }
    if depth >= bound {
        return;
    }
    let deeper = depth.saturating_add(1);
    match object {
        Object::Array(items) => {
            for item in items.iter() {
                visit(None, item);
                for_each_value(item, deeper, bound, visit);
            }
        }
        Object::Dictionary(dict) => {
            for (key, value) in dict.iter() {
                visit(Some(key), value);
                for_each_value(value, deeper, bound, visit);
            }
        }
        Object::Stream(stream) => {
            for (key, value) in stream.dict.iter() {
                visit(Some(key), value);
                for_each_value(value, deeper, bound, visit);
            }
        }
        _ => {}
    }
}

/// Runs `visit` over every value of every object a cross-reference section names, and of every
/// trailer the file states, each with where a finding about it is placed.
///
/// A trailer dictionary (ISO 32000-2 §7.5.5) is no indirect object, so the first population has
/// none of them, and the limits are stated of the file. A cross-reference stream's dictionary
/// (§7.5.8) is that stream's own, and is read with the trailers only where no section names the
/// stream.
fn for_each_object_value(
    exam: &Examination<'_>,
    mut visit: impl FnMut(&Where, Option<&Name>, &Object),
) {
    let bound = value_depth_bound(exam.document);
    for (id, object) in exam.objects() {
        let place = Where::object(*id);
        for_each_value(object, 0, bound, &mut |key, value| {
            visit(&place, key, value);
        });
    }
    for section in trailers_of_no_object(exam) {
        let trailer = Object::Dictionary(section.trailer.clone());
        for_each_value(&trailer, 0, bound, &mut |key, value| {
            visit(&Where::file(), key, value);
        });
    }
}

/// The sections whose trailer no object of the population holds: every classic one, and a
/// cross-reference stream no section names.
fn trailers_of_no_object<'e>(
    exam: &'e Examination<'_>,
) -> impl Iterator<Item = &'e pdf_syntax::xref::SectionRecord> {
    let mut placed = None;
    exam.sections().iter().filter(move |section| {
        section.classic
            || !placed
                .get_or_insert_with(|| {
                    exam.placed_objects()
                        .iter()
                        .map(|(at, _)| *at)
                        .collect::<std::collections::BTreeSet<_>>()
                })
                .contains(&section.offset)
    })
}

/// What a report prints for a value that made a document fail a limit.
///
/// Truncated, because the values these limits catch are long by definition: naming a
/// thirty-two-thousand-byte string in full would put the document's own payload in the report.
fn shortened(bytes: &[u8]) -> String {
    const MOST: usize = 48;
    let head = bytes.get(..MOST).unwrap_or(bytes);
    let text = String::from_utf8_lossy(head).into_owned();
    if bytes.len() > MOST {
        format!("{text}… ({} bytes)", bytes.len())
    } else {
        text
    }
}

/// The largest integer ISO 19005-2 section 6.1.13 admits.
const LARGEST_INTEGER: i64 = 2_147_483_647;
/// The smallest integer ISO 19005-2 section 6.1.13 admits.
const SMALLEST_INTEGER: i64 = -2_147_483_648;

/// ISO 19005-2 section 6.1.13.
///
/// `pdf_syntax` carries an integer as `i64` precisely so that a validator can ask this: a
/// reader that clamped to `i32` would have destroyed the evidence. An integer literal too large
/// for `i64` becomes a real instead, and is caught by [`real_values`] only if it also exceeds
/// that limit — a gap between about 9.2×10^18 and 3.4×10^38 that under-reports rather than
/// misreports.
///
/// The integer objects the limit bounds are those ISO 32000-2 §7.3.3 defines.
fn integer_values(exam: &Examination<'_>, findings: &mut Findings) {
    // What the reader repaired here is read from its log (ADR 3477), beside the bytes.
    crate::repairs::record_logged(exam, "implementation-limits/integer-values", findings);
    for_each_object_value(exam, |place, _, value| {
        if let Object::Integer(number) = value
            && (*number > LARGEST_INTEGER || *number < SMALLEST_INTEGER)
        {
            findings.record(
                place.clone().named(number.to_string()),
                "an integer lies outside the range this part allows",
            );
        }
    });
}

/// The largest magnitude ISO 19005-2 section 6.1.13 admits of a real number.
const LARGEST_REAL: f64 = 3.403e38;
/// The smallest non-zero magnitude ISO 19005-2 section 6.1.13 admits of a real number.
const SMALLEST_REAL: f64 = 1.175e-38;

/// ISO 19005-2 section 6.1.13.
///
/// **Zero is not "closer to zero than ±1.175×10^-38".** The two bounds are IEEE 754 single
/// precision's largest finite value and its smallest normal one, which is what ISO 32000-2's
/// Table C.1 is describing when it says a real number is "often" represented in single or double
/// precision; zero is exactly representable there, and a rule that failed every file stating `0`
/// would be reading the sentence as arithmetic rather than as a limit on representation.
///
/// The real objects the limit bounds are those ISO 32000-2 §7.3.3 defines.
fn real_values(exam: &Examination<'_>, findings: &mut Findings) {
    for_each_object_value(exam, |place, _, value| {
        let Object::Real(number) = value else {
            return;
        };
        let magnitude = number.abs();
        if magnitude > LARGEST_REAL {
            findings.record(
                place.clone().named(number.to_string()),
                "a real number is larger in magnitude than this part allows",
            );
        } else if magnitude > 0.0 && magnitude < SMALLEST_REAL {
            findings.record(
                place.clone().named(number.to_string()),
                "a non-zero real number is nearer to zero than this part allows",
            );
        }
    });
}

/// The longest string ISO 19005-2 section 6.1.13 admits, in bytes.
const LONGEST_STRING: usize = 32_767;

/// ISO 19005-2 section 6.1.13.
///
/// **The clause is wider than the limit it derives from, and it is the clause that binds.**
/// ISO 32000-2's Table C.1 restricts the length of "a string object in a content stream" and says
/// in as many words that there were "no effective restrictions on other strings in PDF files"; ISO
/// 19005-2 section 6.1.13 drops that qualification and states the limit of the file. So an outline
/// title of thirty-three thousand bytes fails, and the corpus reads it the same way.
///
/// **Measured on the decoded bytes**, which `pdf_syntax`'s lexer produces: a literal string's
/// backslash and octal escapes are resolved and a hexadecimal string's digit pairs are folded, so
/// a string written across sixty-six thousand bytes of hexadecimal is thirty-three thousand here.
/// `TechNote 0010` A005 resolves that parts 1 to 3 are read as if the length of a name or a string
/// were the length of its internal byte representation after exactly those decodings — so the
/// question the clause leaves open, whether the limit counts what the file wrote or what it means,
/// is answered, and answered the way this row already read it.
///
/// The string objects the limit bounds are those ISO 32000-2 §7.3.4 defines.
fn string_lengths(exam: &Examination<'_>, findings: &mut Findings) {
    for_each_object_value(exam, |place, _, value| {
        if let Object::String(bytes) = value
            && bytes.len() > LONGEST_STRING
        {
            findings.record(
                place.clone().named(shortened(bytes)),
                "a string is longer than this part allows",
            );
        }
    });
}

/// The longest name ISO 19005-2 section 6.1.13 admits, in bytes.
const LONGEST_NAME: usize = 127;

/// ISO 19005-2 section 6.1.13.
///
/// **Measured on the decoded name, not on what was written.** ISO 32000-2 Table C.1 puts the
/// limit on "the internal representation of a name object", and `pdf_syntax` stores a name
/// decoded, so `/A#41` is two bytes here and five in the file. A name written with escapes past
/// 127 bytes but decoding under it therefore passes, which is what the standard says and what
/// the corpus expects.
///
/// `TechNote 0010` A005 is the working group resolving that same reading for parts 1 to 3, of
/// names and strings together, and its background notes that the PDF 1.4 Reference's own example
/// of it counted the leading solidus by mistake — corrected in ISO 32000-1 and stated as Table
/// C.1 states it here. The record is cited beside this row's verdict because a validator counting
/// the bytes the file wrote would disagree with it on every escaped name.
fn name_lengths(exam: &Examination<'_>, findings: &mut Findings) {
    let check = |place: &Where, name: &Name, findings: &mut Findings| {
        if name.as_bytes().len() > LONGEST_NAME {
            findings.record(
                place.clone().named(shortened(name.as_bytes())),
                "a name is longer than this part allows",
            );
        }
    };
    for_each_object_value(exam, |place, key, value| {
        if let Some(key) = key {
            check(place, key, findings);
        }
        if let Object::Name(name) = value {
            check(place, name, findings);
        }
    });
}

/// The most indirect objects ISO 19005-2 section 6.1.13 admits.
const MOST_INDIRECT_OBJECTS: usize = 8_388_607;

/// ISO 19005-2 section 6.1.13.
///
/// **The count comes from the cross-reference table rather than through
/// [`Examination::objects`], and that is what makes the clause's own witness testable.** The row
/// asks *how many* indirect objects a file contains, never which, and the shared population is
/// built by fetching every number the table names — so on the smallest document that can fail
/// this rule the fetch costs 6.6 s and about a gibibyte where the count costs nothing
/// (`examples/cost.rs` on an 8 388 608-entry file: opening 345 ms, the population 6.6 s). The two
/// are the same number by construction — `objects()` maps `XrefTable::object_numbers` one for one
/// — and `the_two_ways_of_counting_the_objects_agree` holds them to each other.
///
/// The population is the table's and not a traversal's for [`Examination::objects`]'s reason:
/// ISO 19005-2 section 6.1.4 exempts an indirect object no cross-reference section names. A
/// `/Size` is not that number and is not read here — ISO 32000-2 §7.5.8.2 makes it one greater
/// than the highest object number a file uses, which says nothing about how many entries are in
/// use, so a validator reading it would fail conforming files.
fn indirect_object_count(exam: &Examination<'_>, findings: &mut Findings) {
    let counted = exam.document.xref().len();
    if counted > MOST_INDIRECT_OBJECTS {
        findings.record(
            Where::file().named(counted.to_string()),
            "the file states more indirect objects than this part allows",
        );
    }
}

/// The deepest nesting of `q` and `Q` pairs ISO 19005-2 section 6.1.13 admits.
const DEEPEST_NESTING: usize = 28;

/// ISO 19005-2 section 6.1.13.
///
/// The depth is a property of the content stream's operators rather than of any object, so it
/// comes from [`crate::survey`], which carries the `q` stack the walk needs anyway.
/// [`crate::survey::Survey::deepest_graphics_state_nesting`] says what is and is not summed
/// across a form `XObject`'s invocation, and why.
///
/// **Per content stream, and that is the committee's reading rather than this crate's caution.**
/// `TechNote 0010` A004 resolves that parts 1 to 3 are read as if the limit assumed each content
/// stream considered in isolation, ignoring the cumulative effect of nesting form `XObject`s — so
/// a file whose page opens twenty `q`s and invokes a form that opens twenty more breaks nothing.
/// A validator that summed the invocation would fail it, which is why the record is cited beside
/// this row's verdict.
///
/// The `q` and `Q` pairs are ISO 32000-2 §8.4.2's graphics state stack.
fn graphics_state_nesting(exam: &Examination<'_>, findings: &mut Findings) {
    let Some(deepest) = exam.survey().deepest_graphics_state_nesting() else {
        return;
    };
    if deepest.value > DEEPEST_NESTING {
        findings.record(
            Where::page(deepest.page).named(deepest.value.to_string()),
            "a content stream nests q and Q pairs deeper than this part allows",
        );
    }
}

/// ISO 19005-2 section 6.1.13, for the values written inside a content stream.
///
/// # Why this is a row of its own rather than four lines in the four sibling rows
///
/// The sibling rows read every object a cross-reference section names, which is where all but two
/// of a file's values live; a number, string or name written as an *operand* is inside a stream's
/// data and no object walk reaches it. Both halves are the same sentence of section 6.1.13, so a
/// reader has to be able to see which half a verdict covers — and a single row would say the clause
/// was checked while half of it was not.
///
/// # One finding per kind, from the extreme
///
/// [`crate::survey::ContentLiterals`] keeps how far the operands reached in each direction rather
/// than every operand that broke a bound, and the reason is written there. What it costs a
/// report is that a document stating a thousand out-of-range integers is told about the largest
/// one, with the page it is on.
///
/// The operands are the direct objects ISO 32000-2 §7.8.2 makes a content stream's operators take.
fn values_written_in_content_streams(exam: &Examination<'_>, findings: &mut Findings) {
    let literals = exam.survey().content_literals();
    let mut report = |page: usize, value: String, what: &'static str| {
        findings.record(Where::page(page).named(value), what);
    };
    if let Some(held) = literals.largest_integer
        && held.value > i128::from(LARGEST_INTEGER)
    {
        report(
            held.page,
            held.value.to_string(),
            "a content stream states an integer larger than this part allows",
        );
    }
    if let Some(held) = literals.smallest_integer
        && held.value < i128::from(SMALLEST_INTEGER)
    {
        report(
            held.page,
            held.value.to_string(),
            "a content stream states an integer smaller than this part allows",
        );
    }
    if let Some(held) = literals.largest_real_magnitude
        && held.value > LARGEST_REAL
    {
        report(
            held.page,
            held.value.to_string(),
            "a content stream states a real number larger in magnitude than this part allows",
        );
    }
    // The survey keeps only non-zero magnitudes here, which is what makes this the bound the
    // clause states rather than a rule against writing `0`; see [`real_values`].
    if let Some(held) = literals.smallest_real_magnitude
        && held.value < SMALLEST_REAL
    {
        report(
            held.page,
            held.value.to_string(),
            "a content stream states a non-zero real number nearer to zero than this part allows",
        );
    }
    if let Some(held) = literals.longest_string
        && held.value > LONGEST_STRING
    {
        report(
            held.page,
            format!("{} bytes", held.value),
            "a content stream states a string longer than this part allows",
        );
    }
    if let Some(held) = literals.longest_name
        && held.value > LONGEST_NAME
    {
        report(
            held.page,
            format!("{} bytes", held.value),
            "a content stream states a name longer than this part allows",
        );
    }
}

/// The most colourants ISO 19005-2 section 6.1.13 admits of a `DeviceN` colour space.
const MOST_COLOURANTS: usize = 32;

/// ISO 19005-2 section 6.1.13.
///
/// ISO 32000-2 §8.6.6.5 makes a `DeviceN` space the array `[/DeviceN names alternateSpace
/// tintTransform]`, so the count is the length of the second element.
fn devicen_colourants(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_object_value(exam, |place, _, value| {
        let Some(items) = value.as_array() else {
            return;
        };
        if items.first().and_then(Object::as_name).map(Name::as_bytes) != Some(b"DeviceN") {
            return;
        }
        let Some(second) = items.get(1) else {
            return;
        };
        let resolved = document.resolve(second);
        let Some(names) = resolved.as_array() else {
            return;
        };
        if names.len() > MOST_COLOURANTS {
            findings.record(
                place.clone().named(names.len().to_string()),
                "a DeviceN colour space names more colourants than this part allows",
            );
        }
    });
}

/// The smallest page boundary ISO 19005-2 section 6.1.13 admits, in user-space units.
const SMALLEST_BOUNDARY: f64 = 3.0;
/// The largest page boundary ISO 19005-2 section 6.1.13 admits, in user-space units.
const LARGEST_BOUNDARY: f64 = 14_400.0;

/// How far up a page's `/Parent` chain an inheritable boundary is looked for.
const MAX_ANCESTRY: u32 = 64;

/// ISO 19005-2 section 6.1.13, and ISO 32000-2 §14.11.2 for which rectangles are page boundaries.
///
/// # The rectangle asked about is the one the page *states*, and neither of the two obvious
/// alternatives
///
/// Not every rectangle written in the file: a page tree whose root states a two-unit media box
/// is conforming if every page overrides it, because §7.7.3.4's inheritance means no page ever
/// has that boundary. So the two inheritable boundaries are resolved up `/Parent`, exactly as a
/// reader resolves them, and the three that §7.7.3.4 does not make inheritable are read from the
/// page object alone.
///
/// But equally *not* the rectangle a reader would finally draw into, which is what
/// `pdf_model::Page::boundary` returns and what this rule first used. §14.11.2.1 has a processor
/// "treat the box as its intersection with the media box" where a crop, trim, bleed or art box
/// extends beyond the medium — so a fourteen-thousand-unit crop box inside a five-hundred-unit
/// media box arrives here already clipped to five hundred, and the value the file states
/// disappears before the limit can be applied to it. That is a processor's compensation for a
/// value outside the limit, not a redefinition of the value; every one of section 6.1.13's eleven
/// sentences is about what a *file contains*, and this one is no different.
///
/// A boundary the page does not state is not checked, because §14.11.2.1 defaults it to another
/// boundary that is checked — the crop box to the media box, the other three to the crop box —
/// so there is nothing there that is not already answered for.
fn page_boundary_sizes(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for (index, page) in exam.pages().iter().enumerate() {
        for (name, inheritable) in [
            ("MediaBox", true),
            ("CropBox", true),
            ("BleedBox", false),
            ("TrimBox", false),
            ("ArtBox", false),
        ] {
            let stated = if inheritable {
                inherited_rectangle(document, &page.dict, name)
            } else {
                rectangle(document, &document.get_key(&page.dict, name))
            };
            let Some(sides) = stated else {
                continue;
            };
            for (size, direction) in [(sides[0], "wide"), (sides[1], "high")] {
                if size < SMALLEST_BOUNDARY {
                    findings.record(
                        Where::page(index).named(name),
                        format!("a page boundary is {size} units {direction}, under the minimum"),
                    );
                } else if size > LARGEST_BOUNDARY {
                    findings.record(
                        Where::page(index).named(name),
                        format!("a page boundary is {size} units {direction}, over the maximum"),
                    );
                }
            }
        }
    }
}

/// The greatest CID ISO 19005-2 section 6.1.13 admits.
///
/// Two bytes' worth, and the limit is stated about a *CID value* rather than about a glyph
/// count — a file with three glyphs may still select one of them by a CID of 70 000.
const GREATEST_CID: u32 = 65_535;

/// ISO 19005-2 section 6.1.13: no CID in the file shall be greater than 65535.
///
/// # Where a CID is written, and which of those places this reads
///
/// A CID is not stored anywhere as itself. It is *selected*, and ISO 32000-2 §9.7.5.3 gives the
/// selection: an embedded `CMap`'s `cidrange` maps a run of codes onto consecutive CIDs counting
/// up from the one it names, `cidchar` maps one code to one CID, and `notdefrange` gives every
/// code in a run the single CID it names. So the greatest CID a font can select is a fact about
/// the `CMap` program, and reading it means parsing that program.
///
/// **`pdf-font` already parses it**, and `Cargo.toml` explains why this crate depends on
/// `pdf-font` directly. The row's reason used to say the opposite — that this crate does not
/// depend on it — which was true when the row was written and stopped being true when the font
/// tranche landed. A stale reason on an unchecked row is the failure `A20` names: the reason is
/// the report.
///
/// # What this does not reach, and why that is the rule rather than a gap
///
/// A `/W` array also spells CIDs, as the first element of each run, and a `/CIDToGIDMap` stream
/// is indexed by one. Neither is read here, and this used to be recorded as a narrow gap: a file
/// could write an out-of-range CID into `/W` and never select it, and the row would not see it.
///
/// **`TechNote 0010` A007 says that is not a gap.** The working group was asked whether the CID
/// limit applies to the CIDs a content stream selects or to the `CMap` data itself, and resolved
/// that it is applied to a `CMap`'s *syntax*, so that the `CMap` stream can be parsed. A `/W`
/// array is not `CMap` syntax, and neither is a `/CIDToGIDMap` stream; the limit's subject is the
/// program this predicate reads. The second half of the same question — whether a font used only
/// in rendering mode 3 is exempt — falls away with it, because no rule here turns on what the
/// content selects. Where a font names one of §9.7.5.2's predefined `CMap`s rather than embedding
/// one, there is no syntax in the file to hold to the limit, which is why the name form is
/// skipped.
fn character_identifiers(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let indirect = exam
        .objects()
        .iter()
        .filter_map(|(id, object)| Some((id, object.as_dict()?)));
    // A font written directly in a resource dictionary states its CMap no less.
    let direct = exam.direct_fonts().iter().map(|(id, font)| (id, font));
    for (id, dict) in indirect.chain(direct) {
        if !states_name(document, dict, "Subtype", b"Type0") {
            continue;
        }
        // §9.7.5.2's predefined CMaps are named rather than embedded, and a name states no CIDs
        // of its own. Only the stream form carries a program to read.
        let Object::Stream(stream) = document.get_key(dict, "Encoding") else {
            continue;
        };
        let Some(bytes) = document.decoded_stream_data(&stream) else {
            continue;
        };
        let Some(greatest) = pdf_font::cmap::CMap::parse(&bytes, None).greatest_selector() else {
            continue;
        };
        if greatest > GREATEST_CID {
            findings.record(
                Where::object(*id).named(greatest.to_string()),
                "an embedded CMap selects a CID greater than this part allows",
            );
        }
    }
}

/// The rectangle the nearest node of a page's ancestry states for an inheritable boundary.
///
/// ISO 32000-2 §7.7.3.4: an attribute omitted from a page object is inherited from the nearest
/// ancestor that states it, so the search stops at the first node that does. Bounded, and each
/// object visited once, because `/Parent` is a reference the document controls.
fn inherited_rectangle(document: &Document, page: &Dictionary, key: &str) -> Option<[f64; 2]> {
    let mut node = page.clone();
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..MAX_ANCESTRY {
        let stated = document.get_key(&node, key);
        if !matches!(stated, Object::Null) {
            return rectangle(document, &stated);
        }
        let parent = node.get("Parent")?;
        if let Some(id) = crate::named(document, parent)
            && !seen.insert(id)
        {
            return None;
        }
        node = document.resolve(parent).as_dict()?.clone();
    }
    None
}

/// The width and height of a rectangle object, however its corners are ordered.
///
/// ISO 32000-2 §7.9.5:
///
/// > A rectangle shall be written as an array of four numbers giving the coordinates of a pair
/// > of diagonally opposite corners.
///
/// *Which* pair is only typically the lower-left and the upper-right, so a size is the
/// difference of the extremes rather than of the elements as they were written.
fn rectangle(document: &Document, object: &Object) -> Option<[f64; 2]> {
    let items = object.as_array()?;
    if items.len() < 4 {
        return None;
    }
    let mut corners = [0f64; 4];
    for (slot, item) in corners.iter_mut().zip(items) {
        let number = document.resolve(item).as_number()?;
        if !number.is_finite() {
            return None;
        }
        *slot = number;
    }
    let width = corners[0].max(corners[2]) - corners[0].min(corners[2]);
    let height = corners[1].max(corners[3]) - corners[1].min(corners[3]);
    Some([width, height])
}

/// Which of the three kinds of name ISO 19005-2 section 6.1.8 binds a name is.
///
/// The clause binds exactly three and says every *other* name "should" follow suit — a
/// recommendation, not a requirement. A rule that tested every name in the file would be
/// inventing an obligation the standard deliberately declined to state, so the kind is carried
/// rather than assumed.
#[derive(Debug, Clone, Copy)]
enum BoundName {
    /// A font's name.
    Font,
    /// A colourant of a `Separation` or `DeviceN` colour space.
    Colourant,
    /// A structure type, either an element's own or one side of a role map entry.
    StructureType,
}

impl BoundName {
    /// What a report calls this kind of name.
    const fn describe(self) -> &'static str {
        match self {
            Self::Font => "a font name",
            Self::Colourant => "a colourant name",
            Self::StructureType => "a structure type name",
        }
    }
}

/// ISO 19005-2 section 6.1.8, ISO 19005-4 section 6.1.7.
///
/// The names are already decoded — `pdf_syntax` resolves `#xx` at parse time — so the test is
/// exactly the clause's: are the bytes that remain a valid UTF-8 sequence.
///
/// A name's bytes are ISO 32000-2 §7.3.5's.
fn bound_names_are_valid_utf8(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let namespaces = matches!(exam.target, crate::Target::Four(_));
    let mut judge = |place: Where, kind: BoundName, name: &Name| {
        if name.as_str().is_none() {
            findings.record(
                place.named(shortened(name.as_bytes())),
                format!("{} is not a valid UTF-8 sequence", kind.describe()),
            );
        }
    };
    for (id, object) in exam.objects() {
        for_each_bound_name(document, object, 0, namespaces, &mut |kind, name| {
            judge(Where::object(*id), kind, name);
        });
    }
    // An element that states no `/Type` is known for one by where it stands in the tree, so the
    // tree names it; the walk above has read the others.
    let Some(tree) = pdf_model::structure::Tree::of(document) else {
        return;
    };
    for (_, child) in tree.walk(document).items {
        let pdf_model::structure::Child::Element(element) = child else {
            continue;
        };
        if states_name(document, &element, "Type", b"StructElem") {
            continue;
        }
        if let Object::Name(name) = document.get_key(&element, "S") {
            judge(Where::file(), BoundName::StructureType, &name);
        }
    }
}

/// Visits the names of one object that ISO 19005-2 section 6.1.8 binds.
///
/// A structure element is recognised here by its `/Type`, which ISO 32000-2 Table 355 makes
/// optional; [`bound_names_are_valid_utf8`] reads one that omits it off the structure tree.
/// `namespaces` is whether the target's base standard has §14.7.4's namespaces, whose role maps
/// name structure types as the root's does.
fn for_each_bound_name(
    document: &Document,
    object: &Object,
    depth: u32,
    namespaces: bool,
    visit: &mut impl FnMut(BoundName, &Name),
) {
    if depth >= value_depth_bound(document) {
        return;
    }
    let deeper = depth.saturating_add(1);
    match object {
        Object::Array(items) => {
            colourants_of_a_colour_space(document, items, visit);
            for item in items.iter() {
                for_each_bound_name(document, item, deeper, namespaces, visit);
            }
        }
        Object::Dictionary(dict) => {
            bound_names_of_a_dictionary(document, dict, deeper, namespaces, visit);
        }
        Object::Stream(stream) => {
            bound_names_of_a_dictionary(document, &stream.dict, deeper, namespaces, visit);
        }
        _ => {}
    }
}

/// The colourant names of a `Separation` or `DeviceN` colour space array, if this is one.
///
/// ISO 32000-2 §8.6.6.4 makes a separation `[/Separation name alternateSpace tintTransform]` and
/// §8.6.6.5 makes a `DeviceN` the same shape with an array of names in that position.
fn colourants_of_a_colour_space(
    document: &Document,
    items: &[Object],
    visit: &mut impl FnMut(BoundName, &Name),
) {
    let Some(second) = items.get(1) else {
        return;
    };
    // Resolved inside the arms rather than before them: every array in the document reaches this
    // function, and `Document::resolve` clones what it is given — resolving first would copy
    // every array in the file to discover it was not a colour space.
    let family = items.first().and_then(Object::as_name).map(Name::as_bytes);
    match family {
        Some(b"Separation") => {
            let resolved = document.resolve(second);
            if let Some(name) = resolved.as_name() {
                visit(BoundName::Colourant, name);
            }
        }
        Some(b"DeviceN") => {
            let resolved = document.resolve(second);
            let Some(names) = resolved.as_array() else {
                return;
            };
            for entry in names {
                let colourant = document.resolve(entry);
                if let Some(name) = colourant.as_name() {
                    visit(BoundName::Colourant, name);
                }
            }
        }
        _ => {}
    }
}

/// The bound names one dictionary states, and then everything below it.
fn bound_names_of_a_dictionary(
    document: &Document,
    dict: &Dictionary,
    deeper: u32,
    namespaces: bool,
    visit: &mut impl FnMut(BoundName, &Name),
) {
    for key in ["BaseFont", "FontName"] {
        if let Object::Name(name) = document.get_key(dict, key) {
            visit(BoundName::Font, &name);
        }
    }
    if states_name(document, dict, "Type", b"StructElem")
        && let Object::Name(name) = document.get_key(dict, "S")
    {
        visit(BoundName::StructureType, &name);
    }
    // §14.7.3's role map: both sides of every entry are structure types, and the corpus exercises
    // each of them separately. Resolved rather than read directly, because a structure tree root
    // states it as a reference far more often than not.
    if let Object::Dictionary(map) = document.get_key(dict, "RoleMap") {
        for (key, value) in map.iter() {
            visit(BoundName::StructureType, key);
            if let Object::Name(name) = document.resolve(value) {
                visit(BoundName::StructureType, &name);
            }
        }
    }
    // §14.7.4.2's Table 356: a namespace's role map, whose values are a name or an array of a name
    // and the namespace it is in.
    if namespaces && let Object::Dictionary(map) = document.get_key(dict, "RoleMapNS") {
        for (key, value) in map.iter() {
            visit(BoundName::StructureType, key);
            let mapped = match document.resolve(value) {
                Object::Array(pair) => pair
                    .first()
                    .map_or(Object::Null, |first| document.resolve(first)),
                other => other,
            };
            if let Object::Name(name) = mapped {
                visit(BoundName::StructureType, &name);
            }
        }
    }
    // §8.6.6.5's colourants dictionary, whose keys are colourant names.
    if let Object::Dictionary(colourants) = document.get_key(dict, "Colorants") {
        for (key, _) in colourants.iter() {
            visit(BoundName::Colourant, key);
        }
    }
    for (_, value) in dict.iter() {
        for_each_bound_name(document, value, deeper, namespaces, visit);
    }
}

/// How many bytes are read at an indirect object's header.
///
/// `N G obj` is a dozen bytes; the window is wide enough that a cross-reference offset a little
/// short of the header still finds it, and small enough that one read per object stays cheap.
const HEADER_WINDOW: usize = 96;

/// How many bytes are first read back from the end of an object's region, to find an `endobj`
/// [`endobj_of`] could not place by reading forward; doubled until one is found or the region is
/// read.
const TAIL_WINDOW: usize = 512;

/// ISO 32000-2 §7.2.3's white-space characters — ISO 32000-1:2008, 7.2.2 at a part 2 target,
/// where 7.2.3 is *Comments* and the character set is one subclause earlier.
const fn is_white_space(byte: u8) -> bool {
    matches!(byte, 0 | 9 | 10 | 12 | 13 | 32)
}

/// One byte of ISO 32000-2 §7.2.3's end-of-line marker — ISO 32000-1:2008, 7.2.2 at a part 2
/// target — which is a carriage return, a line feed, or the two together.
const fn is_end_of_line(byte: u8) -> bool {
    matches!(byte, b'\r' | b'\n')
}

/// How many bytes of an indirect object's own syntax are first read.
///
/// An object's bytes run to wherever the next one begins, and its syntax is usually a few hundred
/// of them; the rest is a stream's data, which the reading stops short of. So a window is read
/// first, and one that ends before the object's syntax does is doubled and lexed again
/// ([`lex_object`]): a token the window cut is no token of the file's, and a string §7.3.4.3 would
/// complete with a zero is one whose last digit the *file* leaves out (ADR 9629).
const OBJECT_SYNTAX_WINDOW: usize = 64 * 1024;

/// What one indirect object's own syntax says, as the file writes it between its `obj` and its
/// `endobj`: read once for the rows about hexadecimal strings and the one about `endobj`.
#[derive(Debug)]
pub(crate) struct ObjectSyntax {
    /// The object.
    id: ObjectId,
    /// Where its cross-reference entry places it.
    start: usize,
    /// Its hexadecimal strings, a stream's data left out.
    strings: pdf_syntax::HexadecimalStrings,
    /// Where its own `endobj` stands, or `None` where it has none before the next thing the file's
    /// cross-reference information places.
    endobj: Option<usize>,
}

/// What ended the syntax of one object.
#[derive(Debug, Clone, Copy)]
enum SyntaxEnd {
    /// Its `endobj`, at this offset.
    Endobj(usize),
    /// Its `stream` keyword, whose last byte is just before this offset.
    Stream(usize),
}

/// Every object the cross-reference table places in the file itself, by offset.
pub(crate) fn placed_objects(exam: &Examination<'_>) -> Vec<(usize, ObjectId)> {
    let mut placed: Vec<(usize, ObjectId)> = exam
        .objects()
        .iter()
        .filter_map(|(id, _)| match exam.document.xref().location(id.number) {
            Some(Location::Offset(at)) => Some((at, *id)),
            _ => None,
        })
        .collect();
    placed.sort_unstable();
    placed
}

/// The syntax of every object the file places, in the file's order, its cross-reference streams
/// included: one no section names is an indirect object all the same (§7.5.8.1).
///
/// Each object's region ends where the next object or cross-reference section begins: §7.3.10's
/// `endobj` is what ends an object, and one whose producer omitted it would otherwise have the
/// object after it read as its own.
pub(crate) fn object_syntax(exam: &Examination<'_>) -> Vec<ObjectSyntax> {
    let mut placed = exam.placed_objects().to_vec();
    placed.extend(
        trailers_of_no_object(exam)
            .filter(|section| !section.classic)
            .filter_map(|section| {
                let head = section.offset..section.offset.saturating_add(HEADER_WINDOW);
                let bytes = exam.document.bytes().read(head);
                Some((section.offset, header_of(&mut Lexer::at(&bytes, 0))?))
            }),
    );
    placed.sort_unstable();
    let mut sections: Vec<usize> = exam.sections().iter().map(|at| at.offset).collect();
    sections.sort_unstable();
    let mut out = Vec::with_capacity(placed.len());
    for (index, (start, id)) in placed.iter().enumerate() {
        let next = placed
            .get(index.saturating_add(1))
            .map_or(exam.document.bytes().len(), |(at, _)| *at);
        let section = sections.partition_point(|at| at <= start);
        let end = sections.get(section).map_or(next, |at| next.min(*at));
        let (strings, stopped) = lex_object(exam.document, *start, end);
        out.push(ObjectSyntax {
            id: *id,
            start: *start,
            strings,
            endobj: endobj_of(exam.document, *id, stopped, *start..end),
        });
    }
    out
}

/// Lexes one object's syntax from `start`, as far as its `endobj`, its `stream` or `end`.
///
/// Stopping at `stream` is what keeps a stream's *data* out of this: those bytes are an image or a
/// compressed run, not syntax, and lexing them would invent hexadecimal strings out of binary that
/// happens to hold an angle bracket. §7.3.8.1 puts the data immediately after the keyword, so the
/// keyword is the boundary. A second `obj` is another object's header, which no section names.
///
/// Where no header stands at `start` there is no object's syntax to read: a damaged section places
/// an object at an offset inside another's data, and those bytes are not syntax either.
fn lex_object(
    document: &Document,
    start: usize,
    end: usize,
) -> (pdf_syntax::HexadecimalStrings, Option<SyntaxEnd>) {
    let mut window = OBJECT_SYNTAX_WINDOW;
    loop {
        let to = end.min(start.saturating_add(window)).max(start);
        let bytes = document.bytes().read(start..to);
        let mut lexer = Lexer::at(&bytes, 0);
        if header_of(&mut lexer).is_none() {
            return (pdf_syntax::HexadecimalStrings::default(), None);
        }
        let mut stopped = None;
        while let Some(token) = lexer.next_token() {
            let Token::Keyword(word) = token else {
                continue;
            };
            let after = start.saturating_add(lexer.position());
            if word == b"obj" {
                return (lexer.hexadecimal_strings(), None);
            } else if word == b"stream" {
                stopped = Some(SyntaxEnd::Stream(after));
                break;
            } else if let Some(at) = endobj_in(word) {
                let from = after.saturating_sub(word.len()).saturating_add(at);
                stopped = Some(SyntaxEnd::Endobj(from));
                break;
            }
        }
        // A window that ended before the object did may have cut a token; one that reached `end`
        // read all there is.
        if stopped.is_some() || to >= end {
            return (lexer.hexadecimal_strings(), stopped);
        }
        window = window.saturating_mul(2);
    }
}

/// The object §7.3.10's number, generation number and `obj` name, where they are what the lexer
/// reads first.
fn header_of(lexer: &mut Lexer<'_>) -> Option<ObjectId> {
    let mut number = || match lexer.next_token() {
        Some(Token::Integer(stated)) => Some(stated),
        _ => None,
    };
    let (object, generation) = (number()?, number()?);
    matches!(lexer.next_token(), Some(Token::Keyword(b"obj"))).then_some(())?;
    Some(ObjectId::new(
        u32::try_from(object).ok()?,
        u16::try_from(generation).ok()?,
    ))
}

/// Where a run of regular characters spells `endobj`, at either end of it: a keyword written
/// against the token before it or after it is still the object's, and is what the row about its
/// line endings is for.
fn endobj_in(word: &[u8]) -> Option<usize> {
    const KEYWORD: &[u8] = b"endobj";
    if word.starts_with(KEYWORD) {
        Some(0)
    } else if word.ends_with(KEYWORD) {
        Some(word.len().saturating_sub(KEYWORD.len()))
    } else {
        None
    }
}

/// Where the `endobj` of one object stands, its syntax having `stopped` where it did.
///
/// An object that is no stream has it where the lexing stopped. A stream's stands after its data
/// and its `endstream`, and the data is as long as the reader read it. Where the file does not
/// have the two keywords there, the last `endobj` of the object's `region` is taken: data may
/// spell the word, and after the object's own keyword only an object no section names can.
///
/// `None` is an object with no `endobj`, which the reader's log says by name
/// (`syntax/endobj-missing`).
fn endobj_of(
    document: &Document,
    id: ObjectId,
    stopped: Option<SyntaxEnd>,
    region: std::ops::Range<usize>,
) -> Option<usize> {
    let after = match stopped? {
        SyntaxEnd::Endobj(at) => return Some(at),
        SyntaxEnd::Stream(after) => after,
    };
    if let Object::Stream(stream) = document.get(id) {
        let line = document.bytes().read(after..after.saturating_add(2));
        let marker = match &line[..] {
            [b'\r', b'\n', ..] => 2,
            [b'\r' | b'\n', ..] => 1,
            _ => 0,
        };
        let from = after
            .saturating_add(marker)
            .saturating_add(stream.data.len());
        if from < region.end {
            let to = region.end.min(from.saturating_add(TAIL_WINDOW));
            let bytes = document.bytes().read(from..to);
            let mut lexer = Lexer::at(&bytes, 0);
            if matches!(lexer.next_token(), Some(Token::Keyword(b"endstream")))
                && let Some(Token::Keyword(word)) = lexer.next_token()
                && let Some(at) = endobj_in(word)
            {
                return Some(
                    from.saturating_add(lexer.position())
                        .saturating_sub(word.len())
                        .saturating_add(at),
                );
            }
        }
    }
    let mut window = TAIL_WINDOW;
    loop {
        let from = region.end.saturating_sub(window).max(after);
        let bytes = document.bytes().read(from..region.end.max(from));
        if let Some(at) = bytes.windows(6).rposition(|word| word == b"endobj") {
            return Some(from.saturating_add(at));
        }
        if from <= after {
            return None;
        }
        window = window.saturating_mul(2);
    }
}

/// The hexadecimal strings of each classic section's trailer dictionary, read from the bytes for
/// the reason [`hexadecimal_string_digits`] gives. A cross-reference stream's dictionary is an
/// object's syntax, and [`object_syntax`] reads it.
fn trailer_spans(exam: &Examination<'_>, out: &mut Vec<HexadecimalSpan>) {
    const KEYWORD: &[u8] = b"trailer";
    let document = exam.document;
    let place = || Where::file().named("trailer");
    for section in exam.sections().iter().filter(|section| section.classic) {
        let end = exam
            .placed_objects()
            .iter()
            .map(|(at, _)| *at)
            .chain(exam.sections().iter().map(|other| other.offset))
            .filter(|at| *at > section.offset)
            .min()
            .unwrap_or(document.bytes().len());
        let bytes = document.bytes().read(section.offset..end);
        // A section with no keyword stated no dictionary to read.
        let Some(at) = bytes
            .windows(KEYWORD.len())
            .position(|word| word == KEYWORD)
        else {
            continue;
        };
        let mut lexer = Lexer::at(&bytes, at.saturating_add(KEYWORD.len()));
        while let Some(token) = lexer.next_token() {
            if matches!(
                token,
                Token::Keyword(b"startxref" | b"obj" | b"endobj" | b"stream")
            ) {
                break;
            }
        }
        record_span(out, place(), &lexer);
    }
}

/// One span of a document's bytes that is PDF syntax, and what its hexadecimal strings looked
/// like as written.
///
/// Visible to [`crate::Examination`] because that is where the walk producing these is shared;
/// see [`hexadecimal_spans`].
#[derive(Debug)]
pub(crate) struct HexadecimalSpan {
    /// Where a finding about it belongs.
    pub(crate) place: Where,
    /// What ISO 32000-2 §7.3.4.3's strings in that span said, from [`Lexer`]'s own count.
    pub(crate) strings: pdf_syntax::HexadecimalStrings,
}

/// Every span of this document that is PDF syntax, with its hexadecimal strings counted.
///
/// # Why this is three walks and not one
///
/// §7.3.4.3's strings are *syntax*, and a PDF states syntax in three separate places: in the file
/// itself, between an object's `obj` and its `endobj`; inside §7.5.7's object streams, whose data
/// is a run of objects with no headers of their own; and inside a content stream, where a
/// text-showing operator's operand is a string like any other. A walk that read only the first
/// would pass a document whose every page draws with a malformed string, which is what the corpus
/// witnesses for both of these rules are.
///
/// # The fourth place, and how it is reached
///
/// A content stream is not only a page's `/Contents`: a form `XObject` invoked through `Do`, a
/// tiling pattern, a Type 3 glyph procedure and an annotation's appearance stream are content
/// streams too, and each is reached by following a resource dictionary. This used to read the
/// pages alone and say so, which left a hexadecimal string written only inside a form
/// unreported. It is [`crate::survey`] that already follows those dictionaries, so what is done
/// here is to read the streams it says it opened — [`crate::survey::Survey::opened_streams`]
/// carries the object of each — rather than to walk the resources a second time.
///
/// **The inline-image skip needs the resources in force**, and the survey's record does not
/// carry them, so this uses the stream's own `/Resources` and falls back to the page's. That is
/// what the survey itself reads a form against in every case but one — a form with no
/// `/Resources` of its own invoked from another form — and ISO 19005 section 6.2.2 requires
/// every one of these streams to carry the entry anyway.
///
/// Streams whose data this reader cannot decode are skipped, with the consequence that follows:
/// a filter chain nothing here can run is a stream this rule says nothing about. So is the
/// content of a shading's function, which the survey does not walk anywhere. That is the crate's
/// standing direction of error and not a claim that the clause exempts it. A soft mask's group
/// is walked from the `gs` that sets it, so its stream is in the record (ADR 2263).
///
/// # What it costs, measured, and where the halving came from
///
/// `examples/cost` on ISO 32000-2's own specification — 1 023 pages, 101 318 objects: this walk
/// was **266 ms** in the first of the two rules that ask and **146 ms** in the second, on a
/// report that took 4.1 s, because it ran once for each of them. They were the two dearest
/// predicates in the crate.
///
/// **They are one walk now**: [`Examination::hexadecimal_spans`] holds it in the `OnceCell`
/// beside the survey, the object population and the annotations, which is where a report's
/// shared work belongs. Following the survey's nested streams (above) added about 25 ms to the
/// walk; sharing it took the second rule's whole cost off the report. The measurement is in
/// this crate's `examples/cost`, which is why the numbers here are numbers rather than a belief.
///
/// Reading the file whole instead of a window per object was tried first and refuted: 274 ms
/// became 266 ms, an 8 ms saving for 19 MB retained, so the cost is the lexing and not the
/// reading.
///
/// **The streams' data is the whole read's** (ADR 6085). [`Examination::read_whole`] decodes every
/// stream for the reader's log before this runs, and a decode past the memo's budget is not kept,
/// so decoding the object streams and content streams again here ran their filters a second time:
/// 4.1 G of 60.8 G instructions over the thirty dearest files at PDF/A-4. The whole read now keeps
/// those decodes and this takes them; the walk itself, and when it reads the log, are unchanged.
/// A content stream the survey lexed whole is decoded by neither, its lexing being this walk's
/// answer (ADR 6325).
pub(crate) fn hexadecimal_spans(exam: &Examination<'_>) -> Vec<HexadecimalSpan> {
    let document = exam.document;
    let mut out = Vec::new();
    // What the whole read kept of the streams lexed here, taken rather than decoded a second
    // time (ADR 6085); a stream it did not keep is decoded here, as it always was.
    let mut kept = exam.take_syntax_data();
    let mut held = |id: ObjectId| kept.remove(&id);
    let surveyed = exam.survey().lexed(); // lexed by the survey, not lexed again (ADR 6221)

    // The file's own syntax: each object's, and each trailer's that is no object.
    for object in exam.object_syntax() {
        record_strings(&mut out, Where::object(object.id), object.strings);
    }
    trailer_spans(exam, &mut out);

    object_stream_spans(exam, &mut held, &mut out);

    // §7.8.2's content streams, as far as a page's own `/Contents`.
    let mut seen = std::collections::BTreeSet::new();
    for (index, page) in exam.pages().iter().enumerate() {
        let listed = page.dict.get("Contents").cloned().unwrap_or(Object::Null);
        // §7.7.3.3's Table 31 makes `/Contents` "either a single stream or an array of streams",
        // and an array's elements are references. The reference is what identifies a stream two
        // pages share, so it is kept rather than resolved away.
        let items = match document.resolve(&listed) {
            Object::Array(items) => items,
            _ => vec![listed].into(),
        };
        for item in items.iter() {
            if let Some(id) = crate::named(document, item)
                && !seen.insert(id)
            {
                continue;
            }
            let resolved = document.resolve(item);
            let Some(stream) = resolved.as_stream() else {
                continue;
            };
            record_content_span(
                document,
                || {
                    (crate::named(document, item).and_then(&mut held))
                        .or_else(|| document.decoded_stream_data(stream))
                },
                || Dictionary::clone(&page.resources),
                crate::named(document, item).and_then(|id| surveyed.get(&id)),
                Where::page(index),
                &mut out,
            );
        }
    }

    // The content streams a resource dictionary reaches, as the survey found them.
    for opened in exam.survey().opened_streams() {
        let Some(id) = opened.object else {
            continue;
        };
        if !seen.insert(id) {
            continue;
        }
        let object = document.get(id);
        let Some(stream) = object.as_stream() else {
            continue;
        };
        record_content_span(
            document,
            || held(id).or_else(|| document.decoded_stream_data(stream)),
            || {
                document
                    .get_key(&stream.dict, "Resources")
                    .as_dict()
                    .cloned()
                    .or_else(|| {
                        exam.pages()
                            .get(opened.page)
                            .map(|page| Dictionary::clone(&page.resources))
                    })
                    .unwrap_or_default()
            },
            surveyed.get(&id),
            opened.place.clone(),
            &mut out,
        );
    }

    out
}

/// §7.5.7's object streams: objects with no `N G obj` header, in a stream's decoded data, each
/// read from what `held` gives for it before decoding it here.
fn object_stream_spans(
    exam: &Examination<'_>,
    held: &mut impl FnMut(ObjectId) -> Option<std::sync::Arc<[u8]>>,
    out: &mut Vec<HexadecimalSpan>,
) {
    let document = exam.document;
    for (id, object) in exam.objects() {
        let Some(stream) = object.as_stream() else {
            continue;
        };
        let is_object_stream = document
            .get_key(&stream.dict, "Type")
            .as_name()
            .is_some_and(|name| name.as_bytes() == b"ObjStm");
        if !is_object_stream {
            continue;
        }
        let Some(data) = held(*id).or_else(|| document.decoded_stream_data(stream)) else {
            continue;
        };
        let mut lexer = Lexer::new(&data);
        while lexer.next_token().is_some() {}
        record_span(out, Where::object(*id), &lexer);
    }
}

/// The content streams [`hexadecimal_spans`] lexes: each page's `/Contents`, and the streams the
/// survey opened. What the whole read keeps for that walk (ADR 6085); a stream named here and not
/// lexed costs only its keeping, and one lexed and not named here is decoded by the walk itself.
///
/// Read from the population already fetched rather than by resolving anything, for the reason
/// [`states_object_stream`] gives.
pub(crate) fn syntax_stream_ids(exam: &Examination<'_>) -> std::collections::BTreeSet<ObjectId> {
    let document = exam.document;
    let mut ids = std::collections::BTreeSet::new();
    for page in exam.pages() {
        match page.dict.get("Contents") {
            Some(value @ Object::Reference(_)) => ids.extend(crate::named(document, value)),
            Some(Object::Array(items)) => ids.extend(
                items
                    .iter()
                    .filter_map(|value| crate::named(document, value)),
            ),
            _ => {}
        }
    }
    // §7.7.3.3's `/Contents` may name an array of streams by reference; its streams are kept too.
    for (id, object) in exam.objects() {
        if let Object::Array(items) = object
            && ids.contains(id)
        {
            ids.extend(
                items
                    .iter()
                    .filter_map(|value| crate::named(document, value)),
            );
        }
    }
    ids.extend(
        exam.survey()
            .opened_streams()
            .iter()
            .filter_map(|opened| opened.object),
    );
    ids
}

/// Whether a stream says, in its own dictionary, that it is one of §7.5.7's object streams.
///
/// Read from the dictionary as written rather than through `Document::get_key`, because this is
/// asked in the middle of the whole read and resolving a reference there would read an object at a
/// moment the reader's log does not expect it (ADR 6085); a `/Type` written as a reference is not
/// recognised here, and the walk then decodes that stream itself.
pub(crate) fn states_object_stream(stream: &Stream) -> bool {
    stream
        .dict
        .get("Type")
        .and_then(Object::as_name)
        .is_some_and(|name| name.as_bytes() == b"ObjStm")
}

/// Lexes one decoded content stream, stepping over §8.9.7's inline image data, and keeps what
/// its hexadecimal strings looked like.
///
/// **The inline image data is not a program and must never be lexed as one.** Compressed samples
/// hold angle brackets like they hold any other byte, and reading them as syntax invents
/// hexadecimal strings out of an image: five conforming corpus documents were failed by these
/// rules before the skip was here, which is precisely the mis-report the crate's direction of
/// error forbids. `pdf_model::inline_image::scan` is the reader that already knows where the
/// data ends, and its `resume` is the only thing wanted here — which is why it is given the
/// resources in force, since §8.9.7 lets `/CS` name a colour space the resources define and the
/// component count is what says how long the data is.
///
/// **A stream the content survey already lexed is not lexed again** (ADR 6221): `surveyed` is what
/// its reader found over these same bytes, and it is this walk's answer wherever each inline image
/// it stepped over ends where this walk's own scan, under these resources, ends it — the one
/// place the two readings can part. A stream where one does not is lexed here.
///
/// **So the data and the resources are fetched only where they are read** (ADR 6325): a stream
/// the survey lexed whole and stepped over nothing in is answered from its lexing alone, and
/// [`Examination::read_whole`] leaves its decode out for the same reason, so it is decoded once,
/// by the survey's reader.
fn record_content_span(
    document: &Document,
    data: impl FnOnce() -> Option<std::sync::Arc<[u8]>>,
    resources: impl FnOnce() -> Dictionary,
    surveyed: Option<&PartLexing>,
    place: Where,
    out: &mut Vec<HexadecimalSpan>,
) {
    if let Some(lexing) = lexed_whole(surveyed) {
        record_strings(out, place, lexing.hexadecimal);
        return;
    }
    let Some(data) = data() else {
        return;
    };
    let resources = resources();
    if let Some(lexing) = surveyed
        && lexing.stepped_over.iter().all(|&(from, to)| {
            pdf_model::inline_image::scan(document, &data, from, &resources, true).resume == to
        })
    {
        record_strings(out, place, lexing.hexadecimal);
        return;
    }
    let mut lexer = Lexer::new(&data);
    while let Some(token) = lexer.next_token() {
        if matches!(token, Token::Keyword(b"BI")) {
            let scan =
                pdf_model::inline_image::scan(document, &data, lexer.position(), &resources, true);
            lexer.seek(scan.resume);
        }
    }
    record_span(out, place, &lexer);
}

/// What the content survey kept of a stream, where it read the stream whole and stepped over no
/// inline image in it: the streams whose lexing answers the hexadecimal walk without their data,
/// and which the whole read therefore does not decode (ADR 6325).
///
/// One predicate for both, so that the whole read never leaves out a decode the walk then needs.
pub(crate) fn lexed_whole(surveyed: Option<&PartLexing>) -> Option<&PartLexing> {
    surveyed.filter(|lexing| lexing.stepped_over.is_empty())
}

/// Keeps a span, but only where its lexer read a hexadecimal string worth reporting.
fn record_span(out: &mut Vec<HexadecimalSpan>, place: Where, lexer: &Lexer<'_>) {
    record_strings(out, place, lexer.hexadecimal_strings());
}

/// [`record_span`] for what a lexer found, however it was lexed.
fn record_strings(
    out: &mut Vec<HexadecimalSpan>,
    place: Where,
    strings: pdf_syntax::HexadecimalStrings,
) {
    if strings.completed > 0 || strings.strayed > 0 {
        out.push(HexadecimalSpan { place, strings });
    }
}

/// ISO 19005-2 section 6.1.6, ISO 19005-4 section 6.1.5.
///
/// Both parts state the same rule in the same words, and both attach the same NOTE saying what it
/// is for: it removes the base standard's provision for a missing final digit. That provision is
/// ISO 32000-2 §7.3.4.3 —
///
/// > If the final digit of a hexadecimal string is missing -that is, if there is an odd number of
/// > digits -the final digit shall be assumed to be 0.
///
/// — and ISO 32000-1:2008, 7.3.4.3 states it in the same terms for part 2. **A conforming reader
/// therefore cannot see this fault in the value**: the string it builds from `<901FA>` is byte
/// for byte the string it builds from `<901FA0>`, which is why the count comes from
/// [`pdf_syntax::HexadecimalStrings`] — the lexer's own record of what the bytes said — rather
/// than from the object.
fn hexadecimal_string_digits(exam: &Examination<'_>, findings: &mut Findings) {
    for span in exam.hexadecimal_spans() {
        if span.strings.completed == 0 {
            continue;
        }
        findings.record(
            span.place.clone(),
            format!(
                "{} hexadecimal {} an odd number of digits, which the base standard completes \
                 with a zero",
                span.strings.completed,
                if span.strings.completed == 1 {
                    "string states"
                } else {
                    "strings state"
                },
            ),
        );
    }
}

/// ISO 19005-2 section 5.1 and ISO 19005-4 section 5.1, through the base standard's §7.3.4.3.
///
/// The sibling of [`hexadecimal_string_digits`], and a separate row because it is a separate
/// clause: ISO 19005 says how many digits a hexadecimal string has and the base standard says
/// what a digit is. §7.3.4.3 allows exactly two things between the angle brackets — the digits
/// themselves, and white space, which "shall be ignored" — so a byte that is neither has been
/// written into a string that shall not hold one.
///
/// A conforming reader cannot see this in the value either: §7.3.4.3 gives no meaning to such a
/// byte, so this reader passes over it and the string comes out as though it were never there.
fn hexadecimal_string_holds_only_digits(exam: &Examination<'_>, findings: &mut Findings) {
    for span in exam.hexadecimal_spans() {
        if span.strings.strayed == 0 {
            continue;
        }
        findings.record(
            span.place.clone(),
            format!(
                "{} hexadecimal {} a byte that is neither a hexadecimal digit nor white space",
                span.strings.strayed,
                if span.strings.strayed == 1 {
                    "string holds"
                } else {
                    "strings hold"
                },
            ),
        );
    }
}

/// How deep this crate's walks of the page tree descend. `pdf_model` reads the tree deeper, and no
/// clause bounds it, so a tree past this is a cut (`archive/page-tree-depth`) and what
/// lies past it is judged by no page tree row.
const MAX_PAGE_TREE_DEPTH: usize = 64;

/// How many nodes this crate's walks of the page tree visit before they stop, `pdf_model`'s own
/// bound; past it they are a cut (`archive/page-tree-nodes`).
const MAX_PAGE_TREE_NODES: usize = 1 << 20;

/// Whether a walk of the page tree is past one of its two bounds at `entry`, recorded as a cut
/// where it is.
fn past_the_tree_bounds(document: &Document, entry: &Object, depth: usize, visited: usize) -> bool {
    let (bound, spent, limit) = if depth > MAX_PAGE_TREE_DEPTH {
        (&crate::repairs::PAGE_TREE_DEPTH, depth, MAX_PAGE_TREE_DEPTH)
    } else if visited >= MAX_PAGE_TREE_NODES {
        (
            &crate::repairs::PAGE_TREE_NODES,
            visited.saturating_add(1),
            MAX_PAGE_TREE_NODES,
        )
    } else {
        return false;
    };
    let count = |figure| u64::try_from(figure).unwrap_or(u64::MAX);
    document.record_cut(pdf_syntax::Cut {
        bound,
        at: crate::named(document, entry).map_or(Site::WholeFile, Site::Object),
        spent: count(spent),
        limit: count(limit),
    });
    true
}

/// Every page tree node the catalog's `/Pages` reaches, with the place a finding about it names.
///
/// ISO 32000-2 §7.7.3.2. A dictionary is a node where it states `/Kids` or declares `/Type
/// /Pages`, `pdf_model::Pages`'s own reading; any other kid is a leaf and is not visited. A node
/// written by reference is named by its object; one written directly inside an array names no
/// object, because the object holding it is not the node (`doc/traps` 279). Each indirect node is
/// visited once, so a tree that names one node from two parents costs one visit, and a kid naming
/// a node above it is the cycle `pdf_model` steps over and is stepped over here too.
fn each_page_tree_node(document: &Document, visit: &mut dyn FnMut(Where, &Dictionary)) {
    let Ok(catalog) = document.catalog() else {
        return;
    };
    let Some(root) = catalog.get("Pages") else {
        return;
    };
    let mut seen = std::collections::BTreeSet::new();
    let mut visited = 0_usize;
    let mut stack: Vec<(Object, usize)> = vec![(root.clone(), 0)];
    while let Some((entry, depth)) = stack.pop() {
        if past_the_tree_bounds(document, &entry, depth, visited) {
            continue;
        }
        let (place, value) = match &entry {
            Object::Reference(id) => {
                let (id, value) = document.place_of(*id);
                if !seen.insert(id) {
                    continue;
                }
                (Where::object(id), value)
            }
            Object::Dictionary(_) => (
                Where::file().named("a page tree node written inside its parent's Kids"),
                entry.clone(),
            ),
            _ => continue,
        };
        let Some(node) = value.as_dict() else {
            continue;
        };
        let declares_a_node = document
            .get_key(node, "Type")
            .as_name()
            .is_some_and(|name| name.as_bytes() == b"Pages");
        let kids = document.get_key(node, "Kids");
        if matches!(kids, Object::Null) && !declares_a_node {
            continue;
        }
        visited = visited.saturating_add(1);
        visit(place, node);
        if let Some(kids) = kids.as_array() {
            // Pushed in reverse so that the stack visits them in the order the array states.
            for kid in kids.iter().rev() {
                stack.push((kid.clone(), depth.saturating_add(1)));
            }
        }
    }
}

/// Section 5.1, at ISO 32000-2 §7.7.3.2's Table 30 `/Kids` row.
///
/// A node with no `/Kids` array has stated no child, so the pages a reader finds without one are
/// not the producer's tree; the converter refuses such a document before it writes anything (ADR
/// 2444), and this row is what the validator says about it.
fn page_tree_node_kids_is_an_array(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    each_page_tree_node(document, &mut |place, node| {
        let what = match (node.get("Kids"), document.get_key(node, "Kids")) {
            (_, Object::Array(_)) => return,
            (None, _) => "a page tree node states no Kids",
            (Some(_), _) => "a page tree node's Kids is not an array",
        };
        findings.record(place, what);
    });
}

/// Section 5.1, at ISO 32000-2 §7.7.3.2's Table 30 `/Parent` row, which does not permit the entry
/// in the root node.
///
/// The root is the catalog's `/Pages`, and it is held to the row where it is a node by
/// [`each_page_tree_node`]'s reading. The converter declines such a source before it writes
/// anything, and writes the tree this reader recovered where `recovered-structure` is granted
/// (ADR 2558); this row is what the validator says about it.
fn page_tree_root_states_no_parent(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let Ok(catalog) = document.catalog() else {
        return;
    };
    let Some(root) = catalog.get("Pages") else {
        return;
    };
    let place = match crate::named(document, root) {
        Some(id) => Where::object(id),
        None => Where::file().named("the page tree's root, written inside the catalog"),
    };
    let resolved = document.resolve(root);
    let Some(node) = resolved.as_dict() else {
        return;
    };
    let declares_a_node = document
        .get_key(node, "Type")
        .as_name()
        .is_some_and(|name| name.as_bytes() == b"Pages");
    if (declares_a_node || node.get("Kids").is_some()) && states(document, node, "Parent") {
        findings.record(place, "the root node of the page tree states Parent");
    }
}

/// Section 5.1, at ISO 32000-2 §7.7.3.2's Table 30 `/Kids` row: every entry names a child, and a
/// child is a page object or a page tree node, so an entry that resolves to no dictionary names
/// none.
///
/// One finding per node, naming the first such entry and how many there are: a node listing a
/// thousand nulls has one fault in it. Each node's array is read once, as [`each_page_tree_node`]
/// reads it, so the work is bounded by its node budget and the arrays the file states. The converter
/// declines such a source as it declines a root stating `/Parent` (ADR 2558).
fn page_tree_kids_name_dictionaries(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    each_page_tree_node(document, &mut |place, node| {
        let Object::Array(kids) = document.get_key(node, "Kids") else {
            return;
        };
        let mut naming_none = kids
            .iter()
            .enumerate()
            .filter(|(_, kid)| document.resolve(kid).as_dict().is_none())
            .map(|(at, _)| at);
        let Some(first) = naming_none.next() else {
            return;
        };
        let more = naming_none.count();
        findings.record(
            place,
            format!(
                "entry {first} of a page tree node's Kids names no dictionary{}",
                match more {
                    0 => String::new(),
                    more => format!(", and {more} more entries do not either"),
                }
            ),
        );
    });
}

/// Section 5.1, at ISO 32000-2 §7.7.3.3's Table 31 `/Type` row: every leaf a node's `/Kids`
/// names, read as [`each_page_tree_node`] reads a node, that states no `/Type /Page`.
///
/// A leaf named from two parents is named once. One written directly inside its parent's array
/// names no object, as [`each_page_tree_node`]'s direct nodes do (ADR 5870).
fn page_object_states_type_page(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let mut named = std::collections::BTreeSet::new();
    each_page_tree_node(document, &mut |_, node| {
        let Object::Array(kids) = document.get_key(node, "Kids") else {
            return;
        };
        for kid in kids.iter() {
            let resolved = document.resolve(kid);
            let Some(leaf) = resolved.as_dict() else {
                continue;
            };
            let declared = document.get_key(leaf, "Type");
            let declared = declared.as_name().map(Name::as_bytes);
            if declared == Some(b"Pages") || !matches!(document.get_key(leaf, "Kids"), Object::Null)
            {
                continue;
            }
            if declared == Some(b"Page") {
                continue;
            }
            let place = match crate::named(document, kid) {
                Some(id) if named.insert(id) => Where::object(id),
                Some(_) => continue,
                None => Where::file().named("a page object written inside its parent's Kids"),
            };
            findings.record(
                place,
                match declared {
                    None if leaf.get("Type").is_none() => "a page object states no Type",
                    _ => "a page object's Type is not the name Page",
                },
            );
        }
    });
}

/// Section 5.1, at ISO 32000-2 §7.7.3.2's Table 30 `/Count` row.
///
/// A `/Count` resolving to an integer meets it, an indirect one included: the table states the
/// type, not the form.
fn page_tree_node_count_is_an_integer(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    each_page_tree_node(document, &mut |place, node| {
        let what = match (node.get("Count"), document.get_key(node, "Count")) {
            (_, Object::Integer(_)) => return,
            (None, _) => "a page tree node states no Count",
            (Some(_), _) => "a page tree node's Count is not an integer",
        };
        findings.record(place, what);
    });
}

/// Section 5.1, at ISO 32000-2 §7.7.3.2's Table 30 `/Count` row and its NOTE: an integer `/Count`
/// other than the leaves the `/Kids` arrays reach beneath its node (ADR 2819).
///
/// The leaves are counted as `pdf_model::Pages` counts them where it has no `/Count` to trust: a
/// `/Kids` entry that is a reference or a dictionary is a child, any other entry is no leaf, a
/// child naming the node or one above it closes a cycle and is stepped over, and a dictionary with
/// no `/Kids` array is a leaf unless it declares `/Type /Pages`. A node reached by two routes is
/// judged on each and named once. A node above one the walk's bounds stopped at has leaves nobody
/// counted, so it is not judged, and the bound is a cut.
fn page_tree_node_count_counts_its_leaves(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let Some(root) = document
        .catalog()
        .ok()
        .and_then(|catalog| catalog.get("Pages").cloned())
    else {
        return;
    };
    let mut walk = LeafWalk {
        document,
        path: Vec::new(),
        visited: 0,
        named: std::collections::BTreeSet::new(),
        findings,
    };
    walk.leaves(&root, 0);
}

/// One count of the page tree's leaves, for [`page_tree_node_count_counts_its_leaves`].
struct LeafWalk<'a, 'f> {
    /// The document whose tree is counted.
    document: &'a Document,
    /// The node being counted and the nodes above it, root first.
    path: Vec<ObjectId>,
    /// Nodes visited, against [`MAX_PAGE_TREE_NODES`].
    visited: usize,
    /// The nodes already named, so a node reached twice is named once.
    named: std::collections::BTreeSet<ObjectId>,
    /// Where each disagreement is recorded.
    findings: &'f mut Findings,
}

impl LeafWalk<'_, '_> {
    /// The leaves beneath one `/Kids` entry, recording each node that states another number; `None`
    /// where a bound of the walk stopped it before they were counted.
    fn leaves(&mut self, entry: &Object, depth: usize) -> Option<usize> {
        // An entry that is no node costs no visit, so the bounds are asked of one that may be.
        if !matches!(entry, Object::Reference(_) | Object::Dictionary(_)) {
            return Some(0);
        }
        if past_the_tree_bounds(self.document, entry, depth, self.visited) {
            return None;
        }
        let (id, value) = match entry {
            Object::Reference(id) => {
                let (id, value) = self.document.place_of(*id);
                (Some(id), value)
            }
            Object::Dictionary(_) => (None, entry.clone()),
            _ => return Some(0),
        };
        let Some(node) = value.as_dict() else {
            return Some(0);
        };
        self.visited = self.visited.saturating_add(1);
        let Some(kids) = self
            .document
            .get_key(node, "Kids")
            .as_array()
            .map(<[Object]>::to_vec)
        else {
            let declares_a_node = self
                .document
                .get_key(node, "Type")
                .as_name()
                .is_some_and(|name| name.as_bytes() == b"Pages");
            return Some(usize::from(!declares_a_node));
        };
        self.path.extend(id);
        let mut count = Some(0_usize);
        for kid in &kids {
            if crate::named(self.document, kid).is_some_and(|kid| self.path.contains(&kid)) {
                continue;
            }
            let beneath = self.leaves(kid, depth.saturating_add(1));
            count = count
                .zip(beneath)
                .map(|(so_far, more)| so_far.saturating_add(more));
        }
        if id.is_some() {
            self.path.pop();
        }
        let count = count?;
        if let Some(stated) = self.document.get_key(node, "Count").as_integer()
            && usize::try_from(stated).ok() != Some(count)
        {
            let place = match id {
                Some(id) if !self.named.insert(id) => return Some(count),
                Some(id) => Where::object(id),
                None => Where::file().named("a page tree node written inside its parent's Kids"),
            };
            self.findings.record(
                place,
                format!(
                    "a page tree node's Count states {stated} and the Kids beneath it reach \
                     {count} page objects"
                ),
            );
        }
        Some(count)
    }
}

/// Section 5.1, at ISO 32000-2 §7.7.3.2's Table 30 `/Count` row: a root counting one page or more
/// where this reader draws none.
///
/// The finding is [`crate::NoPageHeld`]'s sentence, the one the converter refuses such a source
/// with (`doc/questions/A775`, ADR 2670), placed at the root. The pages are the examination's own,
/// so the row costs no walk the other page rows have not already paid for.
fn page_tree_holds_a_page_it_counts(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let Some(none_held) = crate::NoPageHeld::given(document, !exam.pages().is_empty()) else {
        return;
    };
    let place = document
        .catalog()
        .ok()
        .and_then(|catalog| crate::named(document, catalog.get("Pages")?))
        .map_or_else(Where::file, Where::object);
    findings.record(place, none_held.to_string());
}

/// How many bytes are read at a cross-reference section's `xref` keyword.
///
/// Enough for the keyword, whatever stands between it and the subsection header, and the header
/// itself; a separator longer than this is already not the single end-of-line marker the clause
/// asks for, so the window is a bound on the reading rather than a limit on the verdict.
const XREF_KEYWORD_WINDOW: usize = 96;

/// The trailer the file itself states most recently, rather than the `/Prev` chain's merge.
///
/// The newest section is the first [`Examination::sections`] holds, because that walk
/// follows `startxref` and then `/Prev`. An empty dictionary there is not treated as a statement:
/// a section this crate could not read a trailer out of says nothing about what the file states,
/// so the merge answers instead. See [`file_identifier`] for the clause that makes the
/// distinction matter.
fn stated_trailer(exam: &Examination<'_>) -> Dictionary {
    exam.sections()
        .first()
        .map(|section| &section.trailer)
        .filter(|trailer| trailer.iter().next().is_some())
        .unwrap_or_else(|| exam.document.trailer())
        .clone()
}

/// ISO 19005-2 section 6.1.4, ISO 19005-4 section 6.1.4.
///
/// Both parts state the rule in the same words and neither defines the marker itself: that is the
/// base standard's, and ISO 32000-2 §7.2.3 makes it one of three byte sequences. **The
/// subclause is 7.2.2 in ISO 32000-1:2008**, which is the base standard a PDF/A-2 file adheres
/// to, and whose 7.2.3 is *Comments*; both editions state the sentence below in the same words —
///
/// > The CARRIAGE RETURN (0Dh) and LINE FEED (0Ah) characters, also called newline characters,
/// > shall be treated as end-of-line (EOL) markers. The combination of a CARRIAGE RETURN followed
/// > immediately by a LINE FEED shall be treated as one EOL marker.
///
/// — so a SPACE before the marker, or a second marker after it, is a separator the clause does
/// not allow. Those are the two shapes the corpus witnesses, and neither changes what the table
/// parses to, which is why this rule reads the file's bytes rather than [`Examination::objects`].
///
/// # What is judged, and what has no subject
///
/// Every section `startxref` and `/Prev` name is judged, not only the last: the clause says "the
/// xref keyword", and a file's earlier sections each state one. A section written as
/// ISO 32000-2 §7.5.8's cross-reference *stream* has no `xref` keyword at all — §7.5.8.1 forbids
/// one in a file written entirely with streams — so the rule has no subject there and nothing is
/// reported, which is the shape of the construct rather than an exemption this crate grants.
///
/// Two more cases report nothing, both because the bytes do not carry the rule's subject rather
/// than because they satisfy it: a section whose offset does not lead to the keyword (a
/// cross-reference table this crate reached by some other route), and a classic section that
/// states no subsection header after its keyword. A file recovered by scanning states no sections
/// at all, and is silent for the same reason.
fn cross_reference_keyword_line_endings(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for section in exam.sections() {
        if !section.classic {
            continue;
        }
        let window = document
            .bytes()
            .read(section.offset..section.offset.saturating_add(XREF_KEYWORD_WINDOW));
        // §7.5.5 measures `startxref` to "the beginning of the xref keyword", but a producer
        // that pointed a little short of it has said nothing about *this* rule, so the keyword
        // is looked for rather than assumed and a window without one is passed over.
        let leading = window
            .iter()
            .position(|byte| !is_white_space(*byte))
            .unwrap_or(window.len());
        let Some(after) = window
            .get(leading..)
            .and_then(|rest| rest.strip_prefix(b"xref".as_slice()))
        else {
            continue;
        };
        // §7.5.4 gives the subsection header as two integers, so the first byte of what follows
        // the separator is a decimal digit. Anything else — the `trailer` keyword of a section
        // with no subsection, or the end of the window — is not a header for the separator to
        // be judged against.
        let Some(header_at) = after.iter().position(|byte| !is_white_space(*byte)) else {
            continue;
        };
        if !after.get(header_at).is_some_and(u8::is_ascii_digit) {
            continue;
        }
        let separator = after.get(..header_at).unwrap_or_default();
        if matches!(separator, b"\r" | b"\n" | b"\r\n") {
            continue;
        }
        findings.record(
            Where::file().named("xref"),
            format!(
                "the xref keyword of the cross-reference section at byte {} and the subsection \
                 header after it are separated by {} rather than by a single end-of-line marker",
                section.offset,
                describe_separator(separator),
            ),
        );
    }
}

/// How a separator that is not a single end-of-line marker is named in a finding.
///
/// A witness a reader can act on: "two line feeds" and "a space and a line feed" are different
/// edits to the file, and a byte count alone would send them looking for the difference.
fn describe_separator(separator: &[u8]) -> String {
    if separator.is_empty() {
        return "nothing".to_owned();
    }
    let named: Vec<&str> = separator
        .iter()
        .map(|byte| match byte {
            b'\r' => "a carriage return",
            b'\n' => "a line feed",
            b' ' => "a space",
            b'\t' => "a tab",
            12 => "a form feed",
            0 => "a null",
            _ => "a byte",
        })
        .collect();
    named.join(" and ")
}

/// ISO 19005-2 section 6.1.9, ISO 19005-4 section 6.1.8.
///
/// **The one rule in this tranche that reads the file's bytes rather than its objects**, because
/// that is what it is about: the same document, written with a space where an end-of-line marker
/// belongs, parses to exactly the same objects.
///
/// An object stored inside an object stream has no `N G obj` header of its own and is skipped,
/// which is not an exemption this crate grants but the shape of the construct: ISO 32000-2
/// §7.5.7 puts those objects in a stream's data, where no such keywords exist.
///
/// # Where the two keywords are read
///
/// The header is read at the offset the table gives, a window at each. The `endobj` is where the
/// object's own syntax ends ([`object_syntax`], shared with the hexadecimal rows) or, for a
/// stream, after its data; an object no section names, standing between two that are named, is
/// not taken for the one before it (ADR 9629).
fn indirect_object_syntax(exam: &Examination<'_>, findings: &mut Findings) {
    // What the reader repaired here is read from its log (ADR 3477), beside the bytes: an object
    // with no `endobj` is one of those.
    crate::repairs::record_logged(exam, "file-structure/indirect-object-syntax", findings);
    let document = exam.document;
    for object in exam.object_syntax() {
        if object_header(document, object.start, object.id, findings)
            && let Some(at) = object.endobj
        {
            end_of_object(document, object.id, at, findings);
        }
    }
}

/// Checks the `N G obj` at one object's offset, and reports what the clause forbids there.
///
/// False where the offset does not lead to this object's header at all — a cross-reference
/// entry pointing somewhere else is a different fault, reported by `pdf_syntax`, and reading a
/// requirement's verdict off bytes that are not the object's would be worse than saying nothing.
fn object_header(document: &Document, start: usize, id: ObjectId, findings: &mut Findings) -> bool {
    // Two bytes before the offset, which is what "preceded by an EOL marker" asks about.
    let back = start.saturating_sub(2);
    let head = document
        .bytes()
        .read(back..start.saturating_add(HEADER_WINDOW));
    let mut lexer = Lexer::at(&head, start.saturating_sub(back));

    lexer.skip_whitespace();
    let number_at = lexer.position();
    let Some(Token::Integer(stated)) = lexer.next_token() else {
        return false;
    };
    if stated != i64::from(id.number) {
        return false;
    }
    let number_end = lexer.position();

    lexer.skip_whitespace();
    let generation_at = lexer.position();
    let Some(Token::Integer(_)) = lexer.next_token() else {
        return false;
    };
    let generation_end = lexer.position();

    lexer.skip_whitespace();
    let keyword_at = lexer.position();
    let Some(Token::Keyword(b"obj")) = lexer.next_token() else {
        return false;
    };
    let keyword_end = lexer.position();

    let single = |gap: &[u8]| gap.len() == 1 && is_white_space(gap[0]);
    if !head.get(number_end..generation_at).is_some_and(single) {
        findings.record(
            Where::object(id),
            "an object number and generation number are not separated by a single white-space \
             character",
        );
    }
    if !head.get(generation_end..keyword_at).is_some_and(single) {
        findings.record(
            Where::object(id),
            "a generation number and the obj keyword are not separated by a single white-space \
             character",
        );
    }
    if back.saturating_add(number_at) > 0
        && !head
            .get(number_at.saturating_sub(1))
            .is_some_and(|byte| is_end_of_line(*byte))
    {
        findings.record(
            Where::object(id),
            "an object number is not preceded by an end-of-line marker",
        );
    }
    // A window that ran out is not evidence of anything; only a byte that is there and is not an
    // end-of-line marker is.
    if let Some(byte) = head.get(keyword_end)
        && !is_end_of_line(*byte)
    {
        findings.record(
            Where::object(id),
            "an obj keyword is not followed by an end-of-line marker",
        );
    }
    true
}

/// Checks the line endings around the `endobj` at `keyword` that closes one object.
fn end_of_object(document: &Document, id: ObjectId, keyword: usize, findings: &mut Findings) {
    let from = keyword.saturating_sub(1);
    let at = keyword.saturating_sub(from);
    let tail = document.bytes().read(from..keyword.saturating_add(7));
    if at > 0
        && !tail
            .get(at.saturating_sub(1))
            .is_some_and(|byte| is_end_of_line(*byte))
    {
        findings.record(
            Where::object(id),
            "an endobj keyword is not preceded by an end-of-line marker",
        );
    }
    if let Some(byte) = tail.get(at.saturating_add(6))
        && !is_end_of_line(*byte)
    {
        findings.record(
            Where::object(id),
            "an endobj keyword is not followed by an end-of-line marker",
        );
    }
}

/// ISO 32000-2 §8.9.7's Table 92, the filters an inline image may name.
///
/// Shorter than [`STANDARD_FILTERS`] by three, and §8.9.7 says why in its own voice: the three it
/// leaves out — `JBIG2Decode`, `Crypt` and `JPXDecode` — are absent from Table 92 because that
/// clause forbids their use with inline images at all.
const INLINE_IMAGE_FILTERS: &[&str] = &[
    "ASCIIHexDecode",
    "ASCII85Decode",
    "LZWDecode",
    "FlateDecode",
    "RunLengthDecode",
    "CCITTFaxDecode",
    "DCTDecode",
];

/// ISO 19005-2 section 6.1.10, ISO 19005-4 section 6.1.9.
///
/// **The two parts point at different tables, and the difference is real.** Part 2 forbids "a
/// value not listed in ISO 32000-1:2008, Table 6", which is the ten standard stream filters;
/// part 4 forbids one not listed in ISO 32000-2 §8.9.7's Table 92, which is the seven an inline
/// image may use. `JPXDecode` in an inline image is therefore outside part 4's list and inside
/// part 2's — so the permitted set is chosen by the target rather than shared.
///
/// The names arrive expanded: `crate::survey` reads inline images through
/// `pdf_model::inline_image`, which turns Table 92's abbreviations into their full spellings, so
/// `/F /LZW` is seen here as `LZWDecode`. A name the table never listed is passed through
/// unchanged, which is exactly the case this rule exists to catch.
fn inline_image_filters(exam: &Examination<'_>, findings: &mut Findings) {
    let allowed: &[&str] = match exam.target.part() {
        Part::Two => STANDARD_FILTERS,
        Part::Four => INLINE_IMAGE_FILTERS,
    };
    for (page, dict) in exam.survey().inline_images() {
        let stated = dict.get("Filter");
        let listed: Vec<&Name> = match stated {
            Some(Object::Name(name)) => vec![name],
            Some(Object::Array(items)) => items.iter().filter_map(Object::as_name).collect(),
            _ => Vec::new(),
        };
        for name in listed {
            let spelt = String::from_utf8_lossy(name.as_bytes()).into_owned();
            let forbidden = spelt == "LZWDecode" || spelt == "Crypt";
            if forbidden || !allowed.contains(&spelt.as_str()) {
                findings.record(
                    Where::page(*page).named(spelt),
                    "an inline image names a filter this part forbids there",
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use pdf_syntax::serialize::flate_encode;
    use pdf_syntax::{Dictionary, Document, Limits, Name, Object, ObjectId};

    use crate::Examination;
    use crate::finding::Findings;
    use crate::target::Target;

    use super::{
        LARGEST_INTEGER, LONGEST_NAME, LONGEST_STRING, SMALLEST_INTEGER, ascii_stage_cut_short,
        character_identifiers, cross_reference_keyword_line_endings, crypt_filter_is_identity,
        document_information_dictionary_needs_piece_info, for_each_value,
        hexadecimal_string_digits, hexadecimal_string_holds_only_digits, indirect_object_syntax,
        integer_values, name_lengths, nothing_after_the_end, page_object_states_type_page,
        page_tree_holds_a_page_it_counts, page_tree_kids_name_dictionaries,
        page_tree_node_count_is_an_integer, page_tree_node_kids_is_an_array,
        page_tree_root_states_no_parent, real_values, shortened, stream_filters_are_standard,
        stream_keyword_line_endings, stream_length_matches_the_data, string_lengths,
    };

    /// Builds a dictionary from pairs, for the small hand-made objects the tests walk.
    fn dictionary(entries: &[(&str, Object)]) -> Dictionary {
        let mut dict = Dictionary::new();
        for (key, value) in entries {
            dict.insert(Name::new(key.as_bytes().to_vec()), value.clone());
        }
        dict
    }

    #[test]
    fn a_walk_sees_every_key_once_and_every_value_once() {
        let object = Object::Dictionary(dictionary(&[
            (
                "Kids",
                Object::Array(vec![Object::Integer(1), Object::Integer(2)].into()),
            ),
            ("Name", Object::Name(Name::new(b"Bare".to_vec()))),
        ]));
        let mut keys = Vec::new();
        let mut integers = Vec::new();
        for_each_value(&object, 0, 8, &mut |key, value| {
            if let Some(key) = key {
                keys.push(String::from_utf8_lossy(key.as_bytes()).into_owned());
            }
            if let Object::Integer(number) = value {
                integers.push(*number);
            }
        });
        keys.sort();
        assert_eq!(keys, vec!["Kids".to_owned(), "Name".to_owned()]);
        assert_eq!(integers, vec![1, 2], "an array's elements are values too");
    }

    #[test]
    fn the_limits_are_the_ones_the_clause_states() {
        // Read off ISO 19005-2 section 6.1.13 rather than remembered: the boundary values
        // themselves conform, and only what lies beyond them does not.
        assert_eq!(LARGEST_INTEGER, 2_147_483_647);
        assert_eq!(SMALLEST_INTEGER, -2_147_483_648);
        assert_eq!(LONGEST_STRING, 32_767);
        assert_eq!(LONGEST_NAME, 127);
    }

    /// A file assembled from object bodies, with a cross-reference table over them.
    ///
    /// The rule under test is about the file's *bytes*, so the fixture has to be a file the
    /// real parser opens at the real offsets rather than a hand-built object.
    fn document_of(objects: &[&str]) -> Document {
        use std::fmt::Write as _;
        let mut out = String::from("%PDF-1.7\n");
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            let number = index.saturating_add(1);
            let _ = writeln!(out, "{number} 0 obj\n{body}\nendobj");
        }
        let start = out.len();
        let size = objects.len().saturating_add(1);
        let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
        for offset in &offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer << /Size {size} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
        );
        Document::open(out.into_bytes()).unwrap_or_else(|_| Document::empty())
    }

    /// What one predicate said about one document held to PDF/A-2b.
    fn judged(document: &Document, rule: fn(&Examination<'_>, &mut Findings)) -> Findings {
        let mut findings = Findings::default();
        rule(
            &Examination::new(document, Target::Two(crate::target::Level::B)),
            &mut findings,
        );
        findings
    }

    /// §7.3.8 admits `stream` followed by CRLF or by LF, and nothing else — so a lone carriage
    /// return fails, and so does a space before the marker.
    #[test]
    fn a_stream_keyword_is_followed_by_one_of_two_markers_and_no_other() {
        let good = document_of(&[
            "<< /Type /Catalog >>",
            "<< /Length 4 >>\nstream\r\nabcd\r\nendstream",
            "<< /Length 4 >>\nstream\nabcd\nendstream",
        ]);
        assert!(judged(&good, stream_keyword_line_endings).met());

        let carriage_return = document_of(&[
            "<< /Type /Catalog >>",
            "<< /Length 4 >>\nstream\rabcd\r\nendstream",
        ]);
        let findings = judged(&carriage_return, stream_keyword_line_endings);
        assert_eq!(findings.seen(), 1);
        assert!(
            findings.kept()[0]
                .what
                .contains("stream keyword is followed")
        );

        let extra_space = document_of(&[
            "<< /Type /Catalog >>",
            "<< /Length 4 >>\nstream \nabcd\r\nendstream",
        ]);
        assert_eq!(judged(&extra_space, stream_keyword_line_endings).seen(), 1);
    }

    /// The second sentence: an `endstream` that follows the data with nothing between them.
    #[test]
    fn an_endstream_keyword_wants_an_end_of_line_marker_before_it() {
        let touching = document_of(&[
            "<< /Type /Catalog >>",
            "<< /Length 4 >>\nstream\r\nabcdendstream",
        ]);
        let findings = judged(&touching, stream_keyword_line_endings);
        assert_eq!(findings.seen(), 1);
        assert!(findings.kept()[0].what.contains("endstream keyword"));
    }

    /// A stream whose data spells the keyword is still measured from where its data ends,
    /// which is why the search starts at the length rather than at the `stream` keyword.
    #[test]
    fn data_that_spells_the_keyword_does_not_move_where_the_keyword_is_looked_for() {
        let awkward = document_of(&[
            "<< /Type /Catalog >>",
            "<< /Length 15 >>\nstream\r\nendstream x\r\n\r\nendstream",
        ]);
        assert!(judged(&awkward, stream_keyword_line_endings).met());
    }

    /// The bytes [`document_of`] writes for these objects, with `trailer` added to its trailer
    /// dictionary and `tail` in place of its last line.
    fn file_ending(objects: &[&str], trailer: &str, tail: &[u8]) -> Vec<u8> {
        use std::fmt::Write as _;
        let mut out = String::from("%PDF-2.0\n");
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            let number = index.saturating_add(1);
            let _ = writeln!(out, "{number} 0 obj\n{body}\nendobj");
        }
        let start = out.len();
        let size = objects.len().saturating_add(1);
        let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
        for offset in &offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer << /Size {size} /Root 1 0 R /ID [<AA> <BB>]{trailer} >>\nstartxref\n{start}\n"
        );
        let mut bytes = out.into_bytes();
        bytes.extend_from_slice(tail);
        bytes
    }

    /// What one predicate said about one document held to `target`.
    fn judged_at(
        document: &Document,
        target: Target,
        rule: fn(&Examination<'_>, &mut Findings),
    ) -> Findings {
        let mut findings = Findings::default();
        rule(&Examination::new(document, target), &mut findings);
        findings
    }

    /// ISO 19005-4 section 6.1.3 forbids data after the last end-of-file marker as ISO 32000-2
    /// §7.5.5 describes it, and that clause makes the marker the whole of the file's last line.
    /// The line's own end-of-line marker is the most that may follow it; a second one is a line
    /// of its own, and a space or a NUL is a byte of the marker's line that is not the marker.
    #[test]
    fn only_one_end_of_line_marker_may_follow_the_last_end_of_file_marker() {
        let plain = Target::Four(crate::target::Flavour::Plain);
        let verdict = |tail: &[u8]| {
            let bytes = file_ending(&["<< /Type /Catalog >>"], "", tail);
            let document = Document::open(bytes).expect("the fixture opens");
            judged_at(&document, plain, nothing_after_the_end).seen()
        };
        for conforming in [
            &b"%%EOF"[..],
            b"%%EOF\n",
            b"%%EOF\r",
            b"%%EOF\r\n",
            b"%%EOF\n%%EOF\n",
        ] {
            assert_eq!(verdict(conforming), 0, "{}", conforming.escape_ascii());
        }
        let some_data = |count: usize| {
            let mut tail = b"%%EOF\n".to_vec();
            tail.extend(b"SomeData".iter().copied().cycle().take(count));
            tail
        };
        for failing in [
            b"".to_vec(),
            b"%%EOF\n\n".to_vec(),
            b"%%EOF\r\n\r\n".to_vec(),
            b"%%EOF ".to_vec(),
            b"%%EOF\t\n".to_vec(),
            b"%%EOF\0".to_vec(),
            b"%%EOF\n\0\0\0".to_vec(),
            some_data(8),
            some_data(64),
            some_data(1000),
        ] {
            assert_eq!(verdict(&failing), 1, "{}", failing.escape_ascii());
        }
    }

    /// ISO 19005-4 section 6.1.3's `/Info` and `/PieceInfo`, read as ISO 32000-2 §7.3.10 reads a
    /// reference to an object that is not there: as the null object, which §7.3.7 makes the
    /// same as an absent entry.
    #[test]
    fn an_info_or_piece_info_naming_no_object_states_nothing() {
        let plain = Target::Four(crate::target::Flavour::Plain);
        let verdict = |objects: &[&str], trailer: &str| {
            let bytes = file_ending(objects, trailer, b"%%EOF\n");
            let document = Document::open(bytes).expect("the fixture opens");
            judged_at(
                &document,
                plain,
                document_information_dictionary_needs_piece_info,
            )
            .seen()
        };
        let info = "<< /ModDate (D:20200101000000Z) >>";
        assert_eq!(
            verdict(&["<< /Type /Catalog >>"], " /Info 9 0 R"),
            0,
            "an Info naming no object states no information dictionary"
        );
        assert_eq!(
            verdict(
                &["<< /Type /Catalog /PieceInfo 9 0 R >>", info],
                " /Info 2 0 R"
            ),
            1,
            "a PieceInfo naming no object licenses nothing"
        );
        assert_eq!(
            verdict(
                &["<< /Type /Catalog /PieceInfo << >> >>", info],
                " /Info 2 0 R"
            ),
            0
        );
    }

    /// ISO 19005-2 section 6.1.7.1 and ISO 19005-4 section 6.1.6.1 count Length from the line
    /// feed after `stream` to the end-of-line marker before `endstream`, so the bytes at the
    /// stated end are one end-of-line marker and the keyword — whatever the parser would have
    /// tolerated in their place.
    #[test]
    fn a_stream_length_ends_at_the_end_of_line_marker_before_endstream() {
        let verdict = |stream: &str, target: Target| {
            let document = document_of(&["<< /Type /Catalog >>", stream]);
            judged_at(&document, target, stream_length_matches_the_data).seen()
        };
        for target in [
            Target::Two(crate::target::Level::B),
            Target::Four(crate::target::Flavour::Plain),
        ] {
            for conforming in [
                "<< /Length 5 >>\nstream\n0 0 m\nendstream",
                "<< /Length 5 >>\nstream\r\n0 0 m\r\nendstream",
                "<< /Length 5 >>\nstream\n0 0 m\rendstream",
                "<< /Length 0 >>\nstream\n\nendstream",
            ] {
                assert_eq!(
                    verdict(conforming, target),
                    0,
                    "{conforming:?} at {target:?}"
                );
            }
            for failing in [
                // The end-of-line marker before endstream counted as data.
                "<< /Length 6 >>\nstream\n0 0 m\nendstream",
                // Two end-of-line markers, one of them uncounted data.
                "<< /Length 5 >>\nstream\n0 0 m\n\nendstream",
                // Blanks the data ends with, left out of the count.
                "<< /Length 5 >>\nstream\n0 0 m  \nendstream",
                // A Length longer than the data.
                "<< /Length 9 >>\nstream\n0 0 m\nendstream",
            ] {
                assert_eq!(verdict(failing, target), 1, "{failing:?} at {target:?}");
            }
        }
    }

    /// ISO 19005-2 section 6.1.13 bounds every name the file holds, however deep it is nested,
    /// and the walk reaches every depth the parser built.
    #[test]
    fn a_long_name_nested_seventy_arrays_deep_is_still_judged() {
        let name = "N".repeat(200);
        let nested = format!("{}/{name}{}", "[".repeat(70), "]".repeat(70));
        let document = document_of(&[&format!("<< /Type /Catalog /Deep {nested} >>")]);
        assert_eq!(judged(&document, name_lengths).seen(), 1);
    }

    /// A file of the objects written exactly as given, header to `endobj` and what follows it, so
    /// that a test of the bytes around an object's keywords chooses every one of them.
    fn document_written(objects: &[&str]) -> Document {
        use std::fmt::Write as _;
        let mut out = String::from("%PDF-1.7\n");
        let mut offsets = Vec::new();
        for object in objects {
            offsets.push(out.len());
            out.push_str(object);
        }
        let start = out.len();
        let size = objects.len().saturating_add(1);
        let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
        for offset in &offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer << /Size {size} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
        );
        Document::open(out.into_bytes()).unwrap_or_else(|_| Document::empty())
    }

    /// ISO 19005-2 section 6.1.7.2 and ISO 19005-4 section 6.1.6.2 admit the `Crypt` filter only
    /// where its decode parameters name `Identity`, and ISO 32000-2 §7.4.10 makes `Identity` the
    /// default where none is named; the pairing of a filter array with its parameters is §7.4.1's.
    #[test]
    fn a_crypt_filter_passes_only_as_identity() {
        let stream = |dict: &str| {
            document_of(&[
                "<< /Type /Catalog >>",
                &format!("<< /Length 0 {dict} >>\nstream\n\nendstream"),
            ])
        };
        for conforming in [
            "/Filter /Crypt /DecodeParms << /Name /Identity >>",
            "/Filter /Crypt",
            "/Filter [/FlateDecode /Crypt] /DecodeParms [null << /Name /Identity >>]",
        ] {
            let found = judged(&stream(conforming), crypt_filter_is_identity).seen();
            assert_eq!(found, 0, "{conforming}");
        }
        for failing in [
            "/Filter /Crypt /DecodeParms << /Name /StdCF >>",
            "/Filter [/FlateDecode /Crypt] /DecodeParms [null << /Name /StdCF >>]",
        ] {
            let found = judged(&stream(failing), crypt_filter_is_identity).seen();
            assert_eq!(found, 1, "{failing}");
        }
    }

    /// ISO 19005-2 section 6.1.7.2 and ISO 19005-4 section 6.1.6.2 over a stream dictionary closed
    /// by one `>` (ISO 32000-2 §7.3.7 asks for `>>`): the object does not parse and is §7.3.10's
    /// null to the reader, but the filter its bytes name is the file's, and the row names it. A
    /// standard filter in the same damaged dictionary is not reported.
    #[test]
    fn a_filter_named_in_an_object_that_does_not_parse_is_reported() {
        let damaged = |filter: &str| {
            document_of(&[
                "<< /Type /Catalog >>",
                &format!("<<\n/Length 3\n/Filter {filter}\n>\nstream\nxyz\nendstream"),
            ])
        };
        let unknown = damaged("/XXXDecode");
        assert_eq!(
            unknown.get(ObjectId::new(2, 0)),
            Object::Null,
            "the reader reads null"
        );
        let found = judged(&unknown, stream_filters_are_standard);
        let named: Vec<(Option<ObjectId>, Option<String>)> = found
            .kept()
            .iter()
            .map(|finding| (finding.place.object, finding.place.name.clone()))
            .collect();
        assert_eq!(
            named,
            vec![(Some(ObjectId::new(2, 0)), Some("XXXDecode".to_owned()))]
        );
        let chain = damaged("[/FlateDecode /XXXDecode]");
        assert_eq!(judged(&chain, stream_filters_are_standard).seen(), 1);
        let standard = damaged("/FlateDecode");
        assert_eq!(judged(&standard, stream_filters_are_standard).seen(), 0);
    }

    /// ISO 19005-2 section 6.1.9 and ISO 19005-4 section 6.1.8: one white-space character between
    /// the object number and the generation and between the generation and `obj`, and end-of-line
    /// markers around the keywords. Two spaces before `obj`, or `endobj` on the line of the
    /// value, is each one fault.
    #[test]
    fn an_indirect_object_header_is_separated_by_single_white_space() {
        let catalog = "1 0 obj\n<< /Type /Catalog >>\nendobj\n";
        for (written, expected) in [
            ("2 0 obj\n<< /N 1 >>\nendobj\n", 0),
            ("2 0  obj\n<< /N 1 >>\nendobj\n", 1),
            ("2 0 obj\n<< /N 1 >> endobj\n", 1),
        ] {
            let document = document_written(&[catalog, written]);
            let found = judged(&document, indirect_object_syntax).seen();
            assert_eq!(found, expected, "{written:?}");
        }
    }

    /// ISO 19005-2 section 6.1.13's integer range is the 32-bit one, both ends inclusive.
    #[test]
    fn an_integer_one_past_either_end_of_the_range_fails() {
        let catalog = |entries: &str| document_of(&[&format!("<< /Type /Catalog {entries} >>")]);
        let at_the_ends = catalog(&format!("/Big {LARGEST_INTEGER} /Small {SMALLEST_INTEGER}"));
        assert_eq!(judged(&at_the_ends, integer_values).seen(), 0);
        let past = catalog(&format!(
            "/Big {} /Small {}",
            LARGEST_INTEGER + 1,
            SMALLEST_INTEGER - 1
        ));
        assert_eq!(judged(&past, integer_values).seen(), 2);
    }

    /// ISO 19005-2 section 6.1.13's real range: no magnitude above ±3.403×10^38 and none nearer
    /// zero than ±1.175×10^-38, zero itself excepted (the row's comment argues the exception).
    /// ISO 32000-2 §7.3.3 writes a real without an exponent, so the fixtures spell the digits.
    #[test]
    fn a_real_past_either_magnitude_fails_and_zero_does_not() {
        let zeros = |count: usize| "0".repeat(count);
        let catalog = |entries: &str| document_of(&[&format!("<< /Type /Catalog {entries} >>")]);
        let inside = catalog(&format!(
            "/Big 340{}.0 /Small -0.{}1176 /Zero 0.0",
            zeros(36),
            zeros(37)
        ));
        assert_eq!(judged(&inside, real_values).seen(), 0);
        let outside = catalog(&format!(
            "/Big -341{}.0 /Small 0.{}1174",
            zeros(36),
            zeros(37)
        ));
        assert_eq!(judged(&outside, real_values).seen(), 2);
    }

    /// ISO 19005-2 section 6.1.13: no string longer than 32767 bytes, anywhere in the file.
    #[test]
    fn a_string_one_byte_past_the_limit_fails() {
        let of = |length: usize| {
            let text = "a".repeat(length);
            document_of(&[&format!("<< /Type /Catalog /Text ({text}) >>")])
        };
        assert_eq!(judged(&of(LONGEST_STRING), string_lengths).seen(), 0);
        assert_eq!(
            judged(&of(LONGEST_STRING.saturating_add(1)), string_lengths).seen(),
            1
        );
    }

    /// ISO 19005-2 section 6.1.13: no CID greater than 65535, read from an embedded `CMap`'s
    /// syntax (`TechNote 0010` A007, as the row's comment says). A `cidrange` whose last code
    /// lands on 65535 passes; one that lands a code past it fails.
    #[test]
    fn an_embedded_cmap_selecting_a_cid_past_65535_fails() {
        let font = |first: u32| {
            let program = format!(
                "/CIDInit /ProcSet findresource begin 12 dict begin begincmap \
                 1 begincodespacerange <0000> <FFFF> endcodespacerange \
                 1 begincidrange <0000> <0001> {first} endcidrange \
                 endcmap end end"
            );
            document_of(&[
                "<< /Type /Catalog >>",
                "<< /Type /Font /Subtype /Type0 /BaseFont /F /Encoding 3 0 R \
                 /DescendantFonts [] >>",
                &format!(
                    "<< /Length {} >>\nstream\n{program}\nendstream",
                    program.len()
                ),
            ])
        };
        assert_eq!(judged(&font(65_534), character_identifiers).seen(), 0);
        assert_eq!(judged(&font(65_535), character_identifiers).seen(), 1);
    }

    /// The same fixture as [`document_of`], with what stands after the `xref` keyword chosen.
    ///
    /// The rule under test is about exactly those bytes, so they are the parameter; every other
    /// byte of the file is the one [`document_of`] writes.
    fn document_with_xref_separator(objects: &[&str], separator: &str) -> Document {
        use std::fmt::Write as _;
        let mut out = String::from("%PDF-1.7\n");
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            let number = index.saturating_add(1);
            let _ = writeln!(out, "{number} 0 obj\n{body}\nendobj");
        }
        let start = out.len();
        let size = objects.len().saturating_add(1);
        let _ = write!(out, "xref{separator}0 {size}\n0000000000 65535 f \n");
        for offset in &offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer << /Size {size} /Root 1 0 R /ID [<AA> <BB>] >>\nstartxref\n{start}\n%%EOF\n"
        );
        Document::open(out.into_bytes()).unwrap_or_else(|_| Document::empty())
    }

    /// ISO 19005-2 section 6.1.4 and ISO 19005-4 section 6.1.4, over the three separators §7.2.3
    /// allows.
    ///
    /// Written as a comparison because an assertion about one file passes for a reader that never
    /// applies the rule: the same document, differing only in the bytes between `xref` and the
    /// subsection header.
    #[test]
    fn the_xref_keyword_takes_one_end_of_line_marker_and_no_other_separator() {
        let objects = ["<< /Type /Catalog >>"];
        for allowed in ["\n", "\r", "\r\n"] {
            let document = document_with_xref_separator(&objects, allowed);
            assert!(
                judged(&document, cross_reference_keyword_line_endings).met(),
                "§7.2.3 makes {allowed:?} an end-of-line marker"
            );
        }
        for forbidden in [" \n", "\n\n", "\n ", "\r\r", "\t\n"] {
            let document = document_with_xref_separator(&objects, forbidden);
            assert!(
                !judged(&document, cross_reference_keyword_line_endings).met(),
                "{forbidden:?} is not a single end-of-line marker"
            );
        }
    }

    /// ISO 19005-2 section 6.1.6, ISO 19005-4 section 6.1.5, and the base standard's §7.3.4.3
    /// beside it.
    ///
    /// The point of the pair: a conforming reader builds the same value from `<414>` as from
    /// `<4140>` and from `<41!2>` as from `<4142>`, so a check reading the objects would pass all
    /// four. These read what the bytes said.
    #[test]
    fn a_hexadecimal_strings_digits_are_judged_as_written_rather_than_as_read() {
        let even = document_of(&["<< /Type /Catalog /Note <4142> >>"]);
        assert!(judged(&even, hexadecimal_string_digits).met());
        assert!(judged(&even, hexadecimal_string_holds_only_digits).met());

        let odd = document_of(&["<< /Type /Catalog /Note <414> >>"]);
        assert!(!judged(&odd, hexadecimal_string_digits).met());
        assert!(
            judged(&odd, hexadecimal_string_holds_only_digits).met(),
            "an odd count is not a stray byte"
        );

        let strayed = document_of(&["<< /Type /Catalog /Note <41!42> >>"]);
        assert!(!judged(&strayed, hexadecimal_string_holds_only_digits).met());

        let literal = document_of(&["<< /Type /Catalog /Note (414) >>"]);
        assert!(
            judged(&literal, hexadecimal_string_digits).met(),
            "a literal string states no hexadecimal digits at all"
        );
    }

    /// A one-page document whose `/Contents` is one `/FlateDecode` stream holding `encoded`.
    fn flate_page(encoded: &[u8]) -> Document {
        use std::fmt::Write as _;
        let mut file = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for body in [
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 4 0 R >>".to_owned(),
            format!(
                "<< /Length {} /Filter /FlateDecode >>\nstream\n",
                encoded.len()
            ),
        ] {
            offsets.push(file.len());
            let number = offsets.len();
            file.extend_from_slice(format!("{number} 0 obj\n{body}").as_bytes());
            if number == 4 {
                file.extend_from_slice(encoded);
                file.extend_from_slice(b"\nendstream");
            }
            file.extend_from_slice(b"\nendobj\n");
        }
        let start = file.len();
        let mut tail = String::from("xref\n0 5\n0000000000 65535 f \n");
        for offset in &offsets {
            let _ = writeln!(tail, "{offset:010} 00000 n ");
        }
        let _ = write!(
            tail,
            "trailer << /Size 5 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
        );
        file.extend_from_slice(tail.as_bytes());
        Document::open(file).unwrap_or_else(|_| Document::empty())
    }

    /// `content` under `/FlateDecode`.
    fn flate(content: &str) -> Vec<u8> {
        flate_encode(content.as_bytes(), 6).unwrap_or_else(|| panic!("a text the encoder refused"))
    }

    /// How many decodes the whole read and the hexadecimal walk run between them once the survey
    /// has read the page, as the memo's misses count them, and whether the walk counted a string
    /// with an odd number of digits.
    fn decodes_after_the_survey(document: &Document) -> (u64, bool) {
        let exam = Examination::new(document, Target::Two(crate::target::Level::B));
        let _ = exam.objects();
        let _ = exam.survey();
        let before = document.decoded_streams().misses;
        exam.read_whole();
        let spans = exam.hexadecimal_spans();
        (
            document.decoded_streams().misses.saturating_sub(before),
            spans.iter().any(|span| span.strings.completed > 0),
        )
    }

    /// A content stream the survey read whole is decoded by neither the whole read nor the
    /// hexadecimal walk (ADR 6325), and one it stepped over an inline image in is decoded once,
    /// by the whole read, whose data the walk takes rather than decoding it again (ADR 6085).
    ///
    /// The content stream is past the decoded memo's budget, which is the case that costs: a memo
    /// keeps no decode that large, so every reader of the data after the survey's window is a run
    /// of its filters, counted as a miss.
    #[test]
    fn a_stream_the_survey_read_whole_is_decoded_by_neither_the_whole_read_nor_the_walk() {
        let budget = Document::empty().decoded_streams().budget;
        let strings = "<414> Tj\n".repeat(budget / 9 + 1);

        let (decodes, counted) = decodes_after_the_survey(&flate_page(&flate(&strings)));
        assert_eq!(decodes, 0, "the survey's window is the one decode");
        assert!(
            counted,
            "the stream's odd strings were counted from the survey's lexing"
        );

        let imaged = format!("BI /W 1 /H 1 /BPC 8 /CS /G ID x EI\n{strings}");
        let (decodes, counted) = decodes_after_the_survey(&flate_page(&flate(&imaged)));
        assert_eq!(
            decodes, 1,
            "the whole read decodes it, and the walk takes that decode"
        );
        assert!(
            counted,
            "the stream's odd strings were counted from that decode"
        );
    }

    /// What the whole read's decode of a page's part adds to the reader's log, where the survey's
    /// window has already read it (ADR 6325, ADR 6357).
    ///
    /// The window's reading of a damaged part logs the class a whole decode of the part logs, at
    /// the same site, and the whole read still decodes the part, because the survey hands none
    /// over. A part read clean is handed over, and its whole decode logs nothing.
    #[test]
    fn a_damaged_part_the_survey_read_is_decoded_again_for_the_log_and_a_clean_one_is_not() {
        let damaged_class = pdf_syntax::repair::STREAM_DATA_DAMAGED.name;
        let logged = |document: &Document| {
            document
                .repairs()
                .iter()
                .any(|repair| repair.class.name == damaged_class)
        };
        let log = |document: &Document| {
            document
                .repairs()
                .iter()
                .map(|repair| (repair.class.name, repair.at))
                .collect::<Vec<_>>()
        };
        let encoded = flate(&"0 0 5 5 re S\n".repeat(4000));
        let damaged = encoded
            .get(..encoded.len() / 2)
            .unwrap_or_else(|| panic!("half of an encoding is within it"));

        let window_alone = flate_page(damaged);
        let exam = Examination::new(&window_alone, Target::Four(crate::target::Flavour::Plain));
        let _ = exam.objects();
        assert!(
            exam.survey().lexed().is_empty(),
            "a part read with damage is not handed over"
        );
        assert!(
            logged(&window_alone),
            "the window's reading logs the damage"
        );
        let surveyed = log(&window_alone);
        exam.read_whole();
        assert_eq!(
            log(&window_alone),
            surveyed,
            "and the whole read's decode logs it at the same site"
        );

        let whole_alone = flate_page(damaged);
        let part = whole_alone.get(ObjectId::new(4, 0));
        let stream = part
            .as_stream()
            .unwrap_or_else(|| panic!("object 4 is the page's part"));
        let _ = whole_alone.decoded_stream_data_reported(stream);
        assert!(
            logged(&whole_alone),
            "a whole decode logs the damage itself"
        );

        let clean = flate_page(&encoded);
        let exam = Examination::new(&clean, Target::Four(crate::target::Flavour::Plain));
        let _ = exam.objects();
        assert_eq!(
            exam.survey().lexed().len(),
            1,
            "a part read clean is handed over"
        );
        let surveyed = log(&clean);
        exam.read_whole();
        assert_eq!(
            log(&clean),
            surveyed,
            "and the whole read adds nothing to the log"
        );
    }

    /// The same rules over a content stream, which is where the corpus's witnesses write it.
    ///
    /// §7.8.2 makes a content stream's operands direct objects, so a text-showing operator's
    /// hexadecimal string is one — and it is invisible to a walk of the file's indirect objects,
    /// which is why this rule reads the decoded content as well.
    #[test]
    fn a_hexadecimal_string_inside_a_content_stream_is_judged_too() {
        let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 4 0 R >>";
        let show = |text: &str| {
            format!(
                "<< /Length {} >>\nstream\nBT {text} Tj ET\nendstream",
                text.len() + 9
            )
        };
        let good = document_of(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
            page,
            &show("<4142>"),
        ]);
        assert!(judged(&good, hexadecimal_string_digits).met());

        let odd = document_of(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
            page,
            &show("<41425>"),
        ]);
        assert!(!judged(&odd, hexadecimal_string_digits).met());
    }

    /// ISO 32000-2 §7.7.3.2's Table 30, at section 5.1: `/Kids` a required array and `/Count` a
    /// required integer at every node the catalog's `/Pages` reaches; a kid stating neither
    /// `/Kids` nor `/Type /Pages` is a leaf and is held to neither.
    #[test]
    fn a_page_tree_node_is_held_to_table_30s_two_entries() {
        let catalog = "<< /Type /Catalog /Pages 2 0 R >>";
        let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>";
        let sound = document_of(&[
            catalog,
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Pages /Parent 2 0 R /Kids [4 0 R 2 0 R] /Count 5 0 R >>",
            page,
            "1",
        ]);
        assert!(judged(&sound, page_tree_node_kids_is_an_array).met());
        assert!(
            judged(&sound, page_tree_node_count_is_an_integer).met(),
            "an indirect integer is an integer, and the kid naming the root is a cycle stepped over"
        );

        // `poppler-91414-0-53.pdf`'s shape: the root's `/Count` names a stream.
        let streamed = document_of(&[
            catalog,
            "<< /Type /Pages /Kids [4 0 R] /Count 3 0 R >>",
            "<< /Length 1 >>\nstream\n2\nendstream",
            page,
        ]);
        let found = judged(&streamed, page_tree_node_count_is_an_integer);
        assert_eq!(found.kept().len(), 1);
        assert_eq!(
            found.kept()[0].place.object.map(|id| id.number),
            Some(2),
            "the node is named, so the converter can restate it there"
        );
        assert!(judged(&streamed, page_tree_node_kids_is_an_array).met());

        // `T02-02_008`'s shape, one level down: a nested node with no `/Count`.
        let nested = document_of(&[
            catalog,
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Pages /Parent 2 0 R /Kids [4 0 R] >>",
            page,
        ]);
        let found = judged(&nested, page_tree_node_count_is_an_integer);
        assert_eq!(found.kept().len(), 1);
        assert_eq!(found.kept()[0].place.object.map(|id| id.number), Some(3));
        assert_eq!(found.kept()[0].what, "a page tree node states no Count");

        // `poppler-937-0-fuzzed.pdf`'s shape: a declared node whose `/Kids` is a bare reference.
        let bare = document_of(&[catalog, "<< /Type /Pages /Kids 3 0 R /Count 1 >>", page]);
        let found = judged(&bare, page_tree_node_kids_is_an_array);
        assert_eq!(found.kept().len(), 1);
        assert_eq!(
            found.kept()[0].what,
            "a page tree node's Kids is not an array"
        );
        assert!(judged(&bare, page_tree_node_count_is_an_integer).met());

        let childless = document_of(&[catalog, "<< /Type /Pages /Count 1 >>"]);
        assert!(!judged(&childless, page_tree_node_kids_is_an_array).met());

        let untyped_leaf = document_of(&[
            catalog,
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        ]);
        assert!(judged(&untyped_leaf, page_tree_node_kids_is_an_array).met());
        assert!(judged(&untyped_leaf, page_tree_node_count_is_an_integer).met());
    }

    /// ISO 32000-2 §7.7.3.2's Table 30, at section 5.1: `/Parent` "not permitted in the root
    /// node", and every `/Kids` entry a child, which an entry resolving to no dictionary is not.
    /// `PDFBOX-6040-nodeloop.pdf`'s shape: a root naming itself as its parent and listing a kid
    /// the file does not hold, which §7.3.10 makes the null object.
    #[test]
    fn a_root_stating_parent_and_a_kid_naming_no_dictionary_fail_table_30() {
        let catalog = "<< /Type /Catalog /Pages 2 0 R >>";
        let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>";
        let sound = document_of(&[
            catalog,
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Pages /Parent 2 0 R /Kids [4 0 R] /Count 1 >>",
            page,
        ]);
        assert!(
            judged(&sound, page_tree_root_states_no_parent).met(),
            "the control: the node below the root states its parent, as the row requires"
        );
        assert!(judged(&sound, page_tree_kids_name_dictionaries).met());

        let looped = document_of(&[
            catalog,
            "<< /Type /Pages /Parent 2 0 R /Kids [3 0 R 9 0 R null] /Count 2 >>",
            page,
        ]);
        let found = judged(&looped, page_tree_root_states_no_parent);
        assert_eq!(found.kept().len(), 1);
        assert_eq!(found.kept()[0].place.object.map(|id| id.number), Some(2));
        let found = judged(&looped, page_tree_kids_name_dictionaries);
        assert_eq!(found.kept().len(), 1, "one finding for the node");
        assert_eq!(
            found.kept()[0].what,
            "entry 1 of a page tree node's Kids names no dictionary, and 1 more entries do not \
             either"
        );
        assert!(
            judged(&looped, page_tree_node_kids_is_an_array).met(),
            "the array itself is one"
        );

        // A kid naming a number one level down is named at the node that lists it.
        let nested = document_of(&[
            catalog,
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Pages /Parent 2 0 R /Kids [4 0 R 5 0 R] /Count 1 >>",
            page,
            "7",
        ]);
        let found = judged(&nested, page_tree_kids_name_dictionaries);
        assert_eq!(found.kept().len(), 1);
        assert_eq!(found.kept()[0].place.object.map(|id| id.number), Some(3));
    }

    /// A root counting one page where none is held fails the `/Count` row's narrowing with the
    /// sentence the converter refuses with; a root counting two where one is held, and a root
    /// counting none, do not (`doc/questions/A775`).
    #[test]
    fn a_root_counting_a_page_where_none_is_held_is_failed_with_the_shared_sentence() {
        let catalog = "<< /Type /Catalog /Pages 2 0 R >>";
        let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>";
        let none = document_of(&[catalog, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>", "7"]);
        let found = judged(&none, page_tree_holds_a_page_it_counts);
        assert_eq!(found.kept().len(), 1);
        assert_eq!(found.kept()[0].place.object.map(|id| id.number), Some(2));
        assert_eq!(
            found.kept()[0].what,
            crate::NoPageHeld::of(&none)
                .expect("the shape under test")
                .to_string()
        );
        let some = document_of(&[
            catalog,
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
            page,
            "7",
        ]);
        assert!(judged(&some, page_tree_holds_a_page_it_counts).met());
        let empty = document_of(&[catalog, "<< /Type /Pages /Kids [] /Count 0 >>"]);
        assert!(judged(&empty, page_tree_holds_a_page_it_counts).met());
    }

    /// ISO 32000-2 §7.7.3.3's Table 31: a leaf of the tree states `/Type /Page`. The format
    /// corpus's `T02-03_001_page-object-no-type` and `_002_page-object-wrong-type` are the two
    /// shapes; a node declaring `/Type /Pages` is no leaf, and a leaf named twice is named once.
    #[test]
    fn a_page_object_states_type_page() {
        let catalog = "<< /Type /Catalog /Pages 2 0 R >>";
        for (page, what) in [
            (
                "<< /Parent 2 0 R /MediaBox [0 0 100 100] >>",
                "a page object states no Type",
            ),
            (
                "<< /Type /Font /Parent 2 0 R /MediaBox [0 0 100 100] >>",
                "a page object's Type is not the name Page",
            ),
            (
                "<< /Type 4 /Parent 2 0 R /MediaBox [0 0 100 100] >>",
                "a page object's Type is not the name Page",
            ),
        ] {
            let twice = document_of(&[
                catalog,
                "<< /Type /Pages /Kids [3 0 R 3 0 R] /Count 2 >>",
                page,
                "/Page",
            ]);
            let found = judged(&twice, page_object_states_type_page);
            assert_eq!(found.kept().len(), 1, "{page}");
            assert_eq!(found.kept()[0].what, what);
        }
        let typed = document_of(&[
            catalog,
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
            "<< /Type /Pages /Parent 2 0 R /Count 0 >>",
        ]);
        assert!(judged(&typed, page_object_states_type_page).met());
    }

    /// A node listing a hundred thousand nulls has one fault in it, and the row says so once: the
    /// array is read once per node, as the walk reads it, so a hostile `/Kids` costs what the walk
    /// already cost and the report one finding.
    #[test]
    fn a_kids_array_of_a_hundred_thousand_nulls_is_one_finding() {
        let nulls = "null ".repeat(100_000);
        let hostile = document_of(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            &format!("<< /Type /Pages /Kids [3 0 R {nulls}] /Count 1 >>"),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
        ]);
        let found = judged(&hostile, page_tree_kids_name_dictionaries);
        assert_eq!(found.kept().len(), 1);
        assert_eq!(
            found.kept()[0].what,
            "entry 1 of a page tree node's Kids names no dictionary, and 99999 more entries do \
             not either"
        );
    }

    #[test]
    fn a_report_names_a_long_value_without_carrying_it() {
        let long = vec![b'x'; 40_000];
        let named = shortened(&long);
        assert!(
            named.len() < 100,
            "the report holds a witness, not a payload"
        );
        assert!(named.contains("40000"), "and says how long the value was");
    }
    /// What a chain's innermost stage emits.
    const STAGE: usize = 64 * 1024;

    /// A file whose object 4 is `stream` under `dict`, opened with `max_stream_len` as its bound.
    fn document_with_stream(dict: &str, stream: &[u8], max_stream_len: usize) -> Document {
        let mut out = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for chunk in [
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n",
            "2 0 obj\n<< /Type /Pages /Count 1 /Kids [3 0 R] >>\nendobj\n",
            "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>\nendobj\n",
        ] {
            offsets.push(out.len());
            out.extend_from_slice(chunk.as_bytes());
        }
        offsets.push(out.len());
        out.extend_from_slice(
            format!("4 0 obj\n<< {dict} /Length {} >>\nstream\n", stream.len()).as_bytes(),
        );
        out.extend_from_slice(stream);
        out.extend_from_slice(b"\nendstream\nendobj\n");
        let table = out.len();
        out.extend_from_slice(b"xref\n0 5\n0000000000 65535 f \n");
        for offset in offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!("trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n").as_bytes(),
        );
        let limits = Limits {
            max_stream_len,
            ..Limits::default()
        };
        Document::open_with_limits(out, limits).expect("the file is well formed")
    }

    /// What [`ascii_stage_cut_short`] answers for object 4 under `bound`: two `FlateDecode` stages,
    /// each emitting a little more than `2 × STAGE` hexadecimal digits with no `>`, and the
    /// `ASCIIHexDecode` stage behind them emitting [`STAGE`] bytes from them, cut short.
    fn cut_short_under(bound: usize) -> Option<String> {
        let digits = vec![b'0'; 2 * STAGE];
        let inner = flate_encode(&digits, 0).expect("a stored zlib stream of digits");
        let stream = flate_encode(&inner, 9).expect("a compressed zlib stream of stored blocks");
        let document =
            document_with_stream("/Filter [/FlateDecode /FlateDecode /AHx]", &stream, bound);
        let object = document.get(ObjectId::new(4, 0));
        let stream = object.as_stream().expect("object 4 is the stream");
        ascii_stage_cut_short(&document, stream)
    }

    /// **A chain whose stages each fit the bound, but whose sum does not, is not judged**: ISO
    /// 32000-2 §7.3.8.2 Table 5 makes each stage's output the next one's input, and the row spends
    /// the one budget the reader's own chain does (ADR 3949), so the second `FlateDecode` stage is
    /// refused as too large and the `ASCIIHexDecode` stage's cut is never reached. Charged per
    /// stage, every one fits and the row names `AHx`.
    #[test]
    fn a_chain_whose_stages_together_pass_the_bound_is_not_judged_though_each_fits() {
        assert_eq!(cut_short_under(STAGE * 3), None);
    }

    /// The control: the same chain under a bound that holds both stages names the cut stage.
    #[test]
    fn a_chain_whose_stages_together_fit_names_its_cut_ascii_stage() {
        assert_eq!(cut_short_under(STAGE * 6).as_deref(), Some("AHx"));
    }
}
