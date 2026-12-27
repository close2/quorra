//! Everything after metadata: logical structure, embedded files, optional content, alternate
//! presentations, and the document requirements dictionary.
//!
//! ISO 19005-2 section 6.7 to section 6.11 and ISO 19005-4 section 6.8 to section 6.15 — five
//! subclauses in one part and eight in the other, and the mismatch is the interesting thing about
//! this tranche.
//!
//! # Where the two parts part company
//!
//! - **Logical structure is part 2's alone.** Section 6.7 is a full subclause of eight parts and
//!   applies only at Level A, which is why every row in that area carries
//!   `Applies::FromLevel(Level::A)`. ISO 19005-4 section 6.8 replaces the whole of it with two
//!   sentences of encouragement and **states no requirement at all** — not one `shall` — so those
//!   rows are `Clauses::only_two`. Part 2's own subclause is mostly recommendation too: of
//!   everything section 6.7 says, six sentences are `shall` and every one of the things a reader
//!   would call accessibility — alternate descriptions, replacement text, expansions, the default
//!   language — is `should`. Six sentences, six rows.
//! - **Part 4 requires more of an embedded file than part 2 does**, adding `/AFRelationship` to
//!   part 2's `/F` and `/UF`, and then Annexes A and B take the type restriction back off again
//!   for PDF/A-4f and PDF/A-4e. So the row that asks an embedded file to be a PDF/A file binds
//!   the plain profile alone.
//! - **`/AS` in an optional content configuration is forbidden by part 2 and merely ignored by
//!   part 4**, which is the one rule in this tranche a file can fail under one part and pass under
//!   the other with no other change.
//!
//! # The clauses that bind a processor, and why they are rows after all
//!
//! **A clause whose only requirement is addressed to a processor used to get no row here**, on the
//! reasoning that this crate judges a file and no file can fail such a rule. The reasoning was
//! right and the conclusion was wrong: a requirement named only in a module header is invisible to
//! every reader of a verdict, which is the silent-omission failure `doc/questions/Q20` exists to
//! prevent, and it is indistinguishable from a rule nobody noticed. [`Check::Processor`] is the
//! answer — carried, named, reported in its own section, and outside the coverage denominator
//! because it is neither met nor owed by a document:
//!
//! - the rendering of optional content in the default configuration, the display of the `/Order`
//!   array and of the list of configurations, and the instruction not to use `/Intent` — ISO
//!   19005-2 section 6.9 and ISO 19005-4 section 6.10, with part 4's instruction to ignore `/AS`
//!   beside them;
//! - the display of the names of embedded files — ISO 19005-2 section 6.8 and ISO 19005-4 section
//!   6.9;
//! - the instruction to ignore `/Trans` and `/Dur` — ISO 19005-2 section 6.10 and ISO 19005-4
//!   section 6.11;
//! - **the whole of ISO 19005-4 section 6.13**, whose subject is what a processor does about
//!   `/PrintScaling` and `/Enforce` when printing. It places nothing on a file.
//!
//! **ISO 19005-4 section 6.14 and section 6.15 place nothing on anybody.** Each is a single
//! sentence permitting a conforming file to carry the base standard's geospatial information
//! (section 6.14) or measurement properties (section 6.15) by any of the mechanisms ISO 32000-2
//! describes. A permission is not a requirement, and inventing a row for one would put a rule in
//! this table that the standard does not state — so those two, and only those two, are still
//! absent.

use std::cell::Cell;
use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, PoisonError};

use pdf_model::Pages;
use pdf_model::structure::{Child, MarkInfo, StandardNamespace, StandardType, Tree};
use pdf_syntax::walk::WALK_ENTRIES;
use pdf_syntax::{Allowance, Cut, Depth, Dictionary, Document, Mode, Object, ObjectId, Site, Walk};

use crate::Examination;
use crate::finding::{Findings, Where};
use crate::repairs;
use crate::requirement::{Applies, Check, Clauses, Requirement};
use crate::table::states;
use crate::target::{Flavour, Level, Part, Target};

/// The rows this module contributes, which `super::TRANCHES` concatenates.
pub(super) static REQUIREMENTS: &[Requirement] = &[
    Requirement {
        id: "logical-structure/tagged-pdf",
        asks: "A Level A file shall meet every requirement the base standard sets for Tagged PDF.",
        clauses: Clauses::only_two("6.7.2.1"),
        applies: Applies::FromLevel(Level::A),
        check: Check::Unchecked(
            "the requirement is a whole clause family of the base standard rather than one rule; \
             the parts of it this tree can ask are the rows beneath it",
        ),
    },
    Requirement {
        id: "logical-structure/mark-info-marked",
        asks: "The document catalog shall state a MarkInfo dictionary whose Marked entry is true.",
        clauses: Clauses::only_two("6.7.2.2"),
        applies: Applies::FromLevel(Level::A),
        check: Check::Implemented(mark_info_marked),
    },
    Requirement {
        id: "logical-structure/word-boundaries",
        asks: "In a script that separates words with space characters, the shown strings shall \
               put a space character at every word boundary.",
        clauses: Clauses::only_two("6.7.3.2"),
        applies: Applies::FromLevel(Level::A),
        check: Check::Unchecked(
            "not for want of a walk: `crate::survey` reads every page's text-showing operators \
             and keeps the strings they drew, per font. What is out of reach is the sentence's \
             two conditions, and neither is a walk. The \
             rule binds only a language or script system that normally separates words with \
             space characters, and nothing in a file is required to say which a run of text is \
             in: a /Lang is optional on the catalog, on a structure element and on a \
             marked-content property list alike, it names a language rather than a script, and \
             no show string carries one. And where it does bind, deciding that a space is \
             missing means \
             knowing where one word ends and the next begins, which the subclause's own NOTE \
             puts beyond any boundary in the file: a single word may span two or more show \
             strings, so only the characters decide, and segmenting them needs a lexicon this \
             project has no business carrying. Under-reporting is not available either, because \
             the failure is an *absent* space",
        ),
    },
    Requirement {
        id: "logical-structure/structure-tree-root",
        asks: "The document catalog shall state a StructTreeRoot describing the file's logical \
               structure.",
        clauses: Clauses::only_two("6.7.3.3"),
        applies: Applies::FromLevel(Level::A),
        check: Check::Implemented(structure_tree_root),
    },
    Requirement {
        id: "logical-structure/role-map-terminates-at-a-standard-type",
        asks: "Every non-standard structure type shall be mapped through the role map, directly \
               or through further non-standard types, to a standard structure type.",
        clauses: Clauses::only_two("6.7.3.4"),
        applies: Applies::FromLevel(Level::A),
        check: Check::Implemented(role_map_terminates_at_a_standard_type),
    },
    Requirement {
        id: "logical-structure/catalog-language-identifier",
        asks: "Where the document catalog states a Lang entry, its value shall be a language \
               identifier the base standard defines.",
        clauses: Clauses::only_two("6.7.4"),
        applies: Applies::FromLevel(Level::A),
        check: Check::Implemented(catalog_language_identifier),
    },
    Requirement {
        id: "logical-structure/element-and-property-list-language-identifiers",
        asks: "Where a structure element or a marked-content property list states a Lang entry, \
               its value shall be a language identifier the base standard defines.",
        clauses: Clauses::only_two("6.7.4"),
        applies: Applies::FromLevel(Level::A),
        check: Check::Implemented(element_language_identifiers),
    },
    Requirement {
        id: "embedded-files/file-and-unicode-names",
        asks: "Every file specification carrying an embedded file shall state both the F and the \
               UF keys.",
        clauses: Clauses::both("6.8", "6.9"),
        applies: Applies::Always,
        check: Check::Implemented(file_and_unicode_names),
    },
    Requirement {
        id: "embedded-files/associated-file-media-type",
        asks: "An embedded file stream the document associates with one of its objects shall \
               state a Subtype that is a MIME media type.",
        clauses: Clauses::only_four("6.9"),
        applies: Applies::Always,
        check: Check::Implemented(associated_file_media_type),
    },
    Requirement {
        id: "embedded-files/relationship-stated",
        asks: "Every file specification carrying an embedded file shall state an AFRelationship \
               saying how the file relates to the document.",
        clauses: Clauses::only_four("6.9"),
        applies: Applies::Always,
        check: Check::Implemented(relationship_stated),
    },
    Requirement {
        id: "embedded-files/embedded-file-is-itself-pdfa",
        asks: "Every embedded file shall itself conform to a part of ISO 19005.",
        clauses: Clauses::only_two("6.8"),
        applies: Applies::Always,
        check: Check::Implemented(embedded_file_is_itself_pdfa),
    },
    Requirement {
        id: "embedded-files/embedded-file-is-itself-pdfa-in-the-plain-profile",
        asks: "Every embedded file shall itself conform to a part of ISO 19005 — which Annex A \
               lifts for PDF/A-4f and Annex B for PDF/A-4e, both letting an embedded file be of \
               any type.",
        clauses: Clauses::only_four("6.9"),
        applies: Applies::Flavours(&[Flavour::Plain]),
        check: Check::Implemented(embedded_file_is_itself_pdfa),
    },
    Requirement {
        id: "embedded-files/names-displayable",
        asks: "A conforming interactive processor shall offer a way to display the name strings \
               the EmbeddedFiles name tree states.",
        clauses: Clauses::both("6.8", "6.9"),
        applies: Applies::Always,
        check: Check::Processor(
            "the sentence is addressed to the processor showing the file, not to the file: a \
             document carrying an EmbeddedFiles tree has done everything it can towards it",
        ),
    },
    Requirement {
        id: "embedded-files/pdfa-4f-carries-embedded-files",
        asks: "A PDF/A-4f file shall state an EmbeddedFiles key in the name dictionary of its \
               document catalog.",
        clauses: Clauses::only_four("A.2"),
        applies: Applies::Flavours(&[Flavour::F]),
        check: Check::Implemented(pdfa_4f_carries_embedded_files),
    },
    Requirement {
        id: "optional-content/configuration-names",
        asks: "Every optional content configuration dictionary shall state a Name, and no two of \
               them shall state the same one.",
        clauses: Clauses::both("6.9", "6.10"),
        applies: Applies::Always,
        check: Check::Implemented(configuration_names),
    },
    Requirement {
        id: "optional-content/order-lists-every-group",
        asks: "Where an optional content configuration states an Order, that array shall \
               reference every optional content group in the file.",
        clauses: Clauses::both("6.9", "6.10"),
        applies: Applies::Always,
        check: Check::Implemented(order_lists_every_group),
    },
    Requirement {
        id: "optional-content/no-automatic-states",
        asks: "No optional content configuration dictionary shall state the AS key, which part 4 \
               permits and has its processors ignore instead.",
        clauses: Clauses::only_two("6.9"),
        applies: Applies::Always,
        check: Check::Implemented(no_automatic_states),
    },
    Requirement {
        id: "optional-content/automatic-states-ignored",
        asks: "A conforming processor shall ignore an AS key in an optional content \
               configuration dictionary — part 4's replacement for part 2's prohibition of it.",
        clauses: Clauses::only_four("6.10"),
        applies: Applies::Always,
        check: Check::Processor(
            "part 4 permits the entry outright and puts the restriction on what a processor does \
             with it, so a file that states one has broken nothing",
        ),
    },
    Requirement {
        id: "optional-content/default-configuration-rendered",
        asks: "Absent instructions to the contrary, a conforming processor shall render the file \
               in the default state the OCProperties dictionary's D key sets.",
        clauses: Clauses::both("6.9", "6.10"),
        applies: Applies::Always,
        check: Check::Processor(
            "a rule about which variant a processor shows, and no property of a document decides \
             it; the state the file has to offer is the D key the rows above judge",
        ),
    },
    Requirement {
        id: "optional-content/order-and-configurations-displayable",
        asks: "A conforming interactive processor shall offer a way to display the Order key of \
               every configuration, and the list of configurations to choose among.",
        clauses: Clauses::both("6.9", "6.10"),
        applies: Applies::Always,
        check: Check::Processor(
            "an obligation on the interactive processor's user interface; the file's half of it \
               is the Order array the row above judges",
        ),
    },
    Requirement {
        id: "optional-content/intent-not-used",
        asks: "A conforming processor shall not use the value of an optional content group's \
               Intent key.",
        clauses: Clauses::both("6.9", "6.10"),
        applies: Applies::Always,
        check: Check::Processor(
            "both parts leave the entry permitted and forbid the processor to act on it, so no \
             document can fail the sentence",
        ),
    },
    Requirement {
        id: "alternate-presentations/none-in-the-name-dictionary",
        asks: "The document's name dictionary shall state no AlternatePresentations key.",
        clauses: Clauses::both("6.10", "6.11"),
        applies: Applies::Always,
        check: Check::Implemented(no_alternate_presentations),
    },
    Requirement {
        id: "alternate-presentations/no-presentation-steps",
        asks: "No page dictionary shall state a PresSteps key.",
        clauses: Clauses::both("6.10", "6.11"),
        applies: Applies::Always,
        check: Check::Implemented(no_presentation_steps),
    },
    Requirement {
        id: "alternate-presentations/transitions-ignored",
        asks: "A conforming interactive processor shall ignore the Trans and Dur keys a page \
               dictionary states.",
        clauses: Clauses::both("6.10", "6.11"),
        applies: Applies::Always,
        check: Check::Processor(
            "both parts leave the two entries permitted and tell the processor to disregard \
             them, which is the opposite of a rule a file could break",
        ),
    },
    Requirement {
        id: "document-requirements/no-requirements-dictionary",
        asks: "The document catalog shall state no Requirements key.",
        clauses: Clauses::both("6.11", "6.12"),
        applies: Applies::Always,
        check: Check::Implemented(no_requirements_dictionary),
    },
    Requirement {
        id: "print-scaling/print-scaling-obeyed",
        asks: "A conforming processor shall obey the viewer preferences dictionary's PrintScaling \
               key, and an Enforce array naming PrintScaling shall make it binding on every page.",
        clauses: Clauses::only_four("6.13"),
        applies: Applies::Always,
        check: Check::Processor(
            "the whole subclause is about what a processor does when it prints; it places nothing \
             on the file, which is free to state either key or neither",
        ),
    },
];

/// ISO 19005-2 section 6.7.2.2.
///
/// The mark information dictionary is ISO 32000-2 §14.7.1's.
fn mark_info_marked(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    if !MarkInfo::read(document).marked {
        findings.record(
            Where::file().named("MarkInfo"),
            "the catalog does not state a MarkInfo dictionary with Marked true",
        );
    }
}

/// ISO 19005-2 section 6.7.3.3.
///
/// The structure tree root is ISO 32000-2 §14.7.2's.
fn structure_tree_root(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    if Tree::of(document).is_none() {
        findings.record(
            Where::file().named("StructTreeRoot"),
            "the catalog states no structure tree root, so the file describes no logical structure",
        );
    }
}

/// ISO 19005-2 section 6.7.3.4.
///
/// `pdf_model::structure::Tree::role` follows the role map to a fixed point and
/// `Tree::standard_role` answers what the name it ends at *means*, so a `Some` role with a `None`
/// standard role is exactly a mapping that did not terminate at a standard type.
///
/// Two deliberate leniencies, both in the document's favour:
///
/// - An element stating no type at all is passed over. Table 355 of the base standard makes the
///   entry required, but that is a different requirement from this one, and reporting it here
///   would put a finding under a clause that is not about it.
///
/// **A type PDF 2.0 added is not standard in a part 2 file.** Section 6.7.3.4 names the list it
/// means — a standard type as ISO 32000-1:2008's 14.8.4 defines one — and the types of
/// [`StandardType::since_pdf_2_0`] (`DocumentFragment`, `Aside`, `Title`, `FENote`, `Sub`, `Em`,
/// `Strong`, `Artifact`, and a heading past `H6`) are in no table of that edition, so a part 2
/// file has to role-map them like any other name. A part 4 file is read in the namespace the
/// element ends in, as below (ADR 5857).
///
/// **And the eleven types only the PDF 1.7 namespace defines are standard**, which is not a
/// leniency: they are ISO 32000-1's own, the base document part 2 names, and ISO 32000-2
/// §14.8.6.1 makes that namespace the default one — an element stating no `/NS` is in it, and
/// Annex M lists what it holds beyond PDF 2.0's (`Art`, `BlockQuote`, `TOC`, `TOCI`, `Index`,
/// `Private`, `Quote`, `Note`, `Reference`, `BibEntry`, `Code`). `Tree::standard_role` reads an
/// element's name in the vocabulary of the namespace it ends in, so it answers both this and the
/// leniency above itself (ADR 1990 section 7, ADR 2014).
fn role_map_terminates_at_a_standard_type(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let Some(tree) = Tree::of(document) else {
        return;
    };
    let part_two = matches!(exam.target, Target::Two(_));
    for (_, child) in tree.walk(document).items {
        let Child::Element(element) = child else {
            continue;
        };
        let Some(role) = tree.role(document, &element) else {
            continue;
        };
        match tree.standard_role(document, &element) {
            None => findings.record(
                Where::file().named(role),
                "a structure type is mapped to no standard structure type",
            ),
            Some(kind) if part_two && !kind.defined_in(StandardNamespace::Pdf1_7) => {
                findings.record(
                    Where::file().named(role),
                    "a structure type is mapped to a type PDF 2.0 added, which ISO 32000-1's \
                     14.8.4 does not define",
                );
            }
            Some(_) => {}
        }
    }
}

/// Whether a structure type name is standard in either standard structure namespace, as
/// `role_map_terminates_at_a_standard_type` reads one for an element in the default namespace.
#[must_use]
pub fn standard_structure_type(name: &str) -> bool {
    StandardType::read(name).is_some()
}

/// Whether an element's type, after its role mapping, is a standard one, in the namespace it ends
/// in: `pdf_model`'s reading, which puts an element stating no namespace in §14.8.6.1's default PDF
/// 1.7 one and reads a PDF 2.0 type stating none as PDF 2.0's.
#[must_use]
pub fn standard_structure_element(tree: &Tree, document: &Document, element: &Dictionary) -> bool {
    tree.standard_role(document, element).is_some()
}

/// ISO 19005-2 section 6.7.4's `shall`, at every structure element that states a `/Lang`.
///
/// The same sentence as `catalog_language_identifier`, applied where §14.9.2's inheritance
/// actually begins: the clause makes the requirement about a `/Lang` *wherever* it is present,
/// and a document whose catalog is silent may still state a malformed one on an element.
///
/// **Judged by RFC 3066, the grammar of the edition the clause names**, through `pdf-model`'s
/// `rfc_3066_language_tag` rather than a grammar of this crate's own: see
/// `catalog_language_identifier` for why it is not §14.9.2.2's BCP 47.
///
/// # The second place a `/Lang` stands
///
/// A marked-content property list is the other, and the clause names it beside the structure
/// element. It is not an object where a producer wrote it into a `BDC` or `DP` operator's
/// operands (ISO 32000-2 §14.6.2), so the content survey is what sees it —
/// [`crate::survey::Survey::marked_languages`] records both forms, the inline one and the one
/// named through the resources' `/Properties`, and this reads them under the same sentence as
/// the elements. The corpus witness is `6-7-4-t01-fail-c`, whose primary language subtag is
/// Cyrillic inside an inline property list.
fn element_language_identifiers(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for stated in exam.survey().marked_languages() {
        match &stated.value {
            Err(kind) => findings.record(
                Where::page(stated.page).named((*kind).to_owned()),
                "a marked-content property list's Lang is not a text string",
            ),
            Ok(bytes) => {
                let text = pdf_syntax::text_string(bytes);
                // The empty text string is the identifier for an unknown language in both editions.
                if text.is_empty() || pdf_model::structure::rfc_3066_language_tag(&text) {
                    continue;
                }
                findings.record(
                    Where::page(stated.page).named(text),
                    "a marked-content property list's Lang is not a language identifier the \
                     base standard defines",
                );
            }
        }
    }
    let Some(tree) = Tree::of(document) else {
        return;
    };
    for (_, child) in tree.walk(document).items {
        let Child::Element(element) = child else {
            continue;
        };
        let stated = document.get_key(&element, "Lang");
        if stated.is_null() {
            continue;
        }
        let Some(text) = stated.as_string().map(pdf_syntax::text_string) else {
            findings.record(
                Where::file().named(stated.type_name().to_owned()),
                "a structure element's Lang is not a text string",
            );
            continue;
        };
        // The empty text string is the identifier for an unknown language, and is not a
        // malformed tag — the same carve-out the catalog rule makes.
        if text.is_empty() || pdf_model::structure::rfc_3066_language_tag(&text) {
            continue;
        }
        findings.record(
            Where::file().named(text),
            "a structure element's Lang is not a language identifier the base standard defines",
        );
    }
}

/// ISO 19005-2 section 6.7.4, which is one `shall` inside a subclause of recommendations.
///
/// Everything a reader would call the accessibility of language is `should` there — the default
/// `/Lang` on the catalog, a `/Lang` wherever the text departs from it, the escape sequence inside
/// a Unicode string — and a row for any of those would be this table asserting a rule the standard
/// does not state. What the subclause *requires* is that a `/Lang` which is present be a language
/// identifier as ISO 32000-1:2008, 14.9.2 describes one — the subclause names the edition and
/// the clause itself, so this row reads that edition rather than the one the rest of the tree is
/// written against.
///
/// **There the two editions differ in the grammar.** ISO 32000-1:2008, 14.9.2.2 makes a language
/// identifier the empty text string, for an unknown language, or a `Language-Tag` as RFC 3066
/// defines one; §14.9.2.2 keeps the empty string and replaces RFC 3066 with BCP 47, whose grammar
/// is narrower. A tag of RFC 3066's shape that BCP 47 rejects — `en-a`, a singleton with nothing
/// after it — conforms to the edition a PDF/A-2 file adheres to (ISO 19005-2 section 5.1), so
/// judging it by BCP 47 failed a conforming file. `tools/pdfa-editions.py` is the sieve that
/// found it, and `editions::READ_IN_BOTH` records the reading.
///
/// So three things pass and everything else fails: no entry, the empty string, and an RFC 3066
/// tag (`pdf_model::structure::rfc_3066_language_tag`, one grammar shared with PDF/UA-1, which is
/// written on the same edition).
///
/// An entry that is not a text string at all is reported too: both editions make a language
/// identifier a text string, so a name or a number there is not one.
fn catalog_language_identifier(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let Ok(catalog) = document.catalog() else {
        return;
    };
    let stated = document.get_key(&catalog, "Lang");
    // Absent is not a failure: the subclause only *recommends* that a file state a default.
    if stated.is_null() {
        return;
    }
    let text = stated.as_string().map(pdf_syntax::text_string);
    // The empty text string is the identifier both editions give to an unknown language.
    if text.as_ref().is_some_and(String::is_empty) {
        return;
    }
    if !text
        .as_deref()
        .is_some_and(pdf_model::structure::rfc_3066_language_tag)
    {
        findings.record(
            Where::file().named(text.unwrap_or_else(|| stated.type_name().to_owned())),
            "the catalog's Lang is not a language identifier the base standard defines",
        );
    }
}

/// Every file specification in the document that carries an embedded file, wherever it stands.
///
/// ISO 19005-2 section 6.8 states its rules of the file specification of an embedded file
/// wherever it is, and ISO 32000-2 lets one be written directly where it is used: §12.5.6.15's
/// Table 184 makes a file attachment annotation's `/FS` "the file associated with this
/// annotation", a file specification direct or indirect, and §12.6.4.4's embedded go-to action,
/// §14.13.1's `/AF` arrays, §7.11.6's collection items and §7.9.6's name-tree leaves are the same.
/// So the population is every dictionary carrying `/EF` that the cross-referenced objects state,
/// an object itself or a dictionary written inside one — the same bound `file_structure.rs` walks
/// under, and the one both parts' exemption for an object no cross-reference section names
/// describes. References are not followed, because each object is visited by the loop itself.
///
/// A specification written in place has no object number of its own, so its report names the
/// object it is written in: a converter reading the place finds no `/EF` there and knows the
/// specification is that object's direct value. `associated` says such a specification stands in
/// an `/AF` array, which is what makes it an associated file (§14.13.1) without a number for
/// [`associated_specifications`] to have collected.
///
/// It is the union of the populations the two parts describe: part 2 states its rule of the file
/// specification of an embedded file wherever it is, and part 4 states its rules of the
/// specifications the `/EmbeddedFiles` tree names. The union is what part 2 asks for, and part 4's
/// own opening sentence puts requirements on embedded files rather than on the tree, so holding
/// the wider population to it is the reading that does not depend on where a producer filed the
/// file.
fn for_each_embedded_file_specification(
    exam: &Examination<'_>,
    mut visit: impl FnMut(Where, &Dictionary, Standing),
) {
    let document = exam.document;
    for (id, object) in exam.objects() {
        let id = *id;
        let entries = match object {
            Object::Dictionary(specification) => {
                if document.get_key(specification, "EF").as_dict().is_some() {
                    visit(Where::object(id), specification, Standing::Object);
                }
                specification
            }
            Object::Stream(stream) => &stream.dict,
            Object::Array(items) => {
                for item in items.iter() {
                    in_place_specifications(document, item, id, false, 0, &mut visit);
                }
                continue;
            }
            _ => continue,
        };
        for (key, value) in entries.iter() {
            let in_af = key.as_bytes() == b"AF";
            in_place_specifications(document, value, id, in_af, 0, &mut visit);
        }
    }
}

/// Where a file specification [`for_each_embedded_file_specification`] reached stands.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Standing {
    /// It is a cross-referenced object of its own.
    Object,
    /// It is written in place inside another object; `associated` where in an `/AF` array.
    InPlace {
        /// Whether the array it stands in is an `/AF` array.
        associated: bool,
    },
}

/// The file specifications written in place inside one value of object `holder`.
///
/// Bounded by [`MAX_ORDER_DEPTH`], because a document controls how deeply its own arrays and
/// dictionaries nest; reaching the bound stops the descent.
fn in_place_specifications(
    document: &Document,
    value: &Object,
    holder: ObjectId,
    in_af: bool,
    depth: usize,
    visit: &mut impl FnMut(Where, &Dictionary, Standing),
) {
    if depth > MAX_ORDER_DEPTH {
        return;
    }
    let deeper = depth.saturating_add(1);
    match value {
        Object::Array(items) => {
            for item in items.iter() {
                in_place_specifications(document, item, holder, in_af, deeper, visit);
            }
        }
        Object::Dictionary(dict) => {
            if document.get_key(dict, "EF").as_dict().is_some() {
                visit(
                    Where::object(holder),
                    dict,
                    Standing::InPlace { associated: in_af },
                );
            }
            for (key, entry) in dict.iter() {
                let in_af = key.as_bytes() == b"AF";
                in_place_specifications(document, entry, holder, in_af, deeper, visit);
            }
        }
        _ => {}
    }
}

/// ISO 19005-2 section 6.8, ISO 19005-4 section 6.9.
fn file_and_unicode_names(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_embedded_file_specification(exam, |place, specification, _| {
        for key in ["F", "UF"] {
            if document.get_key(specification, key).is_null() {
                findings.record(
                    place.clone().named(key),
                    format!("an embedded file's specification states no {key} key"),
                );
            }
        }
    });
}

/// ISO 19005-4 section 6.9, by way of the base standard that its section 5.1 makes binding.
///
/// **Part 4 states no rule about media types, and one binds anyway.** Section 5.1 says a conforming
/// file adheres to every requirement of ISO 32000-2 as part 4 modifies it, and part 4 modifies
/// nothing here — so §14.13.2's sentence about an embedded file stream used as an associated file
/// is a requirement of a PDF/A-4 file, cited under the subclause that is *about* embedded files.
/// That is the same construction `metadata/catalog-metadata-stream` uses for Table 347's entries.
///
/// > The embedded file stream dictionary shall include a valid MIME type value for the Subtype
/// > key.
///
/// The sentence after it names `application/octet-stream` as the value to use where the type is
/// not known, which is a producer's instruction rather than a second condition on the file.
///
/// **The population is the associated files and not every embedded file**, which is §14.13.1's
/// own distinction: an associated file is one an object's `AF` array names, and the
/// `AFRelationship` key part 4 section 6.9 requires of every embedded file is described there as
/// something such a specification *should* include rather than as what makes it one. Table 44
/// agrees from the other side, making `Subtype` optional in general and required of an embedded
/// file stream used as an associated file.
///
/// What counts as valid is read no further than Internet RFC 2046, which Table 44 cites for the
/// names: a media type is a top-level type and a subtype, so a value carrying no solidus has named
/// no media type. The seven top-level types that RFC lists are deliberately *not* required — ISO
/// 32000-2 itself names `model/u3d`, `model/prc` and `model/step` for 3D streams, and `model` is
/// registered outside that list.
fn associated_file_media_type(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let associated = associated_specifications(exam);
    for_each_embedded_file_specification(exam, |place, specification, standing| {
        let is_associated = match standing {
            Standing::Object => place.object.is_some_and(|id| associated.contains(&id)),
            Standing::InPlace { associated } => associated,
        };
        if !is_associated {
            return;
        }
        let files = document.get_key(specification, "EF");
        let Some(files) = files.as_dict() else {
            return;
        };
        for key in EMBEDDED_FILE_STREAM_KEYS {
            let stream = document.get_key(files, key);
            let Some(stream) = stream.as_stream() else {
                continue;
            };
            let stated = document.get_key(&stream.dict, "Subtype");
            let named = stated.as_name().map(|name| name.as_bytes().to_vec());
            if named.as_deref().is_some_and(is_media_type) {
                continue;
            }
            findings.record(
                place.clone().named("Subtype"),
                match named {
                    Some(name) => format!(
                        "an associated file's stream states {} as its Subtype, which is not a \
                         MIME media type",
                        String::from_utf8_lossy(&name)
                    ),
                    None => "an associated file's stream states no Subtype media type".to_owned(),
                },
            );
        }
    });
}

/// Whether a name is a MIME media type as Internet RFC 2046 composes one: a type and a subtype.
///
/// PDF writes the solidus in a name as `#2F` and this reader has already decoded it, so what
/// arrives here is the media type as the RFC spells it.
fn is_media_type(name: &[u8]) -> bool {
    let mut halves = name.splitn(2, |byte| *byte == b'/');
    let (Some(top), Some(sub)) = (halves.next(), halves.next()) else {
        return false;
    };
    let token = |part: &[u8]| {
        !part.is_empty()
            && part
                .iter()
                .all(|byte| byte.is_ascii_graphic() && *byte != b'/')
    };
    token(top) && token(sub)
}

/// Every file specification an `AF` array names, by object number.
///
/// §14.13.1 lists eight kinds of dictionary that may carry the key and says the array is what
/// connects a specification to the object it is associated with, so the population is taken from
/// every object rather than from that list: a walk that named the eight would miss a ninth the
/// standard adds, and there is nothing else an `AF` array can mean.
fn associated_specifications(exam: &Examination<'_>) -> BTreeSet<ObjectId> {
    let document = exam.document;
    let mut out = BTreeSet::new();
    for (_, object) in exam.objects() {
        let dictionary = match object {
            Object::Dictionary(dictionary) => dictionary,
            Object::Stream(stream) => &stream.dict,
            _ => continue,
        };
        let listed = document.get_key(dictionary, "AF");
        let Some(items) = listed.as_array() else {
            continue;
        };
        out.extend(
            items
                .iter()
                .filter_map(|value| crate::named(document, value)),
        );
    }
    out
}

/// ISO 19005-4 section 6.9.
fn relationship_stated(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_embedded_file_specification(exam, |place, specification, _| {
        if document
            .get_key(specification, "AFRelationship")
            .as_name()
            .is_none()
        {
            findings.record(
                place.named("AFRelationship"),
                "an embedded file's specification states no AFRelationship",
            );
        }
    });
}

/// ISO 32000-2 Table 43's keys in an `/EF` dictionary, each of which is an embedded file stream.
///
/// All five rather than the usual two, because the rule is about the *file* that is embedded and a
/// producer filing it under `/DOS` has embedded it just as much as one filing it under `/F`.
static EMBEDDED_FILE_STREAM_KEYS: &[&str] = &["F", "UF", "DOS", "Mac", "Unix"];

/// How deep a chain of embedded documents this rule follows.
///
/// Judging an embedded file means running this crate's whole table over it, and that table
/// contains this rule — so a document embedding a document embedding a document is a recursion,
/// and a hostile one is unbounded. `CLAUDE.md` principle 3 asks for an explicit budget rather than
/// a stack that runs out: two levels is past every document anybody has written on purpose and
/// short of anything a bomb could exploit.
const MAX_EMBEDDING_DEPTH: usize = 2;

thread_local! {
    /// How many embedded documents deep the report now running is.
    ///
    /// Not a field on [`Examination`], because it is a property of the *chain* of reports rather
    /// than of any one of them: each embedded document is examined in its own right, and what has
    /// to be bounded is how many of those examinations are stacked on top of each other.
    static EMBEDDING_DEPTH: Cell<usize> = const { Cell::new(0) };
}

/// Raises [`EMBEDDING_DEPTH`] for as long as it is held.
///
/// A guard rather than a pair of statements so that the count comes back down by whichever route
/// the recursive report leaves — a counter that could be left raised would silently switch this
/// rule off for the rest of the thread, which is worse than the recursion it guards against.
struct Descent;

impl Descent {
    /// Descends one level, or answers `None` at the budget.
    fn one_level() -> Option<Self> {
        let depth = EMBEDDING_DEPTH.get();
        (depth < MAX_EMBEDDING_DEPTH).then(|| {
            EMBEDDING_DEPTH.set(depth.saturating_add(1));
            Self
        })
    }
}

impl Drop for Descent {
    fn drop(&mut self) {
        EMBEDDING_DEPTH.set(EMBEDDING_DEPTH.get().saturating_sub(1));
    }
}

/// ISO 19005-2 section 6.8, ISO 19005-4 section 6.9: an embedded file has to be a conforming file
/// itself.
///
/// **Two of the three answers a file can give are decidable here, and the third is not.** The
/// bytes either open as a PDF document or they do not, and a thing that is not a PDF conforms to no
/// part of ISO 19005 — that is the whole of the first half, and it needs nothing but `pdf_syntax`.
/// Beyond it, an embedded *document* is held to the part **it declares**: both parts this crate
/// owns require a conforming file to state its part number (ISO 19005-2 section 6.6.4, ISO 19005-4
/// Section 6.7.3), so a file's own identification schema says which target it is asking to be
/// judged against, and `metadata::declared_target` reads it.
///
/// **Which parts the embedded file may claim is the enclosing part's to say, and the two say it
/// differently.** ISO 19005-2 section 6.8 admits an embedded file that complies with ISO 19005-1 or
/// with part 2; ISO 19005-4 section 6.9 has it conform with part 1, 2 or 4. Each part requires a
/// conforming file to state its own part number (part 2 section 6.6.4, part 4 section 6.7.3, and
/// part 1 its own), so a file whose identification names a part outside the enclosing part's list
/// conforms to none on that list, and fails here on its part number alone — a PDF/A-4 or a PDF/A-3
/// file inside a PDF/A-2 document, a PDF/A-3 file inside a PDF/A-4 one ([`admitted`]).
///
/// What is left undecided is written down rather than hidden, and it is the part-1 case: an
/// embedded file declaring ISO 19005-1, which both lists admit, is passed over, because part 1 is
/// not a target (`doc/questions/A17`) and refusing it would be refusing a document over a text this
/// project does not hold.
///
/// **A PDF declaring no part at all fails.** Section 6.8 admits an embedded file on the condition
/// that it complies, and section 6.9 requires that it conform: the compliance is the condition, and
/// the file's own identification is the one statement of it both parts this crate holds require of
/// a conforming file. A document that states none has established nothing the condition can rest
/// on, and passing it would be the validator supplying a claim the producer never made
/// (`doc/adr/2278`).
///
/// **A stream whose data was not decoded is recorded, with the refusal that stopped it** (ADR
/// 6365). No byte of it was read, so nothing shows the condition holds, and a pass would be the
/// validator vouching for data it never read — a conversion that took the pass on trust copies
/// the stream unjudged. ISO 32000-2 section 7.6.6 lets a crypt filter's `/AuthEvent /EFOpen` keep
/// the data behind a password the document does not supply (ADR 2803), and a corrupt filter's
/// data, a chain Table 5 does not admit and an external file leave no reader of the file the
/// bytes either. A refusal that is this reader's — a filter it does not decode, a bound it
/// declined to pass — is said to be this reader's in the sentence, so that the finding fails the
/// document over what was not read and says which side the gap is on.
fn embedded_file_is_itself_pdfa(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_embedded_file_specification(exam, |place, specification, _| {
        judge_specification(
            document,
            &place,
            specification,
            exam.target.part(),
            findings,
        );
    });
}

/// The parts of ISO 19005 an embedded file may conform to, by the part the enclosing document is
/// held to, as the text a file's `pdfaid:part` states for each.
///
/// ISO 19005-2 section 6.8 makes the condition of embedding that the file is compliant with
/// ISO 19005-1 or with part 2 itself; ISO 19005-4 section 6.9 that it conforms with ISO 19005-1,
/// ISO 19005-2 or ISO 19005-4. Part 3, which neither names, is on neither list.
const fn admitted(part: Part) -> &'static [&'static str] {
    match part {
        Part::Two => &["1", "2"],
        Part::Four => &["1", "2", "4"],
    }
}

/// [`admitted`]'s list as a reader of the report would say it.
const fn admitted_in_words(part: Part) -> &'static str {
    match part {
        Part::Two => {
            "ISO 19005-2 section 6.8 admits an embedded file only where it complies with \
                      ISO 19005-1 or ISO 19005-2"
        }
        Part::Four => {
            "ISO 19005-4 section 6.9 admits an embedded file only where it conforms \
                       with ISO 19005-1, ISO 19005-2 or ISO 19005-4"
        }
    }
}

/// Whether one file specification carries an embedded file that fails ISO 19005-2 section 6.8
/// or ISO 19005-4 section 6.9, by `target`'s part, as `embedded-files/embedded-file-is-itself-pdfa`
/// judges it.
///
/// For a converter that has to tell apart the specifications written in place inside one
/// object, which the row's findings name only by that object.
#[must_use]
pub fn embedded_file_fails(
    document: &Document,
    specification: &Dictionary,
    target: Target,
) -> bool {
    let mut findings = Findings::default();
    judge_specification(
        document,
        &Where::file(),
        specification,
        target.part(),
        &mut findings,
    );
    !findings.kept().is_empty()
}

/// What judging each embedded file stream of one document found, by the stream's object, the
/// embedding depth it was judged at and the part the enclosing document is held to.
///
/// **Why a memo, and why on the document** (review 2500, W10; ADR 5614): judging a stream decodes
/// it, opens it and runs the whole table over it, and N specifications naming one stream made N
/// such judgements — 10 000 validations of one embedded file from 600 KB of dictionaries, and N^2
/// one level down. The verdict is a function of the stream's bytes and of how deep the judging
/// report is nested (past [`MAX_EMBEDDING_DEPTH`] nothing is run) and of which parts the enclosing
/// part admits ([`admitted`]), so it is kept by all three on the
/// document (`pdf_syntax::Document::derived`, ADR 2448), where the row's exemption pass, the
/// converter's own question ([`embedded_file_fails`]) and the conversion's second validation all
/// find it.
#[derive(Default)]
struct EmbeddedVerdicts(Mutex<HashMap<(ObjectId, usize, Part), EmbeddedVerdict>>);

/// What judging one embedded file stream found.
#[derive(Clone)]
enum EmbeddedVerdict {
    /// Nothing to record.
    Conforms,
    /// The file declares part 1, whose requirements this crate does not hold it to
    /// (`doc/questions/A17`): nothing to record, and the row says so.
    TakenOnItsDeclaration,
    /// The sentence to record.
    Fails(String),
}

/// [`embedded_file_is_itself_pdfa`] over one specification, found at `place`.
fn judge_specification(
    document: &Document,
    place: &Where,
    specification: &Dictionary,
    part: Part,
    findings: &mut Findings,
) {
    let verdicts = document.derived::<EmbeddedVerdicts>();
    let mut seen = BTreeSet::new();
    for (key, entry) in embedded_streams(document, specification) {
        let id = crate::named(document, &entry);
        // One stream filed under two keys is one embedded file, and reporting it twice would
        // count two faults against a document that has one.
        if let Some(id) = id
            && !seen.insert(id)
        {
            continue;
        }
        let object = document.resolve(&entry);
        let Some(stream) = object.as_stream() else {
            continue;
        };
        let depth = EMBEDDING_DEPTH.get();
        let remembered = id.and_then(|id| {
            verdicts
                .0
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get(&(id, depth, part))
                .cloned()
        });
        let verdict = remembered.unwrap_or_else(|| {
            let at = id.map_or(Site::WholeFile, Site::Object);
            let verdict = judge_stream(document, at, stream, part);
            if let Some(id) = id {
                verdicts
                    .0
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert((id, depth, part), verdict.clone());
            }
            verdict
        });
        match verdict {
            EmbeddedVerdict::Conforms => {}
            EmbeddedVerdict::TakenOnItsDeclaration => {
                findings.note(crate::errata::EMBEDDED_PART_ONE);
            }
            EmbeddedVerdict::Fails(sentence) => {
                findings.record(place.clone().named(key.to_owned()), sentence);
            }
        }
    }
}

/// Every embedded file stream one file specification names, as it names it, with the entry it is
/// named under.
///
/// The `/EF` dictionary's (ISO 32000-2 §7.11.3, Table 43) and then `/RF`'s, each of whose values is
/// a related files array of pairs. Of a pair §7.11.4.2 says
///
/// > the second element shall be an embedded file stream holding the file's contents.
///
/// so a related file is embedded as surely as the file it is related to, and both parts bind an
/// embedded file however the specification reaches it (ADR 9657).
fn embedded_streams(
    document: &Document,
    specification: &Dictionary,
) -> Vec<(&'static str, Object)> {
    let mut out = Vec::new();
    if let Some(files) = document.get_key(specification, "EF").as_dict() {
        for key in EMBEDDED_FILE_STREAM_KEYS {
            out.extend(files.get(key).map(|entry| (*key, entry.clone())));
        }
    }
    if let Some(related) = document.get_key(specification, "RF").as_dict() {
        for key in EMBEDDED_FILE_STREAM_KEYS {
            let pairs = document.get_key(related, key);
            let (pairs, _) = pairs.as_array().unwrap_or_default().as_chunks::<2>();
            out.extend(pairs.iter().map(|[_, entry]| ("RF", entry.clone())));
        }
    }
    out
}

#[cfg(test)]
thread_local! {
    /// How many embedded file streams this thread has judged, for the test that bounds it.
    static STREAMS_JUDGED: Cell<u64> = const { Cell::new(0) };
}

/// One embedded file stream, decoded and held to whatever part of ISO 19005 its bytes claim, inside
/// a document held to `part`.
///
/// What of the embedded file this reader left unread is a cut of the enclosing document's, `at` the
/// stream: a file read in part has not been shown to conform (ADR 4397, ADR 9657).
fn judge_stream(
    document: &Document,
    at: Site,
    stream: &pdf_syntax::Stream,
    part: Part,
) -> EmbeddedVerdict {
    #[cfg(test)]
    STREAMS_JUDGED.set(STREAMS_JUDGED.get().saturating_add(1));
    match document.decoded_stream_data_reported(stream) {
        Ok(decoded) => {
            let (verdict, cuts) = judge_embedded(decoded.data, part);
            for cut in cuts {
                document.record_cut(Cut { at, ..cut });
            }
            verdict
        }
        Err(refusal) => EmbeddedVerdict::Fails(undecoded(&refusal)),
    }
}

/// The sentence [`judge_stream`] records for an embedded file whose data was not decoded.
///
/// `pdf_syntax` keeps a refusal's causes apart as values and gives them no sentence; this is what
/// each means to the row. The match is exhaustive, so a cause added there is a sentence owed here.
fn undecoded(refusal: &pdf_syntax::StreamRefusal) -> String {
    use pdf_syntax::StreamRefusal;
    use pdf_syntax::filter::FilterRefusal;
    let why = match refusal {
        StreamRefusal::DecryptionFailed => {
            return "an embedded file's data does not decrypt without a password the file does \
                    not supply, so nothing in the file shows it conforms to a part of ISO 19005"
                .to_owned();
        }
        StreamRefusal::External => {
            "its data is in an external file (ISO 32000-2 section 7.3.8.1), not in this one"
                .to_owned()
        }
        StreamRefusal::Chain(_) => {
            "its /Filter or /DecodeParms is in a form ISO 32000-2 Table 5 does not admit".to_owned()
        }
        StreamRefusal::Filter { name, why } => match why {
            FilterRefusal::Unsupported => format!("{name} is not a filter this validator decodes"),
            FilterRefusal::Corrupt => format!("its data is not what {name}'s grammar admits"),
            FilterRefusal::TooLarge { limit } => {
                format!(
                    "{name} decoded past this validator's bound of {limit} bytes for one stream"
                )
            }
            FilterRefusal::Parameter { key } => {
                format!("{name}'s parameter /{key} has a type or a value its table does not admit")
            }
        },
        StreamRefusal::Cut(cut) => format!(
            "this document's refused filter chains had already decoded and thrown away {} bytes, \
             so no filter was run on it",
            cut.limit
        ),
    };
    format!(
        "an embedded file's data was not decoded: {why}, so nothing read shows it conforms to a \
         part of ISO 19005"
    )
}

/// One embedded file's bytes, held to whatever part of ISO 19005 they claim, with the bounds its
/// own report ran out of.
fn judge_embedded(bytes: Arc<[u8]>, part: Part) -> (EmbeddedVerdict, Vec<Cut>) {
    let fails = |sentence: String| (EmbeddedVerdict::Fails(sentence), Vec::new());
    let Ok(embedded) = Document::open(bytes) else {
        return fails(
            "an embedded file does not open as a PDF document, so it conforms to no part of \
             ISO 19005"
                .to_owned(),
        );
    };
    let Some(declared) = super::metadata::declared_part(&embedded) else {
        return fails(
            "an embedded PDF document states no part of ISO 19005 in its identification schema, \
             so nothing establishes the conformance the clause makes the condition of embedding \
             it"
            .to_owned(),
        );
    };
    if !admitted(part).contains(&declared.as_str()) {
        return fails(format!(
            "an embedded file declares part {} of ISO 19005, and {}",
            super::metadata::short(&declared),
            admitted_in_words(part)
        ));
    }
    // Part 1, which both lists admit, is not a target this crate holds (`doc/questions/A17`).
    let Some(target) = super::metadata::declared_target(&embedded) else {
        return (EmbeddedVerdict::TakenOnItsDeclaration, Vec::new());
    };
    let Some(_descent) = Descent::one_level() else {
        let count = |figure| u64::try_from(figure).unwrap_or(u64::MAX);
        let cut = Cut {
            bound: &repairs::EMBEDDED_DOCUMENT_DEPTH,
            at: Site::WholeFile,
            spent: count(MAX_EMBEDDING_DEPTH.saturating_add(1)),
            limit: count(MAX_EMBEDDING_DEPTH),
        };
        return (EmbeddedVerdict::Conforms, vec![cut]);
    };
    let report = crate::check(&embedded, target);
    let verdict = report
        .failures()
        .next()
        .map_or(EmbeddedVerdict::Conforms, |failure| {
            EmbeddedVerdict::Fails(format!(
                "an embedded file declares {target} and does not conform to it: {}",
                failure.id
            ))
        });
    (verdict, report.cuts)
}

/// ISO 19005-4 section A.2, which is the one requirement Annex A adds rather than relaxes.
fn pdfa_4f_carries_embedded_files(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let present = document.catalog().is_ok_and(|catalog| {
        let names = document.get_key(&catalog, "Names");
        names
            .as_dict()
            .is_some_and(|names| document.get_key(names, "EmbeddedFiles").as_dict().is_some())
    });
    if !present {
        findings.record(
            Where::file().named("EmbeddedFiles"),
            "the name dictionary states no EmbeddedFiles tree, so the file embeds nothing",
        );
    }
}

/// Every optional content configuration dictionary the subclause governs: the default one and
/// each element of `/Configs`.
///
/// The order is the clause's own — `/D` first, then the array — so a report reads in the order a
/// person checking the document would look.
fn for_each_configuration(document: &Document, mut visit: impl FnMut(Where, &Dictionary)) {
    let Ok(catalog) = document.catalog() else {
        return;
    };
    let properties = document.get_key(&catalog, "OCProperties");
    let Some(properties) = properties.as_dict() else {
        return;
    };

    let place = |entry: &Object, name: &str| match crate::named(document, entry) {
        Some(id) => Where::object(id),
        None => Where::file().named(name),
    };

    if let Some(entry) = properties.get("D") {
        let resolved = document.resolve(entry);
        if let Some(configuration) = resolved.as_dict() {
            visit(place(entry, "D"), configuration);
        }
    }

    let configs = document.get_key(properties, "Configs");
    if let Some(configs) = configs.as_array() {
        for entry in configs {
            let resolved = document.resolve(entry);
            if let Some(configuration) = resolved.as_dict() {
                visit(place(entry, "Configs"), configuration);
            }
        }
    }
}

/// ISO 19005-2 section 6.9, ISO 19005-4 section 6.10.
///
/// Uniqueness is compared over the *text* each `/Name` decodes to rather than over its bytes,
/// because that is what makes two configurations tell a person apart — the entry is a text string,
/// and two strings that show the same characters have not identified two variants.
///
/// The configuration dictionaries are ISO 32000-2 §8.11.4.3's.
fn configuration_names(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for_each_configuration(document, |place, configuration| {
        let stated = document.get_key(configuration, "Name");
        let Some(bytes) = stated.as_string() else {
            findings.record(
                place.named("Name"),
                "an optional content configuration states no Name",
            );
            return;
        };
        let name = pdf_syntax::text_string(bytes);
        if !seen.insert(name.clone()) {
            findings.record(
                place.named(name),
                "two optional content configurations state the same Name",
            );
        }
    });
}

/// How deep an `/Order` array may nest before this walk stops.
///
/// The clause lets the array be a hierarchy rather than a flat list and states no depth; this is a
/// bound on what a hostile document can make this walk do, not a reading (principle 3).
const MAX_ORDER_DEPTH: usize = 32;

/// Every optional content group one `/Order` array references, however deeply nested, or `None`
/// where the walk ran out of a bound before it had read the whole array.
///
/// Under one [`Walk`] in [`Mode::Once`] (ADR 4395, ADR 5613): what is collected is a *set*, so a
/// nested array the `/Order` names by reference twice adds nothing the second time, and is not
/// descended again. Review 2500's W09 was the other reading's cost, an indirect array
/// `[5 0 R 5 0 R]` that names itself descended 2^32 times. The cut, where there is one, is
/// recorded on the document's channel, where the report reads it as "not fully read".
fn order_references(document: &Document, order: &[Object]) -> Option<BTreeSet<ObjectId>> {
    let mut walk = order_walk();
    let mut out = BTreeSet::new();
    order_entries(document, order, &mut walk, &mut out);
    walk.end(document).is_none().then_some(out)
}

/// The walk one reading of an `/Order` makes, at the owner's figure for one walk (ADR 4396).
fn order_walk() -> Walk {
    Walk::new(
        Mode::Once,
        Allowance::new(&repairs::OPTIONAL_CONTENT_ORDER_ENTRIES, WALK_ENTRIES),
        Depth {
            bound: &repairs::OPTIONAL_CONTENT_ORDER_DEPTH,
            limit: MAX_ORDER_DEPTH,
        },
    )
}

/// The groups one `/Order` array, or one of its nested arrays, references.
fn order_entries(
    document: &Document,
    entries: &[Object],
    walk: &mut Walk,
    out: &mut BTreeSet<ObjectId>,
) {
    for entry in entries {
        if walk.is_cut() {
            return;
        }
        if let Some(id) = crate::named(document, entry) {
            out.insert(id);
        }
        // A nested array groups the entries under the label before it, and may itself be an
        // indirect object, so it is resolved inside the walk before being descended into.
        let _ = walk.enter(crate::named(document, entry), |walk| {
            if let Some(nested) = document.resolve(entry).as_array() {
                order_entries(document, nested, walk, out);
            }
        });
    }
}

/// ISO 19005-2 section 6.9, ISO 19005-4 section 6.10.
///
/// The census is every optional content group in the file, which is wider than the document's own
/// list of them: [`optional_content_groups`] takes `/OCProperties /OCGs` together with every
/// group an object of the file references — through content's `/OC` property, an `XObject`'s or an
/// annotation's `/OC` entry, an optional content membership dictionary's `/OCGs`, or anywhere
/// else. A group that `/OCGs` leaves out is reported here too, against ISO 32000-2 §8.11.4.2's
/// Table 98, whose `/OCGs` entry says:
///
/// > Every optional content group shall be included in this array.
///
/// An entry of `/OCGs` that resolves to no dictionary is no group of the file (§8.11.2.1), and a
/// reference to an object the file does not define is null (§7.3.10), so neither is counted.
///
/// The `Order` rule is read over that array's population, so a group outside it is a group the
/// rule could not otherwise count, and the conversion that completes `Order` completes `/OCGs` in
/// the same step (ADR 3836).
fn order_lists_every_group(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let Ok(catalog) = document.catalog() else {
        return;
    };
    let properties = document.get_key(&catalog, "OCProperties");
    let Some(properties) = properties.as_dict() else {
        return;
    };
    let listed: BTreeSet<ObjectId> = document
        .get_key(properties, "OCGs")
        .as_array()
        .map_or_default(|array| {
            array
                .iter()
                .filter_map(|value| crate::named(document, value))
                .collect()
        });
    let groups: BTreeSet<ObjectId> = optional_content_groups(document)
        .into_iter()
        .filter(|id| document.get(*id).as_dict().is_some())
        .collect();
    if groups.is_empty() {
        return;
    }
    for missing in groups.difference(&listed) {
        findings.record(
            Where::file().named(format!("object {} {}", missing.number, missing.generation)),
            "the OCProperties dictionary's OCGs array does not list an optional content group the \
             file references",
        );
    }

    for_each_configuration(document, |place, configuration| {
        let order = document.get_key(configuration, "Order");
        let Some(order) = order.as_array() else {
            return;
        };
        // A walk that ran out of a bound has not read the whole array, and a group it did not
        // reach is not one the array leaves out: the cut is the report's "not fully read".
        let Some(referenced) = order_references(document, order) else {
            return;
        };
        for missing in groups.difference(&referenced) {
            findings.record(
                place
                    .clone()
                    .named(format!("object {} {}", missing.number, missing.generation)),
                "an Order array does not reference every optional content group in the file",
            );
        }
    });
}

/// Every optional content group in a document, in object order: the groups `/OCProperties /OCGs`
/// lists, then every other object stating `/Type /OCG` that a reference names **where a group
/// stands**.
///
/// ISO 32000-2 §8.11.2.1 makes a group a dictionary whose `/Type` is `OCG`, and §8.11.4.2's
/// `/OCGs` the list of them all; a group the content uses through §8.11.3's routes and the list
/// leaves out is still a group of the file. The positions are the ones the clauses give a group:
/// an `/OC` entry (§8.11.3.2, §8.11.3.3, Table 166's annotation entry), an entry of a resource
/// dictionary's `/Properties` (which a content stream's `/OC /name BDC` names), an optional
/// content membership dictionary's `/OCGs` (§8.11.2.2), and a configuration's `/ON`, `/OFF`,
/// `/Order`, `/RBGroups` and `/Locked` (§8.11.4.3). A reference anywhere else names something
/// else whatever its target states: a producer that writes a group's `/Usage` dictionary with
/// `/Type /OCG` has written a usage dictionary, and counting it would put a nameless layer in
/// every panel that lists the groups. A direct group dictionary is not counted, because `Order`
/// can reference only an indirect object. Public so that a converter completing `/OCGs` and
/// `Order` reads the census the validator reads.
#[must_use]
pub fn optional_content_groups(document: &Document) -> Vec<ObjectId> {
    let mut out: Vec<ObjectId> = Vec::new();
    let mut seen = BTreeSet::new();
    if let Ok(catalog) = document.catalog() {
        let properties = document.get_key(&catalog, "OCProperties");
        if let Some(listed) = properties.as_dict().and_then(|properties| {
            document
                .get_key(properties, "OCGs")
                .as_array()
                .map(<[Object]>::to_vec)
        }) {
            for id in listed
                .iter()
                .filter_map(|value| crate::named(document, value))
            {
                if seen.insert(id) {
                    out.push(id);
                }
            }
        }
    }
    let mut referenced = BTreeSet::new();
    for number in document.xref().object_numbers() {
        let object = document.get(document.defined_id(number));
        group_references(&object, GroupStanding::Elsewhere, 0, &mut referenced);
    }
    for named in referenced {
        let (id, object) = document.place_of(named);
        if seen.contains(&id) {
            continue;
        }
        if object.as_dict().is_some_and(|dict| {
            document
                .get_key(dict, "Type")
                .as_name()
                .is_some_and(|name| name.as_bytes() == b"OCG")
        }) {
            seen.insert(id);
            out.push(id);
        }
    }
    out
}

/// The entries whose value, or whose array's elements, stand where a group does (§8.11.2.2's
/// `/OCGs`, §8.11.3's `/OC`, §8.11.4.3's configuration arrays).
const GROUP_POSITIONS: [&[u8]; 7] = [
    b"OC",
    b"OCGs",
    b"ON",
    b"OFF",
    b"Order",
    b"RBGroups",
    b"Locked",
];

/// Where a value [`group_references`] meets stands.
#[derive(Clone, Copy, PartialEq, Eq)]
enum GroupStanding {
    /// Where a group stands: under one of [`GROUP_POSITIONS`], or as an entry of `/Properties`.
    Group,
    /// As the value of a resource dictionary's `/Properties`, whose entries are property lists.
    PropertyLists,
    /// Anywhere else.
    Elsewhere,
}

/// Every reference inside `value` that stands where a group does, its own nesting followed and
/// references not, bounded by [`MAX_ORDER_DEPTH`] for the reason [`in_place_specifications`] is.
fn group_references(value: &Object, at: GroupStanding, depth: usize, out: &mut BTreeSet<ObjectId>) {
    if depth > MAX_ORDER_DEPTH {
        return;
    }
    let deeper = depth.saturating_add(1);
    let dict = match value {
        Object::Reference(id) => {
            if at == GroupStanding::Group {
                out.insert(*id);
            }
            return;
        }
        Object::Array(items) => {
            for item in items.iter() {
                group_references(item, at, deeper, out);
            }
            return;
        }
        Object::Dictionary(dict) => dict,
        Object::Stream(stream) => &stream.dict,
        _ => return,
    };
    for (key, entry) in dict.iter() {
        let standing =
            if at == GroupStanding::PropertyLists || GROUP_POSITIONS.contains(&key.as_bytes()) {
                GroupStanding::Group
            } else if key.as_bytes() == b"Properties" {
                GroupStanding::PropertyLists
            } else {
                GroupStanding::Elsewhere
            };
        group_references(entry, standing, deeper, out);
    }
}

/// ISO 19005-2 section 6.9, and part 2's alone: ISO 19005-4 section 6.10 permits the entry and has
/// a processor ignore it instead.
fn no_automatic_states(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_configuration(document, |place, configuration| {
        if states(document, configuration, "AS") {
            findings.record(
                place.named("AS"),
                "an optional content configuration states an AS key",
            );
        }
    });
}

/// ISO 19005-2 section 6.10, ISO 19005-4 section 6.11.
fn no_alternate_presentations(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let Ok(catalog) = document.catalog() else {
        return;
    };
    let names = document.get_key(&catalog, "Names");
    if let Some(names) = names.as_dict()
        && states(document, names, "AlternatePresentations")
    {
        findings.record(
            Where::file().named("AlternatePresentations"),
            "the name dictionary states an AlternatePresentations key",
        );
    }
}

/// ISO 19005-2 section 6.10, ISO 19005-4 section 6.11.
fn no_presentation_steps(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    // One walk of the tree rather than one lookup per page (ADR 1953).
    for (index, page) in Pages::new(document).every().into_iter().enumerate() {
        let Some(page) = page else {
            continue;
        };
        if states(document, &page.dict, "PresSteps") {
            findings.record(
                Where::page(index).named("PresSteps"),
                "a page dictionary states a PresSteps key",
            );
        }
    }
}

/// ISO 19005-2 section 6.11, ISO 19005-4 section 6.12.
fn no_requirements_dictionary(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    if let Ok(catalog) = document.catalog()
        && states(document, &catalog, "Requirements")
    {
        findings.record(
            Where::file().named("Requirements"),
            "the document catalog states a Requirements key",
        );
    }
}

#[cfg(test)]
mod tests {
    use crate::Examination;
    use std::fmt::Write as _;

    use std::collections::BTreeSet;

    use pdf_syntax::{Document, Object, ObjectId};

    use super::{
        EmbeddedVerdict, STREAMS_JUDGED, embedded_file_is_itself_pdfa, is_media_type,
        judge_embedded,
    };
    use super::{
        Findings, MAX_ORDER_DEPTH, REQUIREMENTS, configuration_names, file_and_unicode_names,
        no_alternate_presentations, no_automatic_states, no_presentation_steps,
        no_requirements_dictionary, order_entries, order_lists_every_group, order_walk,
        pdfa_4f_carries_embedded_files, relationship_stated,
        role_map_terminates_at_a_standard_type, structure_tree_root,
    };
    use super::{
        associated_file_media_type, catalog_language_identifier, element_language_identifiers,
    };
    use crate::target::{Flavour, Level, Part, Target};

    /// A one-page document with whatever the fixture adds to its catalog and to its object body.
    fn document(catalog: &str, extra: &str) -> Document {
        page_document(catalog, "", extra)
    }

    /// The same, with entries added to the page dictionary as well.
    fn page_document(catalog: &str, page: &str, extra: &str) -> Document {
        let body = format!(
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R{catalog} >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200]{page} >>\nendobj\n\
             {extra}"
        );
        let mut out = String::from("%PDF-1.7\n");
        let mut offsets = Vec::new();
        for object in body.split_inclusive("endobj\n") {
            offsets.push(out.len());
            out.push_str(object);
        }
        let xref_at = out.len();
        let size = offsets.len().saturating_add(1);
        let _ = writeln!(out, "xref\n0 {size}");
        out.push_str("0000000000 65535 f \n");
        for offset in &offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
        );
        Document::open(out.into_bytes()).expect("the fixture is a valid PDF")
    }

    /// How many places a predicate found.
    fn found(predicate: fn(&Examination<'_>, &mut Findings), document: &Document) -> usize {
        let mut findings = Findings::default();
        let exam = Examination::new(document, Target::Four(Flavour::Plain));
        predicate(&exam, &mut findings);
        findings.seen()
    }

    /// The applicability columns this tranche turns on, asserted rather than described.
    ///
    /// ISO 19005-4 section 6.8 states no requirement, so every logical-structure row is part 2's
    /// and binds Level A alone; ISO 19005-4 section A.2 is PDF/A-4f's alone; and the row that asks
    /// an embedded file to be a PDF/A file is lifted by both annexes, so under part 4 it binds the
    /// plain profile and nothing else.
    #[test]
    fn the_rows_bind_the_levels_and_flavours_their_clauses_reach() {
        let row = |id: &str| {
            REQUIREMENTS
                .iter()
                .find(|requirement| requirement.id == id)
                .expect("the row is in this module")
        };

        for id in [
            "logical-structure/tagged-pdf",
            "logical-structure/mark-info-marked",
            "logical-structure/word-boundaries",
            "logical-structure/structure-tree-root",
            "logical-structure/role-map-terminates-at-a-standard-type",
            "logical-structure/catalog-language-identifier",
            "logical-structure/element-and-property-list-language-identifiers",
        ] {
            for target in Target::ALL {
                assert_eq!(
                    row(id).binds(target),
                    target == Target::Two(Level::A),
                    "{id} against {target}"
                );
            }
        }

        for target in Target::ALL {
            assert_eq!(
                row("embedded-files/pdfa-4f-carries-embedded-files").binds(target),
                target == Target::Four(Flavour::F),
                "{target}"
            );
            assert_eq!(
                row("embedded-files/embedded-file-is-itself-pdfa-in-the-plain-profile")
                    .binds(target),
                target == Target::Four(Flavour::Plain),
                "{target}"
            );
            assert_eq!(
                row("optional-content/no-automatic-states").binds(target),
                target.flavour().is_none(),
                "{target}: part 4 permits the AS key that part 2 forbids"
            );
        }
    }

    /// The three outright prohibitions, each on a fixture that states exactly the forbidden key.
    #[test]
    fn the_three_forbidden_keys_are_each_found_where_they_are_stated() {
        let clean = document("", "");
        assert_eq!(found(no_requirements_dictionary, &clean), 0);
        assert_eq!(found(no_alternate_presentations, &clean), 0);
        assert_eq!(found(no_presentation_steps, &clean), 0);

        assert_eq!(
            found(
                no_requirements_dictionary,
                &document(" /Requirements []", "")
            ),
            1
        );
        assert_eq!(
            found(
                no_alternate_presentations,
                &document(" /Names << /AlternatePresentations << /Names [] >> >>", "")
            ),
            1
        );

        let with_steps = page_document("", " /PresSteps << /Type /NavNode >>", "");
        assert_eq!(found(no_presentation_steps, &with_steps), 1);
    }

    /// The group census counts a reference where a group stands, and nothing else: a group's
    /// `/Usage` dictionary written with `/Type /OCG` (as `issue9949.pdf` holds one) is no group,
    /// while a group the content selects through `/Properties` and `/OCGs` leaves out is
    /// (ISO 32000-2 §8.11.2.1, §8.11.3.2, §8.11.4.2; ADR 3836).
    #[test]
    fn the_group_census_reads_where_a_reference_stands() {
        let groups = "4 0 obj\n<< /Type /OCG /Name (a) /Usage 5 0 R >>\nendobj\n\
                      5 0 obj\n<< /Type /OCG /CreatorInfo << /Creator (c) /Subtype /Artwork >> >>\n\
                      endobj\n6 0 obj\n<< /Type /OCG /Name (b) >>\nendobj\n";
        let listed = " /OCProperties << /OCGs [4 0 R] /D << /Name (d) /Order [4 0 R] >> >>";
        let usage_only = document(listed, groups);
        assert_eq!(
            super::optional_content_groups(&usage_only),
            vec![ObjectId::new(4, 0)]
        );
        assert_eq!(found(order_lists_every_group, &usage_only), 0);

        let selected = page_document(
            listed,
            " /Resources << /Properties << /oc1 6 0 R >> >>",
            groups,
        );
        assert_eq!(
            super::optional_content_groups(&selected),
            vec![ObjectId::new(4, 0), ObjectId::new(6, 0)]
        );
        // Once in `/OCGs`, once in `/D`'s `/Order`.
        assert_eq!(found(order_lists_every_group, &selected), 2);
    }

    /// ISO 19005-2 section 6.9: a configuration without a name, and two configurations sharing one.
    #[test]
    fn a_configuration_states_a_name_and_no_two_state_the_same_one() {
        let named = document(
            " /OCProperties << /OCGs [] /D << /Name (Default) >> \
              /Configs [<< /Name (German) >>] >>",
            "",
        );
        assert_eq!(found(configuration_names, &named), 0);

        let nameless = document(" /OCProperties << /OCGs [] /D << >> >>", "");
        assert_eq!(found(configuration_names, &nameless), 1);

        let duplicated = document(
            " /OCProperties << /OCGs [] /D << /Name (Same) >> /Configs [<< /Name (Same) >>] >>",
            "",
        );
        assert_eq!(found(configuration_names, &duplicated), 1);
    }

    /// ISO 19005-2 section 6.9: an `/Order` that names one group of two, including through nesting.
    #[test]
    fn an_order_array_has_to_reach_every_group_the_file_declares() {
        let complete = document(
            " /OCProperties << /OCGs [4 0 R 5 0 R] \
              /D << /Name (D) /Order [4 0 R [(Label) 5 0 R]] >> >>",
            "4 0 obj\n<< /Type /OCG /Name (One) >>\nendobj\n\
             5 0 obj\n<< /Type /OCG /Name (Two) >>\nendobj\n",
        );
        assert_eq!(
            found(order_lists_every_group, &complete),
            0,
            "a group named inside a nested array is still named"
        );

        let partial = document(
            " /OCProperties << /OCGs [4 0 R 5 0 R] /D << /Name (D) /Order [4 0 R] >> >>",
            "4 0 obj\n<< /Type /OCG /Name (One) >>\nendobj\n\
             5 0 obj\n<< /Type /OCG /Name (Two) >>\nendobj\n",
        );
        assert_eq!(found(order_lists_every_group, &partial), 1);
    }

    /// Review 2500's W09, the `/Order` half, counted: an indirect array naming itself twice is a
    /// cycle the walk does not re-enter, and a twenty-level doubling of nested arrays, each also
    /// naming a group, is entered once an object — two a level, not 2^20 — with every group read.
    #[test]
    fn an_order_array_naming_one_array_twice_is_read_once() {
        let looped = document(
            " /OCProperties << /OCGs [4 0 R] /D << /Name (D) /Order 5 0 R >> >>",
            "4 0 obj\n<< /Type /OCG /Name (One) >>\nendobj\n\
             5 0 obj\n[5 0 R 5 0 R]\nendobj\n",
        );
        assert_eq!(
            found(order_lists_every_group, &looped),
            1,
            "the group is not listed"
        );
        assert!(looped.cuts().is_empty(), "a cycle is not a cut");

        let levels = 20_u32;
        let mut extra = String::new();
        let mut groups = String::new();
        for level in 0..levels {
            let array = 4 + 2 * level;
            let group = array + 1;
            let next = array + 2;
            let tail = if level + 1 == levels {
                String::new()
            } else {
                format!(" {next} 0 R {next} 0 R")
            };
            let _ = write!(
                extra,
                "{array} 0 obj\n[{group} 0 R{tail}]\nendobj\n\
                 {group} 0 obj\n<< /Type /OCG /Name (G{level}) >>\nendobj\n"
            );
            let _ = write!(groups, " {group} 0 R");
        }
        let doubling = document(
            &format!(" /OCProperties << /OCGs [{groups}] /D << /Name (D) /Order [4 0 R] >> >>"),
            &extra,
        );
        let order = [Object::Reference(ObjectId::new(4, 0))];
        let mut walk = order_walk();
        let mut referenced = BTreeSet::new();
        order_entries(&doubling, &order, &mut walk, &mut referenced);
        assert_eq!(
            walk.entries(),
            u64::from(2 * levels),
            "each array and group once"
        );
        assert!(walk.end(&doubling).is_none());
        assert_eq!(referenced.len(), 2 * usize::try_from(levels).unwrap_or(0));
        assert_eq!(found(order_lists_every_group, &doubling), 0);
    }

    /// An `/Order` deeper than the walk's guard is cut, recorded, and reports no group missing:
    /// the groups past the cut were not read, which is not the same as not listed.
    #[test]
    fn an_order_past_its_depth_is_not_fully_read() {
        let mut order = String::from("4 0 R");
        for _ in 0..MAX_ORDER_DEPTH + 2 {
            order = format!("[{order}]");
        }
        let deep = document(
            &format!(" /OCProperties << /OCGs [4 0 R] /D << /Name (D) /Order {order} >> >>"),
            "4 0 obj\n<< /Type /OCG /Name (One) >>\nendobj\n",
        );
        assert_eq!(found(order_lists_every_group, &deep), 0);
        let cuts = deep.cuts();
        assert_eq!(cuts.len(), 1);
        assert_eq!(cuts[0].bound.name, "archive/optional-content-order-depth");
    }

    /// `/AS` is part 2's prohibition alone; the row is `Clauses::only_two`, and this is its body.
    #[test]
    fn an_automatic_state_entry_is_found_in_any_configuration() {
        let file = document(
            " /OCProperties << /OCGs [] /D << /Name (D) /AS [] >> >>",
            "",
        );
        assert_eq!(found(no_automatic_states, &file), 1);
    }

    /// ISO 19005-2 section 6.8 and ISO 19005-4 section 6.9, over a specification the name tree
    /// files indirectly.
    #[test]
    fn an_embedded_file_states_its_two_names_and_its_relationship() {
        let bare = document(
            " /Names << /EmbeddedFiles << /Names [(data) 4 0 R] >> >>",
            "4 0 obj\n<< /Type /Filespec /EF << /F 5 0 R >> >>\nendobj\n\
             5 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n",
        );
        assert_eq!(
            found(file_and_unicode_names, &bare),
            2,
            "neither F nor UF is stated, and each is its own place"
        );
        assert_eq!(found(relationship_stated, &bare), 1);

        let complete = document(
            " /Names << /EmbeddedFiles << /Names [(data) 4 0 R] >> >>",
            "4 0 obj\n<< /Type /Filespec /F (data.pdf) /UF (data.pdf) \
             /AFRelationship /Source /EF << /F 5 0 R >> >>\nendobj\n\
             5 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n",
        );
        assert_eq!(found(file_and_unicode_names, &complete), 0);
        assert_eq!(found(relationship_stated, &complete), 0);
        assert_eq!(found(pdfa_4f_carries_embedded_files, &complete), 0);
        assert_eq!(
            found(pdfa_4f_carries_embedded_files, &document("", "")),
            1,
            "ISO 19005-4 section A.2 makes the tree required of a PDF/A-4f file"
        );
    }

    /// ISO 19005-2 section 6.7.3.3 and section 6.7.3.4: a tree that is there, and a type that maps
    /// nowhere.
    #[test]
    fn a_structure_type_that_maps_to_no_standard_type_is_named() {
        let untagged = document("", "");
        assert_eq!(found(structure_tree_root, &untagged), 1);
        assert_eq!(
            found(role_map_terminates_at_a_standard_type, &untagged),
            0,
            "a file with no tree states no type that could fail to map"
        );

        let mapped = document(
            " /StructTreeRoot 4 0 R",
            "4 0 obj\n<< /Type /StructTreeRoot /K [5 0 R] /RoleMap << /Chapter /Sect >> >>\nendobj\n\
             5 0 obj\n<< /Type /StructElem /S /Chapter /P 4 0 R >>\nendobj\n",
        );
        assert_eq!(found(structure_tree_root, &mapped), 0);
        assert_eq!(found(role_map_terminates_at_a_standard_type, &mapped), 0);

        let unmapped = document(
            " /StructTreeRoot 4 0 R",
            "4 0 obj\n<< /Type /StructTreeRoot /K [5 0 R] >>\nendobj\n\
             5 0 obj\n<< /Type /StructElem /S /Chapter /P 4 0 R >>\nendobj\n",
        );
        assert_eq!(found(role_map_terminates_at_a_standard_type, &unmapped), 1);
    }

    /// ISO 19005-2 section 6.7.3.4 names ISO 32000-1's 14.8.4 as the list of standard types, so
    /// a type PDF 2.0 added is mapped like any other name at part 2 and is standard at part 4. The
    /// witness is `Rosen--Caring-Work` at 2a: an `/S /Artifact` element and no role map
    /// (ADR 5857).
    #[test]
    fn a_type_pdf_2_0_added_is_not_standard_at_part_2() {
        let artifact = document(
            " /StructTreeRoot 4 0 R",
            "4 0 obj\n<< /Type /StructTreeRoot /K [5 0 R] >>\nendobj\n\
             5 0 obj\n<< /Type /StructElem /S /Artifact /P 4 0 R >>\nendobj\n",
        );
        let at = |target| {
            let mut findings = Findings::default();
            role_map_terminates_at_a_standard_type(
                &Examination::new(&artifact, target),
                &mut findings,
            );
            findings.seen()
        };
        assert_eq!(at(Target::Two(Level::A)), 1);
        assert_eq!(at(Target::Four(Flavour::Plain)), 0);
    }

    /// ISO 32000-2 §14.8.6.1 makes the PDF 1.7 namespace the default one, and Annex M lists the
    /// types it holds beyond PDF 2.0's: an element stating no namespace is standard under one of
    /// them, and one stating PDF 2.0's own namespace is not.
    #[test]
    fn a_type_only_the_pdf_1_7_namespace_defines_is_standard_in_the_default_namespace() {
        for standard in ["Note", "TOC", "TOCI", "Reference", "BibEntry", "Code", "H3"] {
            let file = document(
                " /StructTreeRoot 4 0 R",
                &format!(
                    "4 0 obj\n<< /Type /StructTreeRoot /K [5 0 R] >>\nendobj\n\
                     5 0 obj\n<< /Type /StructElem /S /{standard} /P 4 0 R >>\nendobj\n"
                ),
            );
            assert_eq!(
                found(role_map_terminates_at_a_standard_type, &file),
                0,
                "{standard}"
            );
        }
        let in_pdf_2 = document(
            " /StructTreeRoot 4 0 R",
            "4 0 obj\n<< /Type /StructTreeRoot /K [5 0 R] >>\nendobj\n\
             5 0 obj\n<< /Type /StructElem /S /Note /P 4 0 R /NS 6 0 R >>\nendobj\n\
             6 0 obj\n<< /Type /Namespace /NS (http://iso.org/pdf2/ssn) >>\nendobj\n",
        );
        assert_eq!(found(role_map_terminates_at_a_standard_type, &in_pdf_2), 1);
    }

    /// ISO 19005-2 section 6.7.4, over the four shapes the language-identifier sentence of either
    /// edition's 14.9.2.2 distinguishes.
    ///
    /// The tags are the corpus's own witnesses for the clause, which is why they are these rather
    /// than invented ones: `zh-Hant-HK` and `ru-petr1708` exercise the script, region and variant
    /// subtags, and each refusal names a different way of not being a `Language-Tag` — a digit
    /// where the primary subtag goes, a separator that is not a hyphen, and an empty subtag.
    #[test]
    fn a_catalog_language_is_a_language_tag_or_the_empty_string() {
        for accepted in ["zh-Hant-HK", "lv", "ru-petr1708", "hr-ba", ""] {
            let file = document(&format!(" /Lang ({accepted})"), "");
            assert_eq!(
                found(catalog_language_identifier, &file),
                0,
                "{accepted:?} is a language identifier"
            );
        }
        assert_eq!(
            found(catalog_language_identifier, &document("", "")),
            0,
            "the subclause only recommends that a file state a default language"
        );
        for refused in ["12-BE", "de/AT", "-BG"] {
            let file = document(&format!(" /Lang ({refused})"), "");
            assert_eq!(
                found(catalog_language_identifier, &file),
                1,
                "{refused:?} is not"
            );
        }
        assert_eq!(
            found(catalog_language_identifier, &document(" /Lang /en", "")),
            1,
            "a language identifier is a text string, so a name is not one"
        );
    }

    /// ISO 19005-2 section 6.7.4 names ISO 32000-1:2008, 14.9.2, whose language identifier is an
    /// RFC 3066 tag, and RFC 3066 section 2.1 admits a tag BCP 47 does not: any subtags of one to
    /// eight letters or digits after a primary subtag of letters. `en-a` ends in a singleton with
    /// no extension after it and `de-DE-DE` states a second two-letter subtag after the region,
    /// both ill-formed under RFC 5646 section 2.1 and both conforming in a PDF/A-2 file, on the
    /// catalog and on a structure element alike.
    #[test]
    fn a_part_two_language_is_an_rfc_3066_tag_which_bcp_47_does_not_narrow() {
        for tag in ["en-a", "de-DE-DE"] {
            assert!(
                !pdf_model::structure::well_formed_language_tag(tag),
                "{tag:?} is meant to be a tag only the earlier edition admits"
            );
            let on_the_catalog = document(&format!(" /Lang ({tag})"), "");
            assert_eq!(
                found(catalog_language_identifier, &on_the_catalog),
                0,
                "{tag:?}"
            );
            let on_an_element = document(
                " /StructTreeRoot 4 0 R",
                &format!(
                    "4 0 obj\n<< /Type /StructTreeRoot /K [5 0 R] >>\nendobj\n\
                     5 0 obj\n<< /Type /StructElem /S /P /P 4 0 R /Lang ({tag}) >>\nendobj\n"
                ),
            );
            assert_eq!(
                found(element_language_identifiers, &on_an_element),
                0,
                "{tag:?}"
            );
        }
        let element_not_a_tag = document(
            " /StructTreeRoot 4 0 R",
            "4 0 obj\n<< /Type /StructTreeRoot /K [5 0 R] >>\nendobj\n\
             5 0 obj\n<< /Type /StructElem /S /P /P 4 0 R /Lang (de/AT) >>\nendobj\n",
        );
        assert_eq!(found(element_language_identifiers, &element_not_a_tag), 1);
    }

    /// ISO 19005-2 section 6.8, ISO 19005-4 section 6.9: the half of the rule that needs no
    /// recursion.
    ///
    /// A stream that is not a PDF at all conforms to no part of ISO 19005; one that is a PDF and
    /// declares no part has established nothing the clause's condition rests on
    /// (`doc/adr/2278`); one declaring part 1 is passed over, the part this crate cannot judge.
    #[test]
    fn an_embedded_file_that_is_not_a_pdf_conforms_to_no_part_of_iso_19005() {
        let embedding = |data: &str| {
            let length = data.len();
            document(
                " /Names << /EmbeddedFiles << /Names [(data) 4 0 R] >> >>",
                &format!(
                    "4 0 obj\n<< /Type /Filespec /F (data) /UF (data) /AFRelationship /Source \
                     /EF << /F 5 0 R >> >>\nendobj\n\
                     5 0 obj\n<< /Length {length} >>\nstream\n{data}\nendstream\nendobj\n"
                ),
            )
        };
        assert_eq!(
            found(embedded_file_is_itself_pdfa, &embedding("Test text")),
            1,
            "nine bytes of text are not a PDF document"
        );
        assert_eq!(
            found(embedded_file_is_itself_pdfa, &document("", "")),
            0,
            "a document that embeds nothing has nothing to be judged"
        );
        let pdf = |catalog: &str, more: &str| {
            format!(
                "%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R{catalog} >>\nendobj\n\
                 2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n{more}\
                 trailer\n<< /Root 1 0 R >>\n%%EOF"
            )
        };
        assert_eq!(
            found(embedded_file_is_itself_pdfa, &embedding(&pdf("", ""))),
            1,
            "a PDF document stating no part of ISO 19005 has not established the condition"
        );
        let packet = "<?xpacket begin=\"\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\
                      <x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF \
                      xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
                      <rdf:Description rdf:about=\"\" \
                      xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\">\
                      <pdfaid:part>1</pdfaid:part><pdfaid:conformance>B</pdfaid:conformance>\
                      </rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end=\"w\"?>";
        let declared = pdf(
            " /Metadata 3 0 R",
            &format!(
                "3 0 obj\n<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{packet}\n\
                 endstream\nendobj\n",
                packet.len()
            ),
        );
        assert_eq!(
            found(embedded_file_is_itself_pdfa, &embedding(&declared)),
            0,
            "a PDF document declaring part 1 is the claim this crate cannot judge"
        );
    }

    /// Which part an embedded file may declare is the enclosing part's list, and the lists differ.
    ///
    /// ISO 19005-2 section 6.8 lets a file specification carry an embedded file, and a name
    /// dictionary an `EmbeddedFiles` tree, on the condition that the embedded file complies with
    /// ISO 19005-1 or with part 2; ISO 19005-4 section 6.9 requires an embedded file to conform
    /// with part 1, 2 or 4. Part 2 section 6.6.4 and part 4 section 6.7.3 have a conforming file
    /// state its own part number, so a file declaring a part off the list conforms to none on it:
    /// the expected verdict is the admission sentence, whatever else the file holds. A file on the
    /// list is held to its own part instead (its sentence names the target it fails), and part 1
    /// is passed over (`doc/questions/A17`).
    #[test]
    fn an_embedded_file_declaring_a_part_its_container_does_not_admit_fails_on_that_alone() {
        let declaring = |part: &str| {
            let packet = format!(
                "<?xpacket begin=\"\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\
                 <x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF \
                 xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
                 <rdf:Description rdf:about=\"\" \
                 xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\">\
                 <pdfaid:part>{part}</pdfaid:part><pdfaid:conformance>B</pdfaid:conformance>\
                 </rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end=\"w\"?>"
            );
            let length = packet.len();
            format!(
                "%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R /Metadata 3 0 R >>\nendobj\n\
                 2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n\
                 3 0 obj\n<< /Type /Metadata /Subtype /XML /Length {length} >>\nstream\n\
                 {packet}\nendstream\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF"
            )
        };
        let verdict = |part: &str, container: Part| match judge_embedded(
            declaring(part).into_bytes().into(),
            container,
        )
        .0
        {
            EmbeddedVerdict::Fails(sentence) => Some(sentence),
            EmbeddedVerdict::Conforms | EmbeddedVerdict::TakenOnItsDeclaration => None,
        };
        let refused = |sentence: Option<String>| {
            sentence.is_some_and(|sentence| sentence.contains("admits an embedded file only"))
        };
        let judged = |sentence: Option<String>| {
            sentence.is_some_and(|sentence| sentence.starts_with("an embedded file declares PDF/A"))
        };

        assert_eq!(verdict("1", Part::Two), None, "part 1 is on 6.8's list");
        assert!(judged(verdict("2", Part::Two)), "part 2 is on 6.8's list");
        assert!(
            refused(verdict("3", Part::Two)),
            "6.8 names parts 1 and 2 only"
        );
        assert!(
            refused(verdict("4", Part::Two)),
            "6.8 names parts 1 and 2 only"
        );

        assert_eq!(verdict("1", Part::Four), None, "part 1 is on 6.9's list");
        assert!(judged(verdict("2", Part::Four)), "part 2 is on 6.9's list");
        assert!(
            refused(verdict("3", Part::Four)),
            "6.9 names parts 1, 2 and 4 only"
        );
        assert!(judged(verdict("4", Part::Four)), "part 4 is on 6.9's list");
    }

    /// An embedded file whose data no reader decodes shows no conformance either: a `/Filter`
    /// that is neither a name nor an array (ISO 32000-2 Table 5), a filter no table names, and a
    /// Flate stream whose bytes are no deflate data are each recorded, not passed.
    #[test]
    fn an_embedded_file_whose_data_was_not_decoded_is_recorded() {
        let embedding = |entries: &str| {
            let data = "Test text";
            let length = data.len();
            document(
                " /Names << /EmbeddedFiles << /Names [(data) 4 0 R] >> >>",
                &format!(
                    "4 0 obj\n<< /Type /Filespec /F (data) /UF (data) /AFRelationship /Source \
                     /EF << /F 5 0 R >> >>\nendobj\n\
                     5 0 obj\n<< /Length {length} {entries} >>\nstream\n{data}\nendstream\n\
                     endobj\n"
                ),
            )
        };
        for entries in ["/Filter 5", "/Filter /NoSuchDecode", "/Filter /FlateDecode"] {
            assert_eq!(
                found(embedded_file_is_itself_pdfa, &embedding(entries)),
                1,
                "{entries}"
            );
        }
    }

    /// Review 2500's W10, counted: two thousand file specifications naming one embedded stream
    /// judge it once, and every one of them is still reported — through the row's predicate and
    /// through the converter's own question, which share the document's memo.
    #[test]
    fn one_embedded_stream_named_by_many_specifications_is_judged_once() {
        let specifications = 2_000_usize;
        let stream = specifications + 4;
        let mut extra = String::new();
        for number in 4..stream {
            let _ = write!(
                extra,
                "{number} 0 obj\n<< /Type /Filespec /F (data) /UF (data) /AFRelationship \
                 /Source /EF << /F {stream} 0 R /UF {stream} 0 R >> >>\nendobj\n"
            );
        }
        let data = "Test text";
        let _ = write!(
            extra,
            "{stream} 0 obj\n<< /Length {} >>\nstream\n{data}\nendstream\nendobj\n",
            data.len()
        );
        let document = document("", &extra);
        let before = STREAMS_JUDGED.get();
        assert_eq!(
            found(embedded_file_is_itself_pdfa, &document),
            specifications
        );
        assert_eq!(
            STREAMS_JUDGED.get() - before,
            1,
            "one judgement for one stream"
        );
        let specification = document.get(ObjectId::new(4, 0));
        let specification = specification
            .as_dict()
            .expect("object 4 is a specification");
        assert!(super::embedded_file_fails(
            &document,
            specification,
            Target::Four(Flavour::Plain)
        ));
        assert_eq!(
            STREAMS_JUDGED.get() - before,
            1,
            "the converter's question finds the row's verdict"
        );
    }

    /// Internet RFC 2046's composition, and nothing beyond it.
    ///
    /// The two `model/` types are ISO 32000-2 §13.6.3's own, and they are why the seven top-level
    /// types the RFC lists are not required here.
    #[test]
    fn a_media_type_is_a_type_and_a_subtype_around_a_solidus() {
        for good in [
            &b"application/pdf"[..],
            b"application/octet-stream",
            b"model/u3d",
            b"text/csv",
        ] {
            assert!(is_media_type(good), "{}", String::from_utf8_lossy(good));
        }
        for bad in [
            &b"application"[..],
            b"/pdf",
            b"application/",
            b"application/pdf; charset=utf-8",
            b"",
        ] {
            assert!(!is_media_type(bad), "{}", String::from_utf8_lossy(bad));
        }
    }

    /// The rule reaches an embedded file the document associates and no other.
    ///
    /// §14.13.1 makes an `AF` array what connects a specification to an object, so the same
    /// malformed `Subtype` is a failure in the first document and nothing in the second.
    #[test]
    fn only_an_associated_files_media_type_is_judged() {
        let specification = "4 0 obj\n<< /Type /Filespec /F (data.pdf) /UF (data.pdf) \
                             /AFRelationship /Data /EF << /F 5 0 R >> >>\nendobj\n\
                             5 0 obj\n<< /Type /EmbeddedFile /Subtype /application /Length 0 >>\n\
                             stream\n\nendstream\nendobj\n";
        let associated = document(" /AF [4 0 R]", specification);
        assert_eq!(found(associated_file_media_type, &associated), 1);

        let unassociated = document("", specification);
        assert_eq!(found(associated_file_media_type, &unassociated), 0);

        let proper = "4 0 obj\n<< /Type /Filespec /F (data.pdf) /UF (data.pdf) \
                      /AFRelationship /Data /EF << /F 5 0 R >> >>\nendobj\n\
                      5 0 obj\n<< /Type /EmbeddedFile /Subtype /application#2Fpdf /Length 0 >>\n\
                      stream\n\nendstream\nendobj\n";
        assert_eq!(
            found(
                associated_file_media_type,
                &document(" /AF [4 0 R]", proper)
            ),
            0,
            "a name writing the solidus as #2F is the media type it decodes to"
        );
    }
}
