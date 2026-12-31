//! Metadata: ISO 19005-2 section 6.6 and ISO 19005-4 section 6.7.
//!
//! The subclause that carries the file's own claim to be PDF/A, and it is the most consequential
//! row in this crate: everything else here decides whether a document *is* what it says, and the
//! identification schema is where it says it. Both parts close the subclause by warning that the
//! properties do not settle conformance on their own — [`crate::report`] is built on that
//! sentence — so what these rows judge is the claim, never the conformance.
//!
//! # Three things the two parts disagree about, and one printing error
//!
//! - **The schema's namespace URI is printed differently.** ISO 19005-2 section 6.6.4 gives it
//!   with an `http` scheme and ISO 19005-4 section 6.7.3 with an `https` one, and erratum #123
//!   (`crate::errata`) corrects part 4 to `http` with a note that an implementation may accept
//!   `https` as well. So `http` is the URI both parts state, and the `https` spelling is accepted
//!   for both on the erratum's own permission — [`IDENTIFICATION_URIS`].
//! - **Part 4 adds `pdfaid:rev` and takes the conformance level away from every file but two.**
//!   Part 2's level is A, B or U and every conforming file states one; part 4's is E or F and
//!   only a PDF/A-4e or PDF/A-4f file may state anything at all.
//! - **Part 4's Table 2 spells the conformance property with a `pdfa` prefix**, in a schema whose
//!   required prefix the same table gives as `pdfaid` and whose namespace is the identification
//!   one. Erratum #123 corrects the cell to `pdfaid:conformance`, so these rows look the property
//!   up in the identification namespace whatever prefix spells it, which is the corrected text.
//! - Part 2 builds its own extension-schema machinery (section 6.6.2.3, five tables of it); part 4
//!   replaces the whole of it with one sentence pointing at ISO 16684-2, a standard this project
//!   does not hold. So section 6.6.2.3's three rows are implemented and section 6.7.2.3's is not,
//!   and the reasons are entirely different reasons.
//!
//! # section 6.6.2.3, and the standard this crate had to go and read
//!
//! Section 6.6.2.3.1 requires every property to use a predefined schema or an extension schema, and
//! *using* a schema means carrying the value type it gives the property. Deciding that needs the
//! XMP Specification's own tables, which ISO 19005-2 lists in its bibliography with a public
//! address and which are read here into [`PREDEFINED`]. The three rows divide the subclause like
//! this, and the division is stated because the clauses overlap:
//!
//! - **section 6.6.2.3.1** judges the *predefined* half — the shape of a value, the spelling of its
//!   scalar, and the language qualifiers a language alternative's items are defined to carry.
//! - **section 6.6.2.3.2** judges the other half, a property no predefined schema defines — in a
//!   namespace none owns, or under a name the owning schema does not have — and no embedded
//!   extension schema describes, because section 6.6.2.3.1 states that half by deferring to
//!   section 6.6.2.3.2.
//! - **section 6.6.2.3.3** judges the description itself: every field of its four tables present,
//!   each spelled with the prefix its table requires. What it does not judge, and says so in a
//!   row of its own, is the one sentence of that subclause that reads a field's *value*: a
//!   property's value type names one the XMP Specification defines or one the same schema
//!   defines.
//!
//! # The XMP standard's serialisation, and the six rows it is split into
//!
//! ISO 16684-1:2012 is held as an iTeh preview, clause 1 to section 7.2; the rest of its clause 7
//! is read in Adobe's *XMP Specification Part 1* (2012), which prints itself as ISO
//! 16684-1:2011(E) and reads word for word as the preview over their overlap (ADR 7110, which
//! argues the stand-in section by section). The rows are split by what each needs:
//! `metadata/xmp-packets-state-one-rdf-element`, `metadata/xmp-packets-meet-the-xmp-data-model`
//! and `metadata/xmp-character-data-only-in-simple-values` are the sections the preview held;
//! `metadata/xmp-packets-use-only-the-rdf-xmp-presents` and
//! `metadata/xmp-packets-describe-one-resource` are what a packet's *spelling* shows of sections
//! 6.1 and 7.2 to 7.9 without knowing each value's form; and
//! `metadata/xmp-packets-meet-the-xmp-serialisation` keeps the shapes that do need the form,
//! which `pdf_model::xmp` decides and does not report as spelled.
//!
//! **The character-data row is a check because a reader supplies it rather than a text**:
//! `pdf_model::xmp` says where each run of character data sits. A reason that names a missing reader decays the way
//! one that names a missing standard does not.
//!
//! **One thing the preview withdraws rather than adds.** The old row's reason named an encoding —
//! that a UTF-16 packet might not be XMP at all. Section 7.1 says the opposite: it names UTF-8,
//! UTF-16 and UTF-32, puts the choice between them beyond that standard's scope, and leaves it to
//! whichever standard embeds the packet. Neither ISO 19005 part states one. ISO 32000-2 §14.3.2
//! does, as the working group's Issue #296 corrects it — all XMP metadata in PDF encoded as UTF-8
//! — and under ADR 3581 that is the standard part 4 embeds a packet in, so it is a requirement of
//! its own rather than this row's: `metadata/xmp-packets-encoded-as-utf-8`, part 4's alone, because
//! parts 2 and 3 embed the packet in ISO 32000-1:2008, whose 14.3.2 states no encoding (ADRs 6326
//! and 6373).
//!
//! **And the two parts do not ask the same thing of a packet**, which is why the data-model row
//! is part 2's alone. Part 2 asks for two things — conformance to the XMP specification, and
//! well-formedness under XML and RDF/XML — where part 4 asks for one, well-formedness as XMP
//! defines it; and ISO 16684-1 defines well-formedness in section 7.1, by requiring serialised
//! XMP to be well-formed XML and well-formed RDF. So part 4's sentence is part 2's second
//! sentence with the reference indirected, and part 2's first sentence, the one asking for
//! conformance, has no counterpart. Clause 6 is the abstract data model rather than the grammar,
//! so it binds where conformance is asked for. The grammar reaches part 4 all the same, through
//! that subclause's own first sentence and ISO 32000-2 §14.3.2 — which is why the `rdf:RDF` row
//! binds both parts and the data-model row does not.
//!
//! **A name in no namespace is the data model's fault only where XML allowed it.** A prefix no
//! declaration binds is a Namespaces in XML fault before it is a data-model one, and RDF/XML takes
//! no document with one, so `metadata/xmp-packets-well-formed` reports it at both parts and the
//! data-model row adds its own sentence at part 2 (`doc/adr/2412`).
//!
//! # section 6.6.6 and section 6.7.5, one subclause each, and only one of them a check
//!
//! The provenance subclauses ask that each high-level action be recorded in `xmpMM:History` and
//! then *require* fields of each action that is recorded — three in part 2, two in part 4, which
//! demotes `parameters` to a recommendation.
//!
//! **Part 2's is outside validation.** PDF Association `TechNote 0010`, which this tree now holds
//! and which `crate::clarification` reads, records at item A021 the ISO working group resolving
//! that parts 2 and 3 are to be read as if requirements on `xmpMM:History` were requirements on
//! the writing application and thus irrelevant to ISO 19005 validation. That is why veraPDF
//! checks neither subclause and why its corpus names every witness a pass. The resolution is read
//! from the note itself rather than at second hand — a test fixture's outline and a conference
//! summary contradict it, and principle 5 refuses both. The row stays,
//! reports nothing, and says why — `doc/adr/0931`.
//!
//! **Part 4's stands on part 4's own text**, published in 2020 with `action` and `when` still
//! required, three years after a note in the technical note said the proposal had been accepted
//! in principle for the part then being drafted. A published standard outranks a note about an
//! intention.
//!
//! # section 6.6.5 and section 6.7.4, two revisions of one file
//!
//! The file-identifier rule compares one revision of a file with the one before it, and the earlier
//! one is *in the file*: ISO 32000-2 §7.5.6's incremental update appends, so an updated document
//! still carries its earlier cross-reference sections, trailers, catalogs and packets.
//! `pdf_syntax::Document::each_revision` reads each revision through the table it had, so the
//! clause's condition — a history entry *added* — and its obligation — the changing half of `ID`
//! moved — are both read with the accessors every other row uses. ADR 0929 had the blocker and
//! ADR 5581 has the check.
//!
//! # The clause that binds a reader, and the one that binds nobody
//!
//! **A clause whose only requirement is addressed to a processor used to get no row here**, on the
//! reasoning that this crate judges a file. The reasoning was right and the conclusion was wrong —
//! a requirement named only in a module header is invisible in a verdict — so ISO 19005-2 section
//! 6.6.3 is now a [`Check::Processor`] row: its one requirement is that a conforming reader ignore
//! the document information dictionary, the file is expressly permitted to carry one, and the
//! consistency of its values with the metadata stream is a recommendation. Part 4 states the whole
//! subject in section 6.1.3 instead, which is the file-structure tranche's row.
//!
//! **ISO 19005-2 section 6.6.2.2 and ISO 19005-4 section 6.7.2.2 still have no row, and that is
//! different**: their namespace-prefix table is recommended rather than required, so there is no
//! requirement to carry. What those subclauses *do* state is the sentence that makes a prefix
//! binding wherever one is identified as required — which is what
//! `metadata/identification-schema-prefix` rests on.

use std::collections::{BTreeMap, BTreeSet};

use pdf_model::xmp::{Detail, Name, Property as XmpProperty, RDF, RdfDeparture, Value, XML, Xmp};
use pdf_syntax::{Document, Object, ObjectId, Stream};

use crate::Examination;
use crate::finding::{Findings, Where};
use crate::iso_8601;
use crate::requirement::{Applies, Check, Clauses, Requirement};
use crate::target::{Flavour, Level, Target};

/// The rows this module contributes, which `super::TRANCHES` concatenates.
pub(super) static REQUIREMENTS: &[Requirement] = &[
    Requirement {
        id: "metadata/catalog-metadata-stream",
        asks: "The document catalog shall state a Metadata key whose value is a metadata stream \
               as ISO 32000-2 §14.3.2 defines one.",
        clauses: Clauses::both("6.6.2.1", "6.7.2.1"),
        applies: Applies::Always,
        check: Check::Implemented(catalog_metadata_stream),
    },
    Requirement {
        id: "metadata/metadata-streams-state-their-type",
        asks: "Every metadata stream other than the catalog's shall state /Type /Metadata and \
               /Subtype /XML, which ISO 32000-2 §14.3.2 makes required entries of one.",
        clauses: Clauses::both("6.6.2.1", "6.7.2.1"),
        applies: Applies::Always,
        check: Check::Implemented(metadata_streams_state_their_type),
    },
    Requirement {
        id: "metadata/xmp-packets-well-formed",
        asks: "Every metadata stream in the file shall carry an XMP packet that parses.",
        clauses: Clauses::both("6.6.2.1", "6.7.2.1"),
        applies: Applies::Always,
        check: Check::Implemented(xmp_packets_well_formed),
    },
    Requirement {
        id: "metadata/xmp-packets-state-one-rdf-element",
        asks: "Each XMP packet shall be serialised as a single rdf:RDF element.",
        clauses: Clauses::both("6.6.2.1", "6.7.2.1"),
        applies: Applies::Always,
        check: Check::Implemented(xmp_packets_state_one_rdf_element),
    },
    Requirement {
        id: "metadata/xmp-packets-meet-the-xmp-data-model",
        asks: "Every XMP packet shall meet the XMP standard's data model: a property name \
               unique within the packet and carrying a namespace, a field name unique within \
               its structure, an array whose items are all one form, and neither the RDF nor \
               the XML namespace borrowed for a property or a field.",
        clauses: Clauses::only_two("6.6.2.1"),
        applies: Applies::Always,
        check: Check::Implemented(xmp_packets_meet_the_xmp_data_model),
    },
    Requirement {
        id: "metadata/xmp-packets-describe-one-resource",
        asks: "All the properties one XMP packet states shall describe a single resource.",
        clauses: Clauses::only_two("6.6.2.1"),
        applies: Applies::Always,
        check: Check::Implemented(xmp_packets_describe_one_resource),
    },
    Requirement {
        id: "metadata/xmp-character-data-only-in-simple-values",
        asks: "An XMP packet shall carry character data that is not white space only in the \
               element content of the leaf elements standing for its simple values.",
        clauses: Clauses::both("6.6.2.1", "6.7.2.1"),
        applies: Applies::Always,
        check: Check::Implemented(xmp_character_data_only_in_simple_values),
    },
    Requirement {
        id: "metadata/xmp-packets-use-only-the-rdf-xmp-presents",
        asks: "An XMP packet shall use only the RDF syntax the XMP standard presents: no other \
               RDF term, no rdf:parseType but Resource, only descriptions directly in rdf:RDF, \
               rdf:about only on those, and no xml:lang on a description, a container or \
               rdf:value.",
        clauses: Clauses::both("6.6.2.1", "6.7.2.1"),
        applies: Applies::Always,
        check: Check::Implemented(xmp_packets_use_only_the_rdf_xmp_presents),
    },
    Requirement {
        id: "metadata/xmp-packets-meet-the-xmp-serialisation",
        asks: "Every XMP packet shall use the canonical RDF serialisation the XMP standard \
               defines, and only those equivalent RDF forms it permits.",
        clauses: Clauses::both("6.6.2.1", "6.7.2.1"),
        applies: Applies::Always,
        check: Check::Unchecked(
            "the text is held — Adobe's XMP Specification Part 1, read as ISO 16684-1's (ADR \
             7110) — and what is left of it needs a reader rather than a text. Sections 7.5 to \
             7.9 shape each value by its form: a simple value as text or rdf:resource, a \
             structure as one nested description, an array as exactly one container of \
             rdf:li, a general qualifier as rdf:value beside its qualifiers, and section \
             7.9.2.4's field attributes all or none. `pdf_model::xmp` decides each value's form \
             and does not report how it was spelled, so none of these can be asked of it yet. \
             What a spelling shows without the form is `metadata/xmp-packets-use-only-the-rdf-\
             xmp-presents`'s. **The encoding is not part of it**: section 7.1 puts the choice \
             between UTF-8, UTF-16 and UTF-32 beyond that standard's own scope and leaves it to \
             whichever standard embeds the packet, which for part 4 is ISO 32000-2 §14.3.2 as \
             its Issue #296 corrects it: a requirement of its own, \
             `metadata/xmp-packets-encoded-as-utf-8` (ADR 6373)",
        ),
    },
    Requirement {
        id: "metadata/xmp-packet-header-attributes",
        asks: "No XMP packet header shall state the bytes or encoding attributes, both of which \
               the XMP standard deprecates.",
        clauses: Clauses::both("6.6.2.1", "6.7.2.1"),
        applies: Applies::Always,
        check: Check::Implemented(xmp_packet_header_attributes),
    },
    Requirement {
        id: "metadata/xmp-packets-encoded-as-utf-8",
        asks: "Every XMP packet in a metadata stream shall be encoded as UTF-8, which ISO 32000-2 \
               §14.3.2 requires of all XMP metadata in PDF as the working group's Issue #296 \
               corrects it.",
        clauses: Clauses::only_four("6.7.2.1"),
        applies: Applies::Always,
        check: Check::Implemented(xmp_packets_encoded_as_utf_8),
    },
    Requirement {
        id: "metadata/properties-use-known-schemas",
        asks: "Every property an XMP packet states in a predefined schema shall be used as that \
               schema defines it — the value type it is given, and the language qualifiers a \
               language alternative's items carry — and every property an extension schema \
               describes, in the form its described value type fixes.",
        clauses: Clauses::only_two("6.6.2.3.1"),
        applies: Applies::Always,
        check: Check::Implemented(properties_use_known_schemas),
    },
    Requirement {
        id: "metadata/extension-schemas-embedded",
        asks: "Every extension schema a metadata stream uses shall be described inside that \
               stream or inside the catalog's, using the extension schema container schema.",
        clauses: Clauses::only_two("6.6.2.3.2"),
        applies: Applies::Always,
        check: Check::Implemented(extension_schemas_embedded),
    },
    Requirement {
        id: "metadata/extension-schema-container-fields",
        asks: "An extension schema container schema shall state every field of the four value \
               types the subclause tabulates, each spelled with the prefix its table requires, \
               and a property's category as one of the two values its closed choice lists.",
        clauses: Clauses::only_two("6.6.2.3.3"),
        applies: Applies::Always,
        check: Check::Implemented(extension_schema_container_fields),
    },
    Requirement {
        id: "metadata/extension-schema-structure-fields-are-described",
        asks: "A property an extension schema types with one of its own custom value types shall \
               state, in any structure it carries, only the fields that value type describes.",
        clauses: Clauses::only_two("6.6.2.3.1"),
        applies: Applies::Always,
        check: Check::Implemented(extension_schema_structure_fields),
    },
    Requirement {
        id: "metadata/extension-property-value-types-are-defined",
        asks: "A property an extension schema describes shall name, as its value type, one the \
               XMP Specification defines or one the same extension schema defines.",
        clauses: Clauses::only_two("6.6.2.3.3"),
        applies: Applies::Always,
        check: Check::Implemented(extension_property_value_types_are_defined),
    },
    Requirement {
        id: "metadata/schema-associated-file",
        asks: "Where a metadata stream names an associated file describing its schema, that \
               file's data shall conform to ISO 16684-2.",
        clauses: Clauses::only_four("6.7.2.3"),
        applies: Applies::Always,
        check: Check::Unchecked(
            "checking it means validating an XMP schema description against ISO 16684-2, which \
             is not a standard this project holds",
        ),
    },
    Requirement {
        id: "metadata/identification-schema-prefix",
        asks: "Every property of the identification schema shall be spelled with the prefix the \
               subclause makes required for it, pdfaid.",
        clauses: Clauses::both("6.6.4", "6.7.3"),
        applies: Applies::Always,
        check: Check::Implemented(identification_schema_prefix),
    },
    Requirement {
        id: "metadata/document-information-dictionary-ignored",
        asks: "A conforming reader shall ignore a document information dictionary the file states.",
        clauses: Clauses::only_two("6.6.3"),
        applies: Applies::Always,
        check: Check::Processor(
            "the subclause's one requirement is what a reader does with the dictionary, and the \
             file is expressly permitted to carry it; the consistency of its values with the \
             metadata stream is the same subclause's recommendation, not a rule",
        ),
    },
    Requirement {
        id: "metadata/identification-part-number",
        asks: "The identification schema shall state a part number of 2.",
        clauses: Clauses::only_two("6.6.4"),
        applies: Applies::Always,
        check: Check::Implemented(identification_part_two),
    },
    Requirement {
        id: "metadata/identification-conformance-level",
        asks: "The identification schema shall state a conformance level of A, B or U, and no \
               level below the one the file is held to.",
        clauses: Clauses::only_two("6.6.4"),
        applies: Applies::Always,
        check: Check::Implemented(identification_conformance_level),
    },
    Requirement {
        id: "metadata/identification-declares-level-a",
        asks: "A Level A file shall state A as its conformance level.",
        clauses: Clauses::only_two("6.6.4"),
        applies: Applies::FromLevel(Level::A),
        check: Check::Implemented(identification_declares_level_a),
    },
    Requirement {
        id: "metadata/identification-amendment-and-corrigendum",
        asks: "Where the file conforms to a version of the part defined by an amendment or a \
               corrigendum, the identification schema shall state its number and year.",
        clauses: Clauses::only_two("6.6.4"),
        applies: Applies::Always,
        check: Check::Unchecked(
            "whether a file conforms to a version of the part an amendment or a corrigendum \
             defines is not a fact the file states anywhere but in these two properties, and the \
             subclause's last paragraph says the identification values do not by themselves \
             determine conformance, so an absent entry and a correct one look the same from here \
             (ADR 6534)",
        ),
    },
    Requirement {
        id: "metadata/identification-amendment-form",
        asks: "Where the file conforms to a version of the part defined by an amendment or a \
               corrigendum, its identifier shall be the number and the year, separated by a colon.",
        clauses: Clauses::only_two("6.6.4"),
        applies: Applies::Always,
        check: Check::Unchecked(
            "the sentence gives the form for a file that conforms to a version of the part an \
             amendment or a corrigendum defines, and the subclause's last paragraph says the \
             identification values do not by themselves determine conformance: a stated \
             identifier does not bring the file under the sentence, and nothing else in the file \
             says which version it was written against, so the value of one is not judged (ADR \
             6534)",
        ),
    },
    Requirement {
        id: "metadata/identification-part-number-four",
        asks: "The identification schema shall state a part number of 4.",
        clauses: Clauses::only_four("6.7.3"),
        applies: Applies::Always,
        check: Check::Implemented(identification_part_four),
    },
    Requirement {
        id: "metadata/identification-revision-year",
        asks: "The identification schema shall state, as its revision, the four-digit publication \
               year of the revision of the part the file conforms to — 2020 for this one.",
        clauses: Clauses::only_four("6.7.3"),
        applies: Applies::Always,
        check: Check::Implemented(identification_revision_year),
    },
    Requirement {
        id: "metadata/identification-states-no-flavour",
        asks: "A file that is neither PDF/A-4e nor PDF/A-4f shall state no conformance property \
               at all.",
        clauses: Clauses::only_four("6.7.3"),
        applies: Applies::Flavours(&[Flavour::Plain]),
        check: Check::Implemented(identification_states_no_flavour),
    },
    Requirement {
        id: "metadata/identification-declares-flavour-e",
        asks: "A PDF/A-4e file shall state E as its conformance property.",
        clauses: Clauses::only_four("6.7.3"),
        applies: Applies::Flavours(&[Flavour::E]),
        check: Check::Implemented(identification_declares_flavour_e),
    },
    Requirement {
        id: "metadata/identification-declares-flavour-f",
        asks: "A PDF/A-4f file shall state F as its conformance property.",
        clauses: Clauses::only_four("6.7.3"),
        applies: Applies::Flavours(&[Flavour::F]),
        check: Check::Implemented(identification_declares_flavour_f),
    },
    Requirement {
        id: "metadata/file-identifier-changes-with-history",
        asks: "A file that gains an XMP history entry shall change the second half of the \
               trailer's file identifier.",
        clauses: Clauses::both("6.6.5", "6.7.4"),
        applies: Applies::Always,
        check: Check::Implemented(file_identifier_changes_with_history),
    },
    Requirement {
        id: "metadata/provenance-recorded-action-fields",
        asks: "Every action recorded in the XMP history shall state its action, its parameters \
               and its time.",
        clauses: Clauses::only_two("6.6.6"),
        applies: Applies::Always,
        check: Check::OutsideValidation(
            "the sentence is in the published subclause and no erratum has withdrawn it, which \
             is why this row is carried and cited rather than dropped. What is not carried is a \
             check: the ISO working group's resolution named beside this row puts every \
             requirement on the xmpMM:History property outside ISO 19005 validation for parts 2 \
             and 3, and that reaches all three fields rather than only the parameters one that \
             raised the item. ISO 19005-4 section 6.7.5 is a different case and stays a check — \
             it was published three years afterwards and states its two fields on its own text",
        ),
    },
    Requirement {
        id: "metadata/provenance-recorded-action-fields-four",
        asks: "Every action recorded in the XMP history shall state its action and its time — \
               part 4 demotes the parameters field part 2 requires to a recommendation.",
        clauses: Clauses::only_four("6.7.5"),
        applies: Applies::Always,
        check: Check::Implemented(provenance_recorded_action_fields_four),
    },
];

/// The two spellings the two parts print for the identification schema's namespace.
///
/// ISO 19005-2 section 6.6.4 gives it with an `http` scheme and ISO 19005-4 section 6.7.3 with an
/// `https` one; erratum #123 corrects part 4 to `http` and adds a note that an implementation may
/// accept `https` in addition. The first is the URI both parts state, and the second is accepted
/// for both on that note's permission (`doc/adr/2051`).
const IDENTIFICATION_URIS: [&str; 2] = [
    "http://www.aiim.org/pdfa/ns/id/",
    "https://www.aiim.org/pdfa/ns/id/",
];

/// ISO 19005-2 section 6.6.2.1, ISO 19005-4 section 6.7.2.1.
///
/// Both parts point at the same table of the base standard for what a metadata stream *is*, and
/// ISO 32000-2 §14.3.2's Table 347 makes `/Type` and `/Subtype` required entries of it — so a
/// dictionary short of either has not stated the thing the clause names.
fn catalog_metadata_stream(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let Ok(catalog) = document.catalog() else {
        findings.record(
            Where::file().named("Metadata"),
            "the document has no readable catalog, so it states no metadata stream",
        );
        return;
    };
    let object = document.get_key(&catalog, "Metadata");
    let Some(stream) = object.as_stream() else {
        findings.record(
            Where::file().named("Metadata"),
            if object.is_null() {
                "the catalog states no Metadata key".to_owned()
            } else {
                format!(
                    "the catalog's Metadata is a {} rather than a stream",
                    object.type_name()
                )
            },
        );
        return;
    };
    for (key, expected) in [("Type", "Metadata"), ("Subtype", "XML")] {
        let stated = document.get_key(&stream.dict, key);
        if stated
            .as_name()
            .is_none_or(|name| name.as_bytes() != expected.as_bytes())
        {
            findings.record(
                Where::file().named(key),
                format!("the catalog's metadata stream does not state /{key} /{expected}"),
            );
        }
    }
}

/// Every metadata stream the cross-reference table reaches, by declaration or by position.
///
/// A stream is a metadata stream when it states `/Type /Metadata`, which ISO 32000-2 §14.3.2
/// Table 347 makes a required entry of one, **or when a `/Metadata` entry names it**: §14.3.2
/// gives every object that may carry metadata a `/Metadata` key whose value is a metadata
/// stream, and ISO 32000-2 §7.7.3.3's page entry is "\[a] metadata stream that shall contain
/// metadata for the page".
///
/// A stream known only by where it stands has omitted the required `/Type`, which
/// `metadata/metadata-streams-state-their-type` reports; it is still a metadata stream, and every
/// packet rule reads it. Bounded by the cross-reference table for the reason `file_structure.rs`'s
/// walk is — both parts exempt an indirect object no cross-reference section names.
fn for_each_metadata_stream(exam: &Examination<'_>, mut visit: impl FnMut(ObjectId, &Stream)) {
    let population = exam.metadata_streams();
    for (id, object) in exam.objects() {
        if let Object::Stream(stream) = object
            && population.contains(id)
        {
            visit(*id, stream);
        }
    }
}

/// How deep the search for `/Metadata` entries descends into one object's own values.
///
/// A document controls how deeply its arrays and dictionaries nest, so the descent is bounded
/// (principle 3); a `/Metadata` entry deeper than this is not found, and its stream is read only
/// where it states its type.
const MAX_METADATA_DEPTH: usize = 32;

/// The metadata streams among `objects`: those stating `/Type /Metadata`, and those any
/// `/Metadata` entry of any of them names, in the order `objects` gives.
///
/// Shared by [`crate::Examination::metadata_streams`] and [`metadata_streams`], so that the
/// validator and a converter reaching for the population agree on it.
pub(crate) fn metadata_population<'o>(
    document: &Document,
    objects: impl Iterator<Item = (ObjectId, &'o Object)> + Clone,
) -> BTreeSet<ObjectId> {
    let mut named = BTreeSet::new();
    for (_, object) in objects.clone() {
        metadata_entries(document, object, 0, &mut named);
    }
    objects
        .filter_map(|(id, object)| {
            let Object::Stream(stream) = object else {
                return None;
            };
            let declared = document
                .get_key(&stream.dict, "Type")
                .as_name()
                .is_some_and(|name| name.as_bytes() == b"Metadata");
            (declared || named.contains(&id)).then_some(id)
        })
        .collect()
}

/// Every object a `/Metadata` entry inside `value` names, references not followed.
fn metadata_entries(
    document: &Document,
    value: &Object,
    depth: usize,
    out: &mut BTreeSet<ObjectId>,
) {
    if depth > MAX_METADATA_DEPTH {
        return;
    }
    let deeper = depth.saturating_add(1);
    let dict = match value {
        Object::Array(items) => {
            for item in items.iter() {
                metadata_entries(document, item, deeper, out);
            }
            return;
        }
        Object::Dictionary(dict) => dict,
        Object::Stream(stream) => &stream.dict,
        _ => return,
    };
    for (key, entry) in dict.iter() {
        if key.as_bytes() == b"Metadata"
            && let Some(id) = crate::named(document, entry)
        {
            out.insert(id);
        }
        metadata_entries(document, entry, deeper, out);
    }
}

/// ISO 19005-2 section 6.6.2.1, ISO 19005-4 section 6.7.2.1, by way of the base standard.
///
/// Both parts hold every metadata stream to what ISO 32000-2 §14.3.2 makes one, and Table 347
/// makes `/Type` a required entry whose value is `Metadata` and `/Subtype` one whose value is
/// `XML`; a stream a `/Metadata` entry names is a metadata stream by its position, so one that
/// omits either has not stated what the table requires of it (ADR 9653). The catalog's own is
/// [`catalog_metadata_stream`]'s.
fn metadata_streams_state_their_type(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let catalog_stream = document.catalog().ok().and_then(|catalog| {
        catalog
            .get("Metadata")
            .and_then(|value| crate::named(document, value))
    });
    for_each_metadata_stream(exam, |id, stream| {
        if Some(id) == catalog_stream {
            return;
        }
        for (key, value, complaint) in [
            (
                "Type",
                "Metadata",
                "a metadata stream does not state /Type /Metadata",
            ),
            (
                "Subtype",
                "XML",
                "a metadata stream does not state /Subtype /XML",
            ),
        ] {
            if document
                .get_key(&stream.dict, key)
                .as_name()
                .is_none_or(|name| name.as_bytes() != value.as_bytes())
            {
                findings.record(Where::object(id).named(key), complaint);
            }
        }
    });
}

/// ISO 19005-2 section 6.6.2.1, ISO 19005-4 section 6.7.2.1.
///
/// Part 2 asks for conformance with the XMP specification and well-formedness under XML 1.0 and
/// RDF/XML; part 4 asks for well-formedness under ISO 16684-1. What `pdf_model::xmp` can answer
/// is the well-formedness, which is the load-bearing half of both.
///
/// **Half of a half, and the preview is what makes that sayable.** ISO 16684-1 section 7.1
/// defines well-formed serialised XMP as well-formed XML *and* well-formed RDF, and this row is
/// the first of the two: `xmlparser` decides the syntax and this module's own frame stack decides
/// the tree, since a tokenizer does not notice that one element is closed by another's tag. The
/// RDF half is not here, and it is not a separate debt either — which RDF a packet may be is
/// ISO 16684-1 sections 7.4 to 7.9, held by nobody in this tree, and
/// `metadata/xmp-packets-meet-the-xmp-serialisation` is the row that says so.
///
/// **One condition the RDF half sets is read here, because it is XML's**: the RDF/XML Syntax
/// Specification takes no document that fails Namespaces in XML, whose section 5 requires every
/// prefix to be declared where it is used. A packet writing `dc:` with no `xmlns:dc` in scope
/// therefore is not well-formed XMP under either part, although `xmlparser` accepts it and
/// `pdf_model::xmp` reads it; [`Xmp::undeclared_prefixes`] names the prefixes (`doc/adr/2412`).
///
/// **A stream this reader could not get to is recorded too, and the message says which it was.**
/// A packet past `pdf_model::xmp`'s decompression bound or behind a filter that would not decode
/// has not been shown to be well-formed, and reporting the requirement as met over it would be
/// the silent-omission failure `doc/questions/Q20` exists to prevent. The finding's own sentence
/// is what tells a reader that the cause is this validator's bound rather than the document's XML.
fn xmp_packets_well_formed(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_metadata_stream(exam, |id, stream| {
        let Some(bytes) = document.decoded_stream_data(stream) else {
            findings.record(
                Where::object(id),
                "a metadata stream would not decode, so its packet could not be read",
            );
            return;
        };
        match Xmp::undeclared_prefixes(&bytes) {
            Err(error) => findings.record(
                Where::object(id),
                format!("a metadata stream's packet could not be read: {error}"),
            ),
            Ok(prefixes) => {
                for prefix in prefixes {
                    findings.record(
                        Where::object(id).named(format!("{prefix}:")),
                        "the packet uses this prefix where no namespace declaration in scope \
                         binds it, so it is not namespace-well-formed XML, which RDF/XML and \
                         therefore well-formed XMP require",
                    );
                }
            }
        }
    });
}

/// ISO 19005-2 section 6.6.2.1, ISO 19005-4 section 6.7.2.1.
///
/// ISO 16684-1 section 7.1 requires one XMP packet to be serialised as one `rdf:RDF` element,
/// which is a rule about the packet's *grammar* — so it reaches both parts, part 2 through its
/// requirement that a metadata stream conform to the XMP specification and part 4 through the
/// same subclause's first sentence, which makes the stream one as ISO 32000-2 §14.3.2 defines
/// it:
///
/// > The contents of a metadata stream shall be the metadata represented in Extensible Markup
/// > Language (XML) and the grammar of the XML representing the metadata shall be defined
/// > according to the extensible metadata platform specification (ISO 16684-1).
///
/// **A stream stating no `rdf:RDF` element at all is not reported here**, and that is a reading
/// rather than an oversight: the sentence says how a packet is serialised, so a stream carrying
/// no packet has not broken it. Whether a metadata stream must carry a packet is a different
/// sentence, and neither part states it of every stream — both state what the packets present in
/// the file shall be.
fn xmp_packets_state_one_rdf_element(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_metadata_stream(exam, |id, stream| {
        let Some(bytes) = document.decoded_stream_data(stream) else {
            return;
        };
        // A packet that will not parse is `xmp_packets_well_formed`'s finding, not this row's.
        let Ok(roots) = Xmp::rdf_elements(&bytes) else {
            return;
        };
        if roots > 1 {
            findings.record(
                Where::object(id),
                format!(
                    "a metadata stream states {roots} rdf:RDF elements, and the XMP standard \
                     serialises one packet as one"
                ),
            );
        }
    });
}

/// ISO 19005-2 section 6.6.2.1, ISO 19005-4 section 6.7.2.1.
///
/// ISO 16684-1 section 7.2 closes by confining non-white character data to the element content of
/// the leaf elements that stand for simple XMP values, and it is a rule about the packet's
/// *serialisation* — so it reaches both parts the way the one-`rdf:RDF` row beside it does: part 2
/// through its requirement that a metadata stream conform to the XMP specification, part 4 through
/// ISO 32000-2 §14.3.2, which makes the stream's grammar that standard's.
///
/// > The contents of a metadata stream shall be the metadata represented in Extensible Markup
/// > Language (XML) and the grammar of the XML representing the metadata shall be defined
/// > according to the extensible metadata platform specification (ISO 16684-1).
///
/// **The row was `Unchecked` for want of a reader rather than of a text**, and the reason said so:
/// `pdf_model::xmp` accumulated an element's character content wherever it sat and kept it only
/// where the element turned out to be a simple value, so text under a description or a container
/// left nothing behind. [`Xmp::stray_character_data`] is that reader, built by the same walk and
/// costing a conforming packet an empty vector.
///
/// # What it does not report, and why that is the right direction
///
/// An element above the packet's `rdf:RDF` and an element whose content that reader does not
/// interpret are both passed over: the first is ISO 16684-1 section 7.3's subject and the second
/// cannot be shown to be a leaf simple value either, and both clauses sit past the preview this
/// project holds. So a packet this reports on has broken the sentence; a packet it is silent
/// about has not been shown to keep it.
///
/// One finding per distinct tag rather than one per element, because a pretty-printer that puts a
/// stray run of text in every description has made one mistake and would otherwise be read as
/// forty.
fn xmp_character_data_only_in_simple_values(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_metadata_stream(exam, |id, stream| {
        let Some(bytes) = document.decoded_stream_data(stream) else {
            return;
        };
        // A packet that will not parse is `xmp_packets_well_formed`'s finding, not this row's.
        let Ok(strays) = Xmp::stray_character_data(&bytes) else {
            return;
        };
        let mut counted: BTreeMap<String, usize> = BTreeMap::new();
        for tag in strays {
            let times = counted.entry(tag).or_default();
            *times = times.saturating_add(1);
        }
        for (tag, times) in counted {
            findings.record(
                Where::object(id).named(tag.clone()),
                format!(
                    "a metadata stream's packet puts character data in {times} <{tag}> \
                     element{}, and the XMP standard allows it only in a leaf element standing \
                     for a simple value",
                    if times == 1 { "" } else { "s" }
                ),
            );
        }
    });
}

/// ISO 19005-2 section 6.6.2.1, ISO 19005-4 section 6.7.2.1.
///
/// ISO 16684-1 section 7.2 keeps out of serialised XMP every part of the RDF syntax the standard
/// does not present, and sections 7.4, 7.5, 7.8, 7.9.2.5 and 7.9.3.3 name the cases a spelling
/// shows without knowing each value's form: an RDF term outside the presented subset, an
/// `rdf:parseType` other than `Resource`, a child of `rdf:RDF` other than a description, an
/// `rdf:about` below the top level, and `xml:lang` on a description, a container or `rdf:value`.
/// It reaches both parts the way the one-`rdf:RDF` row does: part 2 through *conform*, part 4
/// through ISO 32000-2 §14.3.2's grammar. The text is Adobe's Part 1, read as ISO 16684-1's and
/// paraphrased (ADR 7110); [`Xmp::rdf_serialisation`] is the walk, and its module comment says
/// what it passes over.
fn xmp_packets_use_only_the_rdf_xmp_presents(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_metadata_stream(exam, |id, stream| {
        let Some(bytes) = document.decoded_stream_data(stream) else {
            return;
        };
        // A packet that will not parse is `xmp_packets_well_formed`'s finding, not this row's.
        let Ok(read) = Xmp::rdf_serialisation(&bytes) else {
            return;
        };
        for departure in read.departures {
            let (named, what) = match departure {
                RdfDeparture::UnpresentedTerm(term) => {
                    let said = format!(
                        "uses {term}, a term of the RDF syntax the XMP standard does not present"
                    );
                    (term, said)
                }
                RdfDeparture::ParseType(value) => (
                    "rdf:parseType".to_owned(),
                    format!(
                        "states rdf:parseType=\"{value}\", where the XMP standard presents only \
                         Resource"
                    ),
                ),
                RdfDeparture::TopLevelElement(tag) => {
                    let said = format!(
                        "puts <{tag}> directly in rdf:RDF, which the XMP standard gives only \
                         rdf:Description elements"
                    );
                    (tag, said)
                }
                RdfDeparture::NestedAbout => (
                    "rdf:about".to_owned(),
                    "states rdf:about below the top level, where the XMP standard forbids it"
                        .to_owned(),
                ),
                RdfDeparture::LanguageOn(tag) => {
                    let said =
                        format!("puts xml:lang on <{tag}>, which the XMP standard keeps it off");
                    (tag, said)
                }
            };
            findings.record(
                Where::object(id).named(named),
                format!("a metadata stream's packet {what}"),
            );
        }
    });
}

/// ISO 19005-2 section 6.6.2.1.
///
/// ISO 16684-1 section 6.1 has every property of one packet describe one resource, and section
/// 7.4 is the spelling of that resource: each top-level `rdf:Description` states it as
/// `rdf:about`, the same URI in all of them or empty in all of them. A packet whose top-level
/// descriptions name two different non-empty subjects therefore describes two resources. Part 2's
/// alone, for the reason [`xmp_packets_meet_the_xmp_data_model`] gives: section 6.1 is the data
/// model, which part 2's *conform* binds and part 4's *well-formed* does not.
///
/// A description with no `rdf:about`, or an empty one beside a non-empty one, names no second
/// subject — section 7.4 recommends a reader take a missing value as empty and accept the mix
/// while every non-empty value agrees — so neither is reported here (ADR 7110).
fn xmp_packets_describe_one_resource(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_metadata_stream(exam, |id, stream| {
        let Some(bytes) = document.decoded_stream_data(stream) else {
            return;
        };
        // A packet that will not parse is `xmp_packets_well_formed`'s finding, not this row's.
        let Ok(read) = Xmp::rdf_serialisation(&bytes) else {
            return;
        };
        if read.subjects.len() > 1 {
            findings.record(
                Where::object(id),
                format!(
                    "a metadata stream's packet describes {} resources — its top-level \
                     descriptions state rdf:about {} — where the XMP standard has one packet \
                     describe one",
                    read.subjects.len(),
                    read.subjects.join(", ")
                ),
            );
        }
    });
}

/// ISO 19005-2 section 6.6.2.1.
///
/// # Why this row is part 2's alone
///
/// The two parts do not ask the same thing of a packet, and the difference is in the sentences
/// rather than in their spirit. Part 2 states two obligations: that every metadata stream
/// conform to the XMP specification, and that the content of every packet be well-formed under
/// XML 1.0 and the RDF/XML syntax specification. Part 4 states one, that the content of every
/// packet be well-formed as XMP defines well-formedness — and ISO 16684-1 defines it in section
/// 7.1, by requiring serialised XMP to be well-formed XML and well-formed RDF. So part 4's
/// sentence is part 2's second sentence with the reference indirected through the standard that
/// names the two W3C specifications, and part 2's *first* sentence, the one asking for
/// conformance rather than well-formedness, has no counterpart in part 4.
///
/// This row is that first sentence: ISO 16684-1's clause 6 is the abstract data model, not the
/// grammar, so it binds a packet that has to *conform* and not one that only has to be
/// well-formed. The reading is a reading and decays like any other — an erratum or a
/// clarification saying part 4 meant the whole standard would move this row to both parts and
/// change nothing else, because the predicate is already written for either.
///
/// # What of clause 6 a parsed packet shows
///
/// Section 6.1 makes a property name unique within its packet, section 6.2 requires every name
/// to be an expanded name whose namespace URI is not empty and keeps properties and structure
/// fields out of the RDF and XML namespaces save for `rdf:type`, section 6.3.3 makes a field
/// name unique within its structure, and section 6.3.4 requires an array's items to share a
/// data type. The last is checked as a shared *form* — text, structure or one of the three
/// arrays — which is coarser than a type and therefore reports only what any reading of the
/// sentence reports.
///
/// Two of clause 6's requirements are not here and each has a row of its own saying so: section
/// 6.1's single-resource rule, which needs the `rdf:about` this reader drops, and section 6.4's
/// qualifier names, which it drops for all but `xml:lang`.
///
/// **A value stated with qualifiers is judged as the value it qualifies** ([`unqualified`]): the
/// reader keeps section 7.8's general qualifier form as a structure whose fields are `rdf:value`
/// and the qualifiers, and `rdf:value` there is the serialisation's carrier of the value, not a
/// field borrowing the RDF namespace. The qualifiers beside it are held to the name rules a field
/// is held to, which section 6.2 states for qualifiers as well.
fn xmp_packets_meet_the_xmp_data_model(exam: &Examination<'_>, findings: &mut Findings) {
    for_each_packet(exam, |id, properties| {
        report_repeated_names(id, properties, "the packet", findings);
        for property in properties {
            judge_against_the_data_model(id, property, findings);
        }
    });
}

/// Reports every name two of these properties or fields share.
fn report_repeated_names(
    id: ObjectId,
    properties: &[XmpProperty],
    within: &str,
    findings: &mut Findings,
) {
    let mut seen: BTreeSet<(&str, &str)> = BTreeSet::new();
    for property in properties {
        let name = (
            property.name.namespace.as_str(),
            property.name.local.as_str(),
        );
        if !seen.insert(name) {
            findings.record(
                Where::object(id).named(spelled(property)),
                format!(
                    "{within} states this name twice, and the XMP data model requires it to be \
                     unique there"
                ),
            );
        }
    }
}

/// One property or one structure field, and everything its value contains.
fn judge_against_the_data_model(id: ObjectId, property: &XmpProperty, findings: &mut Findings) {
    let name = spelled(property);
    let place = || Where::object(id).named(name.clone());
    if property.name.namespace.is_empty() {
        findings.record(
            place(),
            "the name states no namespace, and the XMP data model requires every name to carry \
             one",
        );
    } else if property.name.namespace == XML
        || (property.name.namespace == RDF && property.name.local != "type")
    {
        findings.record(
            place(),
            "the name is in the RDF or the XML namespace, which the XMP data model keeps for \
             itself save for rdf:type",
        );
    }
    judge_value_against_the_data_model(id, &name, &property.value, findings);
}

/// A value, its items and its fields, held to the shape rules of the data model.
fn judge_value_against_the_data_model(
    id: ObjectId,
    name: &str,
    value: &Detail,
    findings: &mut Findings,
) {
    match value {
        Detail::Text(_) => {}
        Detail::Structure(fields) if value.field(RDF, "value").is_some() => {
            report_repeated_names(id, fields, "a qualified value", findings);
            for qualifier in fields.iter().filter(|field| !is_rdf_value(field)) {
                judge_against_the_data_model(id, qualifier, findings);
            }
            judge_value_against_the_data_model(id, name, unqualified(value), findings);
        }
        Detail::Structure(fields) => {
            report_repeated_names(id, fields, "a structure", findings);
            for field in fields {
                judge_against_the_data_model(id, field, findings);
            }
        }
        Detail::Alt(items) => {
            let forms: Vec<&Detail> = items.iter().map(|(_, item)| item).collect();
            report_mixed_array(id, name, &forms, findings);
            for item in forms {
                judge_value_against_the_data_model(id, name, item, findings);
            }
        }
        Detail::Seq(items) | Detail::Bag(items) => {
            let forms: Vec<&Detail> = items.iter().collect();
            report_mixed_array(id, name, &forms, findings);
            for item in forms {
                judge_value_against_the_data_model(id, name, item, findings);
            }
        }
    }
}

/// Reports an array whose items are not all the same form.
///
/// Reported once for the array rather than once for each item that differs from the first: the
/// requirement is a property of the array, and an eight-item array with one odd item would
/// otherwise read as seven failures or as one, depending on which item came first.
fn report_mixed_array(id: ObjectId, name: &str, items: &[&Detail], findings: &mut Findings) {
    let Some(first) = items.first() else {
        return;
    };
    let form = shaped(first);
    if let Some(other) = items.iter().find(|item| shaped(item) != form) {
        findings.record(
            Where::object(id).named(name.to_owned()),
            format!(
                "an array holds {form} beside {}, and the XMP data model gives every item of \
                 an array the same type",
                shaped(other)
            ),
        );
    }
}

/// The value a value stated with qualifiers carries, and any other value as it is.
///
/// ISO 16684-1 section 6.4 lets a qualifier annotate any value without changing that value's form.
/// Section 7.8 serialises such a value, where the qualifiers are not `xml:lang` alone, as a
/// structure-like description whose `rdf:value` holds the value and whose other children are the
/// qualifiers (paraphrased: the text is Adobe's XMP Specification Part 1, cited by section, ADR
/// 7110). `pdf_model::xmp` reads that spelling as a structure with an `rdf:value` field, so this is
/// where the value's own form is recovered — a qualified simple value is a simple value, and an
/// array of qualified texts is an array of texts (ADR 8581). A converter describing a property
/// reads its value through this too, so that the type it writes is the one the rows judge by (ADR
/// 8806).
#[must_use]
pub fn unqualified(value: &Detail) -> &Detail {
    value.field(RDF, "value").map_or(value, |held| &held.value)
}

/// Whether a field is section 7.8's `rdf:value`, the carrier of a qualified value.
fn is_rdf_value(field: &XmpProperty) -> bool {
    field.name.namespace == RDF && field.name.local == "value"
}

/// How much of a metadata stream is scanned for the packet header.
///
/// The header is the first processing instruction of the packet and every producer writes it
/// within a line or two; this bounds the copy [`packet_header`] makes rather than expressing a
/// reading of any clause.
const HEADER_SCAN: usize = 4096;

/// The XMP packet header a stream opens with, as ASCII, or `None` where it states none.
///
/// **The NUL bytes are dropped rather than the text decoded**, and that is the whole trick: ISO
/// 16684-1 lets a packet be UTF-8, UTF-16 or UTF-32, and an ASCII header in any of the three is
/// the same bytes once the padding NULs are gone. `pdf_model::xmp` decodes all three but hands
/// back resolved properties rather than the header, so this scan is what can see the processing
/// instruction at all.
///
/// A packet that states no header has no attributes to state, which is why `None` is not a
/// failure at the call site.
fn packet_header(data: &[u8]) -> Option<Vec<u8>> {
    let head: Vec<u8> = data
        .iter()
        .copied()
        .take(HEADER_SCAN)
        .filter(|byte| *byte != 0)
        .collect();
    let start = find(&head, b"<?xpacket")?;
    let rest = head.get(start..)?;
    let end = find(rest, b"?>")?;
    rest.get(..end).map(<[u8]>::to_vec)
}

/// The offset of `needle` in `haystack`.
fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// Whether a header states an attribute of this name.
///
/// The name has to be preceded by white space and followed by an equals sign, so that a value
/// which happens to contain the word does not read as the attribute itself.
fn states_attribute(header: &[u8], name: &[u8]) -> bool {
    header.windows(name.len()).enumerate().any(|(at, window)| {
        window == name
            && at > 0
            && header
                .get(at.saturating_sub(1))
                .is_some_and(u8::is_ascii_whitespace)
            && header
                .get(at.saturating_add(name.len())..)
                .unwrap_or_default()
                .iter()
                .copied()
                .find(|byte| !byte.is_ascii_whitespace())
                == Some(b'=')
    })
}

/// The objects `metadata/xmp-packets-meet-the-xmp-serialisation` would judge and does not: every
/// metadata stream the file states, the same population the checked XMP rows beside it read.
/// Read by [`crate::unjudged::unjudged`] (ADR 5637).
pub(crate) fn packets_not_judged(exam: &Examination<'_>, findings: &mut Findings) {
    for_each_metadata_stream(exam, |id, _| {
        findings.record(
            Where::object(id),
            "an XMP packet, held to the XMP serialisation only as far as the held sections state it",
        );
    });
}

/// ISO 19005-2 section 6.6.2.1, ISO 19005-4 section 6.7.2.1.
fn xmp_packet_header_attributes(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_metadata_stream(exam, |id, stream| {
        let Some(bytes) = document.decoded_stream_data(stream) else {
            return;
        };
        let Some(header) = packet_header(&bytes) else {
            return;
        };
        for name in [&b"bytes"[..], b"encoding"] {
            if states_attribute(&header, name) {
                findings.record(
                    Where::object(id).named(String::from_utf8_lossy(name).into_owned()),
                    "an XMP packet header states an attribute the XMP standard deprecates",
                );
            }
        }
    });
}

/// ISO 19005-4 section 6.7.2.1, by way of ISO 32000-2 §14.3.2 as the working group's Issue #296
/// corrects it: all XMP metadata in PDF is encoded as UTF-8 (paraphrased, because the erratum's
/// sentence is not in `doc/md/`; ADR 1004 holds its words).
///
/// **Part 4's alone.** ISO 16684-1 section 7.1 names UTF-8, UTF-16 and UTF-32, and leaves the
/// choice between them to the standard that embeds the packet. Part 4 holds every metadata stream
/// to what ISO 32000-2 §14.3.2 makes one, the construction [`metadata_streams_state_their_type`]
/// reads too, and under ADR 3581 the corrected sentence is that standard. Parts 2 and 3 embed the
/// packet in ISO 32000-1:2008, whose 14.3.2 states no encoding, and the erratum corrects ISO
/// 32000-2 alone (ADRs 6326 and 6373).
///
/// **The bytes are asked, not the reader's decoding.** UTF-8 never writes a byte `FEh` or `FFh`,
/// so a UTF-16 or UTF-32 byte-order mark is never UTF-8, and UTF-8's own mark is the UTF-8
/// spelling of U+FEFF: whether the bytes are UTF-8 is the one question, and it answers every
/// case. The message names the encoding a mark states, because that is what a reader of the
/// report can act on. A UTF-16 packet with no mark whose characters are all ASCII is valid UTF-8
/// with a NUL beside each character, which XML admits nowhere, so it is
/// [`xmp_packets_well_formed`]'s finding rather than this row's.
///
/// A stream that would not decode is [`xmp_packets_well_formed`]'s finding too, as it is every
/// packet row's beside this one: no bytes were read to be in any encoding.
fn xmp_packets_encoded_as_utf_8(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_metadata_stream(exam, |id, stream| {
        let Some(bytes) = document.decoded_stream_data(stream) else {
            return;
        };
        if std::str::from_utf8(&bytes).is_ok() {
            return;
        }
        let stated = match &bytes[..] {
            [0xFF, 0xFE, 0x00, 0x00, ..] | [0x00, 0x00, 0xFE, 0xFF, ..] => {
                "is UTF-32 by its byte-order mark"
            }
            [0xFF, 0xFE, ..] | [0xFE, 0xFF, ..] => "is UTF-16 by its byte-order mark",
            _ => "is not UTF-8, and no byte-order mark names another encoding",
        };
        findings.record(
            Where::object(id),
            format!(
                "a metadata stream's packet {stated}, and ISO 32000-2 §14.3.2 as the working \
                 group's Issue #296 corrects it asks for all XMP metadata in PDF in UTF-8"
            ),
        );
    });
}

/// The catalog's XMP packet, where the file states one this tree can read.
fn document_packet(document: &Document) -> Option<Xmp> {
    Xmp::document(document)?.ok()
}

/// One property of the identification schema, under either spelling of its namespace URI.
fn identification<'a>(packet: &'a Xmp, local: &str) -> Option<&'a Value> {
    packet
        .properties()
        .iter()
        .find(|(name, _)| {
            name.local == local && IDENTIFICATION_URIS.contains(&name.namespace.as_str())
        })
        .map(|(_, value)| value)
}

/// A simple property's text, which is the only shape the identification schema's four properties
/// take: its table gives each of them a scalar value type, so an array or a structure there is a
/// producer stating something other than the schema.
fn as_text(value: &Value) -> Option<&str> {
    match value {
        Value::Text(text) => Some(text.as_str()),
        _ => None,
    }
}

/// A value cut down to something a finding can print.
///
/// `pdf_model::xmp` admits a property value of up to a megabyte, and a report is prose for a
/// person; the cut is on a character boundary so that the message stays text.
pub(super) fn short(text: &str) -> String {
    const LIMIT: usize = 48;
    let trimmed = text.trim();
    match trimmed.char_indices().nth(LIMIT) {
        Some((at, _)) => format!("{}…", trimmed.get(..at).unwrap_or_default()),
        None => trimmed.to_owned(),
    }
}

/// What the identification schema says about one property, in the three shapes a check cares
/// about.
enum Stated<'a> {
    /// The property is absent, and so is the packet or the schema it would be in.
    Absent,
    /// The property is present but is not the simple value its table gives it.
    NotSimple,
    /// The property states this text.
    Text(&'a str),
}

/// Reads one identification property out of the document's own packet.
fn stated<'a>(packet: Option<&'a Xmp>, local: &str) -> Stated<'a> {
    let Some(packet) = packet else {
        return Stated::Absent;
    };
    match identification(packet, local) {
        None => Stated::Absent,
        Some(value) => match as_text(value) {
            Some(text) => Stated::Text(text),
            None => Stated::NotSimple,
        },
    }
}

/// The shared body of the two part-number rows: a claim to a numbered part of ISO 19005.
fn identification_part(document: &Document, findings: &mut Findings, part: &str) {
    let packet = document_packet(document);
    let place = || Where::file().named("pdfaid:part");
    match stated(packet.as_ref(), "part") {
        Stated::Text(text) if text.trim() == part => {}
        Stated::Text(text) => findings.record(
            place(),
            format!(
                "the file claims part {} rather than part {part}",
                short(text)
            ),
        ),
        Stated::NotSimple => findings.record(
            place(),
            "the identification schema's part number is not a simple value",
        ),
        Stated::Absent => findings.record(
            place(),
            "the file states no PDF/A identification part number",
        ),
    }
}

/// The prefix ISO 19005-2 section 6.6.4 and ISO 19005-4 section 6.7.3 each identify as required for
/// the identification schema.
const IDENTIFICATION_PREFIX: &str = "pdfaid";

/// ISO 19005-2 section 6.6.4, ISO 19005-4 section 6.7.3.
///
/// **A prefix is usually meaningless and here it is not**, which is the whole of this row. Both
/// parts say in their namespaces-and-prefixes subclause (section 6.6.2.2, section 6.7.2.2) that no
/// significance attaches to a prefix *except where a specific prefix is identified as required*,
/// and both then identify one for this schema in as many words. So a packet that binds the
/// identification namespace to any other prefix has broken a sentence the standard went out of its
/// way to make binding.
///
/// The population is every property in the identification namespace, under either spelling of its
/// URI: [`IDENTIFICATION_URIS`] takes the `http` scheme part 2 prints and the `https` scheme part 4
/// does, and a producer writing either has named the schema its part defines.
///
/// **Part 4's own Table 2 breaks this rule**, spelling the conformance property `pdfa:conformance`
/// in a schema whose required prefix the same table gives as `pdfaid`. Erratum #123 settles it as
/// an error the working group agreed requires fixing, so the corrected table is what this row
/// judges and a file copying the printed one is reported.
fn identification_schema_prefix(exam: &Examination<'_>, findings: &mut Findings) {
    let Some(properties) = catalog_detail(exam.document) else {
        return;
    };
    for property in properties {
        if !IDENTIFICATION_URIS.contains(&property.name.namespace.as_str())
            || property.prefix == IDENTIFICATION_PREFIX
        {
            continue;
        }
        findings.record(
            Where::file().named(format!("{}:{}", property.prefix, property.name.local)),
            format!(
                "an identification schema property is spelled with the prefix {} where the \
                 subclause requires {IDENTIFICATION_PREFIX}",
                short(&property.prefix)
            ),
        );
    }
}

/// The part of ISO 19005 a document's own identification schema names, whichever it is, as the
/// trimmed text of `pdfaid:part`; `None` where the schema names none.
///
/// The question [`declared_target`] leaves open where it answers `None`: a file naming part 1 or
/// part 3 has made a claim this crate cannot judge against its own requirements, yet which part it
/// names still decides whether ISO 19005-2 section 6.8 or ISO 19005-4 section 6.9 admits it at all,
/// and a file naming none has made no claim (`doc/adr/2278`).
pub(super) fn declared_part(document: &Document) -> Option<String> {
    let packet = document_packet(document)?;
    let part = as_text(identification(&packet, "part")?)?.trim();
    (!part.is_empty()).then(|| part.to_owned())
}

/// The target a document's own identification schema claims, where it claims one this crate owns.
///
/// Both parts require a conforming file to say which part it conforms to — ISO 19005-2 section
/// 6.6.4, ISO 19005-4 section 6.7.3 — and to say the level or the flavour beside it, so a file's
/// own packet names one of this crate's six targets. That is what lets `document_level.rs` hold an
/// *embedded* file to ISO 19005 without guessing which part to hold it to.
///
/// `None` is every case where the file does not name one this crate can judge: no packet, no part
/// number, or a part that is not 2 or 4 (`doc/questions/A17`: part 1 never, part 3 not bought).
///
/// Where the part is named and the conformance property is not, the *weakest* reading of it is
/// taken — Level B for part 2, the plain profile for part 4 — because those are what each part says
/// an unqualified claim means: section 6.6.4 gives A, B and U and section 6.7.3 reserves E and F
/// for the two annexes, so a part 4 file stating nothing is claiming the plain profile exactly.
pub(super) fn declared_target(document: &Document) -> Option<Target> {
    let packet = document_packet(document)?;
    let part = as_text(identification(&packet, "part")?)?.trim();
    let conformance = identification(&packet, "conformance")
        .and_then(as_text)
        .map(str::trim);
    match part {
        "2" => Some(Target::Two(match conformance {
            Some("A") => Level::A,
            Some("U") => Level::U,
            _ => Level::B,
        })),
        "4" => Some(Target::Four(match conformance {
            Some("E") => Flavour::E,
            Some("F") => Flavour::F,
            _ => Flavour::Plain,
        })),
        _ => None,
    }
}

/// ISO 19005-2 section 6.6.4.
fn identification_part_two(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    identification_part(document, findings, "2");
}

/// ISO 19005-4 section 6.7.3.
fn identification_part_four(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    identification_part(document, findings, "4");
}

/// ISO 19005-2 section 6.6.4.
///
/// The clause gives each level its own letter — a Level A file states A, a Level B file B, a
/// Level U file U — and clauses 5.3 and 5.4 exempt Levels B and U from sections 6.2.11.7 and 6.7
/// only, so the letter binds at every level. The level a file is held to is the target's, which
/// every predicate is given; a letter below it is a claim to less than the target (ADR 3979).
///
/// A letter *above* the target — A or U at 2b, A at 2u — passes. Clause 5.2 has a Level A file
/// meet every requirement of the part, and clauses 5.3 and 5.4 make Levels B and U the same
/// requirements less exemptions, so a file that states a higher level and is judged at a lower one
/// claims more than it is asked for, not something else. The owner chose that reading over the
/// literal one-letter-per-level reading in `doc/questions/A1248` (ADR 4024).
fn identification_conformance_level(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let packet = document_packet(document);
    let place = || Where::file().named("pdfaid:conformance");
    match stated(packet.as_ref(), "conformance") {
        Stated::Text(text) => {
            let claimed = match text.trim() {
                "A" => Level::A,
                "B" => Level::B,
                "U" => Level::U,
                _ => {
                    findings.record(
                        place(),
                        format!(
                            "the file claims a conformance level of {} rather than A, B or U",
                            short(text)
                        ),
                    );
                    return;
                }
            };
            if let Target::Two(held) = exam.target
                && claimed < held
            {
                findings.record(
                    place(),
                    format!(
                        "the file claims Level {} and is held to Level {}, which section 6.6.4 \
                         has a file state as {}",
                        text.trim(),
                        level_letter(held),
                        level_letter(held)
                    ),
                );
            }
        }
        Stated::NotSimple => findings.record(
            place(),
            "the identification schema's conformance level is not a simple value",
        ),
        Stated::Absent => findings.record(place(), "the file states no PDF/A conformance level"),
    }
}

/// The letter ISO 19005-2 section 6.6.4 has a file of this level state.
const fn level_letter(level: Level) -> &'static str {
    match level {
        Level::A => "A",
        Level::B => "B",
        Level::U => "U",
    }
}

/// ISO 19005-2 section 6.6.4, for Level A, whose letter is the one no other target asks for.
fn identification_declares_level_a(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let packet = document_packet(document);
    if !matches!(stated(packet.as_ref(), "conformance"), Stated::Text(text) if text.trim() == "A") {
        findings.record(
            Where::file().named("pdfaid:conformance"),
            "the file does not claim Level A conformance",
        );
    }
}

/// The publication year of the only revision of ISO 19005-4 there is.
///
/// Section 6.7.3 asks for "the four digit year of that revision" and Table 2 for the year of
/// publication or revision, neither of which names a number on its own — the number comes from the
/// part's own date, ISO 19005-4:2020. Erratum #253 is what makes it exact rather than inferred: the
/// working group reworded the requirement to the four-digit publication year of that specific
/// revision and reconfirmed that it is 2020 for the current one. A later dated revision moves this
/// constant, which is why it is a constant.
const REVISION_YEAR: &str = "2020";

/// ISO 19005-4 section 6.7.3, as erratum #253 rewords it.
fn identification_revision_year(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let packet = document_packet(document);
    let place = || Where::file().named("pdfaid:rev");
    match stated(packet.as_ref(), "rev") {
        Stated::Text(text) if text.trim() == REVISION_YEAR => {}
        Stated::Text(text) => findings.record(
            place(),
            format!(
                "the revision {} is not {REVISION_YEAR}, the publication year of the only \
                 revision of this part",
                short(text)
            ),
        ),
        Stated::NotSimple => findings.record(
            place(),
            "the identification schema's revision is not a simple value",
        ),
        Stated::Absent => findings.record(place(), "the file states no PDF/A revision year"),
    }
}

/// ISO 19005-4 section 6.7.3, for a file held to the plain profile.
///
/// The clause reserves the conformance property for the two annexes, so a file that states one is
/// claiming to be PDF/A-4e or PDF/A-4f rather than the plain profile this target holds it to.
fn identification_states_no_flavour(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let packet = document_packet(document);
    let place = || Where::file().named("conformance");
    match stated(packet.as_ref(), "conformance") {
        Stated::Absent => {}
        Stated::Text(text) => findings.record(
            place(),
            format!(
                "the file claims a conformance property of {}, which is reserved for PDF/A-4e and \
                 PDF/A-4f",
                short(text)
            ),
        ),
        Stated::NotSimple => findings.record(
            place(),
            "the file states a conformance property, which is reserved for PDF/A-4e and PDF/A-4f",
        ),
    }
}

/// The shared body of the two flavour rows: Annex A's F and Annex B's E, both stated through
/// ISO 19005-4 section 6.7.3.
fn identification_flavour(document: &Document, findings: &mut Findings, flavour: &str) {
    let packet = document_packet(document);
    let place = || Where::file().named("conformance");
    match stated(packet.as_ref(), "conformance") {
        Stated::Text(text) if text.trim() == flavour => {}
        Stated::Text(text) => findings.record(
            place(),
            format!(
                "the file claims a conformance property of {} rather than {flavour}",
                short(text)
            ),
        ),
        Stated::NotSimple => findings.record(
            place(),
            "the identification schema's conformance property is not a simple value",
        ),
        Stated::Absent => findings.record(
            place(),
            format!("the file states no conformance property, so it does not claim {flavour}"),
        ),
    }
}

/// ISO 19005-4 section 6.7.3, which its section B.5 requires a PDF/A-4e file to satisfy.
fn identification_declares_flavour_e(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    identification_flavour(document, findings, "E");
}

/// ISO 19005-4 section 6.7.3, which Annex A section A.3 requires a PDF/A-4f file to satisfy.
fn identification_declares_flavour_f(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    identification_flavour(document, findings, "F");
}

/// ISO 19005-2 section 6.6.2.3.3's five namespaces: the container schema and its four value types.
const EXTENSION_URI: &str = "http://www.aiim.org/pdfa/ns/extension/";
/// The container schema's required prefix, ISO 19005-2 section 6.6.2.3.3's sentence above Table 2.
const EXTENSION_PREFIX: &str = "pdfaExtension";
/// The Schema value type's field namespace, ISO 19005-2 section 6.6.2.3.3 Table 3.
const SCHEMA_URI: &str = "http://www.aiim.org/pdfa/ns/schema#";
/// The Property value type's field namespace, Table 4.
const PROPERTY_URI: &str = "http://www.aiim.org/pdfa/ns/property#";
/// The `ValueType` value type’s field namespace, Table 5.
const TYPE_URI: &str = "http://www.aiim.org/pdfa/ns/type#";
/// The Field value type's field namespace, Table 6.
const FIELD_URI: &str = "http://www.aiim.org/pdfa/ns/field#";

/// The shape a value takes, in the five forms [`Detail`] distinguishes.
///
/// The XMP Specification's value types collapse onto these: `bag Text` and `bag ProperName`
/// differ in what an item means and not in what a reader can see, so both are
/// [`Shape::Unordered`], and what separates them is [`Lexical`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// A simple property: one string.
    Simple,
    /// A language alternative — an `rdf:Alt` whose every item states an `xml:lang`.
    Language,
    /// An `rdf:Alt` of something other than text, where no item is required to name a language.
    Alternative,
    /// `rdf:Seq`.
    Ordered,
    /// `rdf:Bag`.
    Unordered,
    /// A structure.
    Structure,
}

impl Shape {
    /// Whether a stated value has this shape.
    ///
    /// A language alternative and an alternative array are the same `rdf:Alt` to a reader; what
    /// separates them is the requirement on the items, which [`judge_against_schema`] checks.
    fn accepts(self, stated: &Detail) -> bool {
        matches!(
            (self, unqualified(stated)),
            (Self::Simple, Detail::Text(_))
                | (Self::Language | Self::Alternative, Detail::Alt(_))
                | (Self::Ordered, Detail::Seq(_))
                | (Self::Unordered, Detail::Bag(_))
                | (Self::Structure, Detail::Structure(_))
        )
    }

    /// What to call this shape in a finding.
    const fn describe(self) -> &'static str {
        match self {
            Self::Simple => "a simple value",
            Self::Language => "a language alternative",
            Self::Alternative => "an alternative array",
            Self::Ordered => "an ordered array",
            Self::Unordered => "an unordered array",
            Self::Structure => "a structure",
        }
    }
}

/// The scalar value type the XMP Specification gives a property, and the form a validator holds
/// it to.
///
/// Only the six types it defines by their spelling are here. `Text`, `URI`, `AgentName`,
/// `ProperName`, `MIMEType` and the rest are Unicode strings with no form to check, and a
/// vocabulary — the specification's `Choice` — is a string too, so a value drawn from one is
/// held to the type its members have and not to the list, which this reader does not carry.
///
/// # `TechNote 0010` A020, which decides how much of a type is a validator's business
///
/// The working group resolved that parts 1 to 3 are read as if an XMP value were validated on its
/// type alone, with any further meaning inferred from a property's name or description
/// disregarded, and it listed the rule for each basic type. Two of those bear on this enum:
///
/// - **`Rational` admits any string.** It is listed beside `Text`, `URI` and the rest rather than
///   beside `Integer` and `Real`, so a validator may not hold `exif:XResolution` to a quotient —
///   [`Lexical::refused`] returns no complaint for it, and the variant stays because the table's business
///   is to record what the schema defines.
/// - **`Date` is ISO 8601**, and [`crate::iso_8601`] is that standard's grammar for a date and
///   a date with a time of day, read from the working draft this project holds (ISO/WD 8601-1,
///   `doc/questions/A53`), so a date in any of the standard's forms — the basic `20260910`, a
///   local time with no zone, a difference from UTC in hours alone — is admitted rather than
///   held to the XMP Specification's six profiles of ISO 8601, which A020's own rule does not
///   ask for. The six profiles remain what a packet is *written* in (ADR 1013).
///
/// `MimeType` is A020's third named form, RFC 2046, and no property is judged against it: `Any`
/// is what `dc:format` and its like carry, which under-reports rather than misreports.
/// `GPSCoordinate` is the type A020's list does not mention at all, and [`Lexical::Coordinate`]
/// keeps the specification's form for it — a resolution that says nothing about a type withdraws
/// nothing, which `doc/questions/A53` confirms is the reading to keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lexical {
    /// A string, with nothing to check.
    Any,
    /// `True` or `False`, spelled exactly so.
    Boolean,
    /// A decimal integer with an optional sign.
    Integer,
    /// A decimal number with an optional sign and at most one point.
    Real,
    /// The specification's `Rational`, written as a quotient — and admitting any string, because
    /// `TechNote 0010` A020 puts it among the types a validator judges as text.
    Rational,
    /// A date, or a date and time of day, in a form ISO 8601 defines — [`crate::iso_8601`].
    Date,
    /// `DDD,MM,SSk` or `DDD,MM.mmk`, where `k` names a direction.
    Coordinate,
}

impl Lexical {
    /// Why a value is not written in this form, as a phrase a finding prints after the value;
    /// nothing where it is.
    ///
    /// A value that states nothing at all is accepted whatever the type: an empty element says
    /// the property is present and says no value, which is a different complaint from a value in
    /// the wrong form and is not this row's.
    ///
    /// The phrase is empty for every type but a date, whose finding names the form the value
    /// missed — a month of thirteen, a space, basic and extended format mixed — because "an ISO
    /// 8601 date" names a standard with a hundred forms and a reader of a verdict should not have
    /// to open it to see which one the value is not.
    fn refused(self, text: &str) -> Option<String> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        let accepted = match self {
            // `Rational` sits here rather than beside `Integer` and `Real` because `TechNote
            // 0010` A020 lists it among the types validated as any string: the quotient this
            // crate used to require is a rule the working group withdrew.
            Self::Any | Self::Rational => true,
            Self::Boolean => matches!(text, "True" | "False"),
            Self::Integer => integer(text),
            Self::Real => real(text),
            Self::Date => {
                return iso_8601::read(text)
                    .err()
                    .map(|refusal| format!(", {refusal}"));
            }
            Self::Coordinate => coordinate(text),
        };
        (!accepted).then(String::new)
    }

    /// Whether a value is written in this form.
    #[cfg(test)]
    fn accepts(self, text: &str) -> bool {
        self.refused(text).is_none()
    }

    /// What to call this form in a finding.
    const fn describe(self) -> &'static str {
        match self {
            Self::Any => "text",
            Self::Boolean => "True or False",
            Self::Integer => "an integer",
            Self::Real => "a real number",
            // Unreachable while A020 stands, because nothing fails a `Rational`; kept so that the
            // match stays a total description of the enum rather than a partial one.
            Self::Rational => "a rational",
            Self::Date => "an ISO 8601 date",
            Self::Coordinate => "a GPS coordinate",
        }
    }
}

/// A decimal integer with an optional sign, which is the specification's `Integer`.
fn integer(text: &str) -> bool {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
}

/// A decimal number with an optional sign and at most one point, the specification's `Real`.
fn real(text: &str) -> bool {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    let (whole, fraction) = match digits.split_once('.') {
        Some((whole, fraction)) => (whole, fraction),
        None => (digits, ""),
    };
    let decimal = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    !(whole.is_empty() && fraction.is_empty()) && decimal(whole) && decimal(fraction)
}

/// `DDD,MM,SSk` or `DDD,MM.mmk`, the specification's `GPSCoordinate`.
fn coordinate(text: &str) -> bool {
    let Some(figures) = text.strip_suffix(['N', 'S', 'E', 'W']) else {
        return false;
    };
    let Some((degrees, rest)) = figures.split_once(',') else {
        return false;
    };
    let unsigned = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    if !unsigned(degrees) {
        return false;
    }
    match rest.split_once([',', '.']) {
        Some((minutes, seconds)) => unsigned(minutes) && unsigned(seconds),
        None => unsigned(rest),
    }
}

/// One schema the XMP Specification predefines, and the properties it gives a value type.
struct Schema {
    /// The namespace URI, which is the schema's name.
    uri: &'static str,
    /// What to call it in a finding.
    name: &'static str,
    /// The prefix the specification prefers for it, for a finding that has to spell a property.
    prefix: &'static str,
    /// The properties, sorted by local name, each with the shape and lexical form of its value.
    properties: &'static [(&'static str, Shape, Lexical)],
}

impl Schema {
    /// What this schema says about one property, where it defines it.
    fn property(&self, local: &str) -> Option<(Shape, Lexical)> {
        self.properties
            .iter()
            .find(|(name, _, _)| *name == local)
            .map(|&(_, shape, lexical)| (shape, lexical))
    }
}

/// The schemas the XMP Specification predefines, with the value type it gives each property.
///
/// # Where this comes from, and why it is here at all
///
/// ISO 19005-2 section 6.6.2.3.1 requires a property to *use* a predefined schema, and a schema is
/// only usable as defined: `xmpDM:logComment` is a text property, so a file that states a
/// sequence there has borrowed the namespace rather than used the schema. Deciding that needs
/// the specification's own tables, which are not in `doc/pdfa/` — ISO 19005-2 lists the XMP
/// Specification (Adobe Systems, September 2005) in its bibliography with a public address, and
/// this table is that document's clause 4 read property by property. Like `doc/pdfa/`'s two
/// files it is licensed to a reader rather than a republisher, so nothing here is quoted: every
/// row is a value type reduced to what a reader can check.
///
/// # What a row does and does not say
///
/// [`Shape`] is the value's form and [`Lexical`] is the spelling of its scalar. A value type the
/// specification defines by a vocabulary rather than a spelling — its `Choice` — reduces to the
/// type of the vocabulary's members, because the members are what a value has to look like and
/// this table does not carry the lists themselves.
///
/// # Which edition, and why it is this one
///
/// ISO 19005-2 never lists the XMP Specification among its normative references: clause 2's rule
/// that an undated reference takes the latest edition binds the documents clause 2 lists, and
/// this is not one of them. The one place the part identifies a document by that name is its
/// bibliography, which names the September 2005 edition, so every row here is that edition's —
/// `xmp:Rating` its closed choice of integers among them — and a property a later edition added
/// is one an extension schema has to describe (`doc/adr/1991`).
static PREDEFINED: &[Schema] = &[
    Schema {
        uri: "http://purl.org/dc/elements/1.1/",
        name: "Dublin Core",
        prefix: "dc",
        properties: &[
            ("contributor", Shape::Unordered, Lexical::Any),
            ("coverage", Shape::Simple, Lexical::Any),
            ("creator", Shape::Ordered, Lexical::Any),
            ("date", Shape::Ordered, Lexical::Date),
            ("description", Shape::Language, Lexical::Any),
            ("format", Shape::Simple, Lexical::Any),
            ("identifier", Shape::Simple, Lexical::Any),
            ("language", Shape::Unordered, Lexical::Any),
            ("publisher", Shape::Unordered, Lexical::Any),
            ("relation", Shape::Unordered, Lexical::Any),
            ("rights", Shape::Language, Lexical::Any),
            ("source", Shape::Simple, Lexical::Any),
            ("subject", Shape::Unordered, Lexical::Any),
            ("title", Shape::Language, Lexical::Any),
            ("type", Shape::Unordered, Lexical::Any),
        ],
    },
    Schema {
        uri: "http://ns.adobe.com/xap/1.0/",
        name: "XMP Basic",
        prefix: "xmp",
        properties: &[
            ("Advisory", Shape::Unordered, Lexical::Any),
            ("BaseURL", Shape::Simple, Lexical::Any),
            ("CreateDate", Shape::Simple, Lexical::Date),
            ("CreatorTool", Shape::Simple, Lexical::Any),
            ("Identifier", Shape::Unordered, Lexical::Any),
            ("Label", Shape::Simple, Lexical::Any),
            ("MetadataDate", Shape::Simple, Lexical::Date),
            ("ModifyDate", Shape::Simple, Lexical::Date),
            ("Nickname", Shape::Simple, Lexical::Any),
            ("Rating", Shape::Simple, Lexical::Integer),
            ("Thumbnails", Shape::Alternative, Lexical::Any),
        ],
    },
    Schema {
        uri: "http://ns.adobe.com/xmp/Identifier/qual/1.0/",
        name: "XMP identifier qualifier",
        prefix: "xmpidq",
        properties: &[("Scheme", Shape::Simple, Lexical::Any)],
    },
    Schema {
        uri: "http://ns.adobe.com/xap/1.0/rights/",
        name: "XMP Rights Management",
        prefix: "xmpRights",
        properties: &[
            ("Certificate", Shape::Simple, Lexical::Any),
            ("Marked", Shape::Simple, Lexical::Boolean),
            ("Owner", Shape::Unordered, Lexical::Any),
            ("UsageTerms", Shape::Language, Lexical::Any),
            ("WebStatement", Shape::Simple, Lexical::Any),
        ],
    },
    Schema {
        uri: MEDIA_MANAGEMENT_URI,
        name: "XMP Media Management",
        prefix: "xmpMM",
        properties: &[
            ("DerivedFrom", Shape::Structure, Lexical::Any),
            ("DocumentID", Shape::Simple, Lexical::Any),
            ("History", Shape::Ordered, Lexical::Any),
            ("InstanceID", Shape::Simple, Lexical::Any),
            ("LastURL", Shape::Simple, Lexical::Any),
            ("ManageTo", Shape::Simple, Lexical::Any),
            ("ManageUI", Shape::Simple, Lexical::Any),
            ("ManagedFrom", Shape::Structure, Lexical::Any),
            ("Manager", Shape::Simple, Lexical::Any),
            ("ManagerVariant", Shape::Simple, Lexical::Any),
            ("RenditionClass", Shape::Simple, Lexical::Any),
            ("RenditionOf", Shape::Structure, Lexical::Any),
            ("RenditionParams", Shape::Simple, Lexical::Any),
            ("SaveID", Shape::Simple, Lexical::Integer),
            ("VersionID", Shape::Simple, Lexical::Any),
            ("Versions", Shape::Ordered, Lexical::Any),
        ],
    },
    Schema {
        uri: "http://ns.adobe.com/xap/1.0/bj/",
        name: "XMP Basic Job Ticket",
        prefix: "xmpBJ",
        properties: &[("JobRef", Shape::Unordered, Lexical::Any)],
    },
    Schema {
        uri: "http://ns.adobe.com/xap/1.0/t/pg/",
        name: "XMP Paged-Text",
        prefix: "xmpTPg",
        properties: &[
            ("Colorants", Shape::Ordered, Lexical::Any),
            ("Fonts", Shape::Unordered, Lexical::Any),
            ("MaxPageSize", Shape::Structure, Lexical::Any),
            ("NPages", Shape::Simple, Lexical::Integer),
            ("PlateNames", Shape::Ordered, Lexical::Any),
        ],
    },
    Schema {
        uri: "http://ns.adobe.com/xmp/1.0/DynamicMedia/",
        name: "XMP Dynamic Media",
        prefix: "xmpDM",
        properties: &[
            ("absPeakAudioFilePath", Shape::Simple, Lexical::Any),
            ("album", Shape::Simple, Lexical::Any),
            ("altTapeName", Shape::Simple, Lexical::Any),
            ("altTimecode", Shape::Structure, Lexical::Any),
            ("artist", Shape::Simple, Lexical::Any),
            ("audioChannelType", Shape::Simple, Lexical::Any),
            ("audioCompressor", Shape::Simple, Lexical::Any),
            ("audioModDate", Shape::Simple, Lexical::Date),
            ("audioSampleRate", Shape::Simple, Lexical::Integer),
            ("audioSampleType", Shape::Simple, Lexical::Any),
            ("beatSpliceParams", Shape::Structure, Lexical::Any),
            ("composer", Shape::Simple, Lexical::Any),
            ("contributedMedia", Shape::Unordered, Lexical::Any),
            ("copyright", Shape::Simple, Lexical::Any),
            ("duration", Shape::Structure, Lexical::Any),
            ("engineer", Shape::Simple, Lexical::Any),
            ("fileDataRate", Shape::Simple, Lexical::Rational),
            ("genre", Shape::Simple, Lexical::Any),
            ("instrument", Shape::Simple, Lexical::Any),
            ("introTime", Shape::Structure, Lexical::Any),
            ("key", Shape::Simple, Lexical::Any),
            ("logComment", Shape::Simple, Lexical::Any),
            ("loop", Shape::Simple, Lexical::Boolean),
            ("markers", Shape::Ordered, Lexical::Any),
            ("metadataModDate", Shape::Simple, Lexical::Date),
            ("numberOfBeats", Shape::Simple, Lexical::Real),
            ("outCue", Shape::Structure, Lexical::Any),
            ("projectRef", Shape::Structure, Lexical::Any),
            ("pullDown", Shape::Simple, Lexical::Any),
            ("relativePeakAudioFilePath", Shape::Simple, Lexical::Any),
            ("relativeTimestamp", Shape::Structure, Lexical::Any),
            ("releaseDate", Shape::Simple, Lexical::Date),
            ("resampleParams", Shape::Structure, Lexical::Any),
            ("scaleType", Shape::Simple, Lexical::Any),
            ("scene", Shape::Simple, Lexical::Any),
            ("shotDate", Shape::Simple, Lexical::Date),
            ("shotLocation", Shape::Simple, Lexical::Any),
            ("shotName", Shape::Simple, Lexical::Any),
            ("speakerPlacement", Shape::Simple, Lexical::Any),
            ("startTimecode", Shape::Structure, Lexical::Any),
            ("stretchMode", Shape::Simple, Lexical::Any),
            ("tapeName", Shape::Simple, Lexical::Any),
            ("tempo", Shape::Simple, Lexical::Real),
            ("timeScaleParams", Shape::Structure, Lexical::Any),
            ("timeSignature", Shape::Simple, Lexical::Any),
            ("trackNumber", Shape::Simple, Lexical::Integer),
            ("videoAlphaMode", Shape::Simple, Lexical::Any),
            ("videoAlphaPremultipleColor", Shape::Structure, Lexical::Any),
            (
                "videoAlphaUnityIsTransparent",
                Shape::Simple,
                Lexical::Boolean,
            ),
            ("videoColorSpace", Shape::Simple, Lexical::Any),
            ("videoCompressor", Shape::Simple, Lexical::Any),
            ("videoFieldOrder", Shape::Simple, Lexical::Any),
            ("videoFrameRate", Shape::Simple, Lexical::Any),
            ("videoFrameSize", Shape::Structure, Lexical::Any),
            ("videoModDate", Shape::Simple, Lexical::Date),
            ("videoPixelAspectRatio", Shape::Simple, Lexical::Rational),
            ("videoPixelDepth", Shape::Simple, Lexical::Any),
        ],
    },
    Schema {
        uri: "http://ns.adobe.com/pdf/1.3/",
        name: "Adobe PDF",
        prefix: "pdf",
        properties: &[
            ("Keywords", Shape::Simple, Lexical::Any),
            ("PDFVersion", Shape::Simple, Lexical::Any),
            ("Producer", Shape::Simple, Lexical::Any),
        ],
    },
    Schema {
        uri: "http://ns.adobe.com/photoshop/1.0/",
        name: "Photoshop",
        prefix: "photoshop",
        properties: &[
            ("AuthorsPosition", Shape::Simple, Lexical::Any),
            ("CaptionWriter", Shape::Simple, Lexical::Any),
            ("Category", Shape::Simple, Lexical::Any),
            ("City", Shape::Simple, Lexical::Any),
            ("Country", Shape::Simple, Lexical::Any),
            ("Credit", Shape::Simple, Lexical::Any),
            ("DateCreated", Shape::Simple, Lexical::Date),
            ("Headline", Shape::Simple, Lexical::Any),
            ("Instructions", Shape::Simple, Lexical::Any),
            ("Source", Shape::Simple, Lexical::Any),
            ("State", Shape::Simple, Lexical::Any),
            ("SupplementalCategories", Shape::Unordered, Lexical::Any),
            ("TransmissionReference", Shape::Simple, Lexical::Any),
            ("Urgency", Shape::Simple, Lexical::Integer),
        ],
    },
    Schema {
        uri: "http://ns.adobe.com/camera-raw-settings/1.0/",
        name: "Camera Raw",
        prefix: "crs",
        properties: &[
            ("AutoBrightness", Shape::Simple, Lexical::Boolean),
            ("AutoContrast", Shape::Simple, Lexical::Boolean),
            ("AutoExposure", Shape::Simple, Lexical::Boolean),
            ("AutoShadows", Shape::Simple, Lexical::Boolean),
            ("BlueHue", Shape::Simple, Lexical::Integer),
            ("BlueSaturation", Shape::Simple, Lexical::Integer),
            ("Brightness", Shape::Simple, Lexical::Integer),
            ("CameraProfile", Shape::Simple, Lexical::Any),
            ("ChromaticAberrationB", Shape::Simple, Lexical::Integer),
            ("ChromaticAberrationR", Shape::Simple, Lexical::Integer),
            ("ColorNoiseReduction", Shape::Simple, Lexical::Integer),
            ("Contrast", Shape::Simple, Lexical::Integer),
            ("CropAngle", Shape::Simple, Lexical::Real),
            ("CropBottom", Shape::Simple, Lexical::Real),
            ("CropHeight", Shape::Simple, Lexical::Real),
            ("CropLeft", Shape::Simple, Lexical::Real),
            ("CropRight", Shape::Simple, Lexical::Real),
            ("CropTop", Shape::Simple, Lexical::Real),
            ("CropUnits", Shape::Simple, Lexical::Integer),
            ("CropWidth", Shape::Simple, Lexical::Real),
            ("Exposure", Shape::Simple, Lexical::Real),
            ("GreenHue", Shape::Simple, Lexical::Integer),
            ("GreenSaturation", Shape::Simple, Lexical::Integer),
            ("HasCrop", Shape::Simple, Lexical::Boolean),
            ("HasSettings", Shape::Simple, Lexical::Boolean),
            ("LuminanceSmoothing", Shape::Simple, Lexical::Integer),
            ("RawFileName", Shape::Simple, Lexical::Any),
            ("RedHue", Shape::Simple, Lexical::Integer),
            ("RedSaturation", Shape::Simple, Lexical::Integer),
            ("Saturation", Shape::Simple, Lexical::Integer),
            ("ShadowTint", Shape::Simple, Lexical::Integer),
            ("Shadows", Shape::Simple, Lexical::Integer),
            ("Sharpness", Shape::Simple, Lexical::Integer),
            ("Temperature", Shape::Simple, Lexical::Integer),
            ("Tint", Shape::Simple, Lexical::Integer),
            ("ToneCurve", Shape::Ordered, Lexical::Any),
            ("ToneCurveName", Shape::Simple, Lexical::Any),
            ("Version", Shape::Simple, Lexical::Any),
            ("VignetteAmount", Shape::Simple, Lexical::Integer),
            ("VignetteMidpoint", Shape::Simple, Lexical::Integer),
            ("WhiteBalance", Shape::Simple, Lexical::Any),
        ],
    },
    Schema {
        uri: "http://ns.adobe.com/tiff/1.0/",
        name: "EXIF for TIFF properties",
        prefix: "tiff",
        properties: &[
            ("Artist", Shape::Simple, Lexical::Any),
            ("BitsPerSample", Shape::Ordered, Lexical::Integer),
            ("Compression", Shape::Simple, Lexical::Integer),
            ("Copyright", Shape::Language, Lexical::Any),
            ("DateTime", Shape::Simple, Lexical::Date),
            ("ImageDescription", Shape::Language, Lexical::Any),
            ("ImageLength", Shape::Simple, Lexical::Integer),
            ("ImageWidth", Shape::Simple, Lexical::Integer),
            ("Make", Shape::Simple, Lexical::Any),
            ("Model", Shape::Simple, Lexical::Any),
            ("Orientation", Shape::Simple, Lexical::Integer),
            ("PhotometricInterpretation", Shape::Simple, Lexical::Integer),
            ("PlanarConfiguration", Shape::Simple, Lexical::Integer),
            ("PrimaryChromaticities", Shape::Ordered, Lexical::Rational),
            ("ReferenceBlackWhite", Shape::Ordered, Lexical::Rational),
            ("ResolutionUnit", Shape::Simple, Lexical::Integer),
            ("SamplesPerPixel", Shape::Simple, Lexical::Integer),
            ("Software", Shape::Simple, Lexical::Any),
            ("TransferFunction", Shape::Ordered, Lexical::Integer),
            ("WhitePoint", Shape::Ordered, Lexical::Rational),
            ("XResolution", Shape::Simple, Lexical::Rational),
            ("YCbCrCoefficients", Shape::Ordered, Lexical::Rational),
            ("YCbCrPositioning", Shape::Simple, Lexical::Integer),
            ("YCbCrSubSampling", Shape::Ordered, Lexical::Integer),
            ("YResolution", Shape::Simple, Lexical::Rational),
        ],
    },
    Schema {
        uri: "http://ns.adobe.com/exif/1.0/",
        name: "EXIF-specific properties",
        prefix: "exif",
        properties: &[
            ("ApertureValue", Shape::Simple, Lexical::Rational),
            ("BrightnessValue", Shape::Simple, Lexical::Rational),
            ("CFAPattern", Shape::Structure, Lexical::Any),
            ("ColorSpace", Shape::Simple, Lexical::Integer),
            ("ComponentsConfiguration", Shape::Ordered, Lexical::Integer),
            ("CompressedBitsPerPixel", Shape::Simple, Lexical::Rational),
            ("Contrast", Shape::Simple, Lexical::Integer),
            ("CustomRendered", Shape::Simple, Lexical::Integer),
            ("DateTimeDigitized", Shape::Simple, Lexical::Date),
            ("DateTimeOriginal", Shape::Simple, Lexical::Date),
            ("DeviceSettingDescription", Shape::Structure, Lexical::Any),
            ("DigitalZoomRatio", Shape::Simple, Lexical::Rational),
            ("ExifVersion", Shape::Simple, Lexical::Any),
            ("ExposureBiasValue", Shape::Simple, Lexical::Rational),
            ("ExposureIndex", Shape::Simple, Lexical::Rational),
            ("ExposureMode", Shape::Simple, Lexical::Integer),
            ("ExposureProgram", Shape::Simple, Lexical::Integer),
            ("ExposureTime", Shape::Simple, Lexical::Rational),
            ("FNumber", Shape::Simple, Lexical::Rational),
            ("FileSource", Shape::Simple, Lexical::Integer),
            ("Flash", Shape::Structure, Lexical::Any),
            ("FlashEnergy", Shape::Simple, Lexical::Rational),
            ("FlashpixVersion", Shape::Simple, Lexical::Any),
            ("FocalLength", Shape::Simple, Lexical::Rational),
            ("FocalLengthIn35mmFilm", Shape::Simple, Lexical::Integer),
            ("FocalPlaneResolutionUnit", Shape::Simple, Lexical::Integer),
            ("FocalPlaneXResolution", Shape::Simple, Lexical::Rational),
            ("FocalPlaneYResolution", Shape::Simple, Lexical::Rational),
            ("GPSAltitude", Shape::Simple, Lexical::Rational),
            ("GPSAltitudeRef", Shape::Simple, Lexical::Integer),
            ("GPSAreaInformation", Shape::Simple, Lexical::Any),
            ("GPSDOP", Shape::Simple, Lexical::Rational),
            ("GPSDestBearing", Shape::Simple, Lexical::Rational),
            ("GPSDestBearingRef", Shape::Simple, Lexical::Any),
            ("GPSDestDistance", Shape::Simple, Lexical::Rational),
            ("GPSDestDistanceRef", Shape::Simple, Lexical::Any),
            ("GPSDestLatitude", Shape::Simple, Lexical::Coordinate),
            ("GPSDestLongitude", Shape::Simple, Lexical::Coordinate),
            ("GPSDifferential", Shape::Simple, Lexical::Integer),
            ("GPSImgDirection", Shape::Simple, Lexical::Rational),
            ("GPSImgDirectionRef", Shape::Simple, Lexical::Any),
            ("GPSLatitude", Shape::Simple, Lexical::Coordinate),
            ("GPSLongitude", Shape::Simple, Lexical::Coordinate),
            ("GPSMapDatum", Shape::Simple, Lexical::Any),
            ("GPSMeasureMode", Shape::Simple, Lexical::Any),
            ("GPSProcessingMethod", Shape::Simple, Lexical::Any),
            ("GPSSatellites", Shape::Simple, Lexical::Any),
            ("GPSSpeed", Shape::Simple, Lexical::Rational),
            ("GPSSpeedRef", Shape::Simple, Lexical::Any),
            ("GPSStatus", Shape::Simple, Lexical::Any),
            ("GPSTimeStamp", Shape::Simple, Lexical::Date),
            ("GPSTrack", Shape::Simple, Lexical::Rational),
            ("GPSTrackRef", Shape::Simple, Lexical::Any),
            ("GPSVersionID", Shape::Simple, Lexical::Any),
            ("GainControl", Shape::Simple, Lexical::Integer),
            ("ISOSpeedRatings", Shape::Ordered, Lexical::Integer),
            ("ImageUniqueID", Shape::Simple, Lexical::Any),
            ("LightSource", Shape::Simple, Lexical::Integer),
            ("MaxApertureValue", Shape::Simple, Lexical::Rational),
            ("MeteringMode", Shape::Simple, Lexical::Integer),
            ("OECF", Shape::Structure, Lexical::Any),
            ("PixelXDimension", Shape::Simple, Lexical::Integer),
            ("PixelYDimension", Shape::Simple, Lexical::Integer),
            ("RelatedSoundFile", Shape::Simple, Lexical::Any),
            ("Saturation", Shape::Simple, Lexical::Integer),
            ("SceneCaptureType", Shape::Simple, Lexical::Integer),
            ("SceneType", Shape::Simple, Lexical::Integer),
            ("SensingMethod", Shape::Simple, Lexical::Integer),
            ("Sharpness", Shape::Simple, Lexical::Integer),
            ("ShutterSpeedValue", Shape::Simple, Lexical::Rational),
            ("SpatialFrequencyResponse", Shape::Structure, Lexical::Any),
            ("SpectralSensitivity", Shape::Simple, Lexical::Any),
            ("SubjectArea", Shape::Ordered, Lexical::Integer),
            ("SubjectDistance", Shape::Simple, Lexical::Rational),
            ("SubjectDistanceRange", Shape::Simple, Lexical::Integer),
            ("SubjectLocation", Shape::Ordered, Lexical::Integer),
            ("UserComment", Shape::Language, Lexical::Any),
            ("WhiteBalance", Shape::Simple, Lexical::Integer),
        ],
    },
    Schema {
        uri: "http://ns.adobe.com/exif/1.0/aux/",
        name: "additional EXIF properties",
        prefix: "aux",
        properties: &[
            ("Lens", Shape::Simple, Lexical::Any),
            ("SerialNumber", Shape::Simple, Lexical::Any),
        ],
    },
];

/// The schema a namespace URI names, where the XMP Specification predefines one.
///
/// The comparison is `==` over the URI, and that is the standard's own rule rather than a
/// convenience: ISO 16684-1 section 6.2 makes two XMP names equivalent exactly when their
/// namespace URIs and their local names are identical, byte for byte in one Unicode encoding,
/// and forbids any other processing — Unicode normalisation named among it. So a lookup that
/// folded case or normalised would be answering a question the data model does not ask.
fn predefined(namespace: &str) -> Option<&'static Schema> {
    PREDEFINED.iter().find(|schema| schema.uri == namespace)
}

/// A structured value type of the September 2005 XMP Specification: the namespace its fields are
/// in, and the fields its table defines.
///
/// **What a structure's fields are is part of its type**, so a value holding a field its type
/// does not define is not a value of that type — the same reading [`properties_use_known_schemas`]
/// gives a value of the wrong shape, one level down (`doc/adr/2295`). A field whose own value is
/// a structure of a type listed here names that type, and is held to it in turn.
#[derive(Debug)]
struct ValueStructure {
    /// The type's name, for a finding.
    name: &'static str,
    /// The field namespace URIs the specification gives the type: one, except where the edition
    /// misprints it (`FONT`'s, `doc/adr/2318`).
    uris: &'static [&'static str],
    /// Each field the type's table defines, with the structured type of its value where it has
    /// one.
    fields: &'static [(&'static str, Option<&'static ValueStructure>)],
}

/// The 2005 edition's `ResourceEvent`, the item type of `xmpMM:History`.
///
/// Its table defines five fields. `changed`, which later editions add and producers since then
/// write, is not one of them.
static RESOURCE_EVENT: ValueStructure = ValueStructure {
    name: "ResourceEvent",
    uris: &[RESOURCE_EVENT_URI],
    fields: &[
        ("action", None),
        ("instanceID", None),
        ("parameters", None),
        ("softwareAgent", None),
        ("when", None),
    ],
};

/// The 2005 edition's `ResourceRef`, the type of `xmpMM:DerivedFrom`, `ManagedFrom` and
/// `RenditionOf`.
///
/// Its table defines nine fields; `originalDocumentID`, which follows the later editions'
/// `xmpMM:OriginalDocumentID`, is not one of them, as that property is not in this edition's
/// schema either (`doc/adr/1991`).
static RESOURCE_REF: ValueStructure = ValueStructure {
    name: "ResourceRef",
    uris: &["http://ns.adobe.com/xap/1.0/sType/ResourceRef#"],
    fields: &[
        ("instanceID", None),
        ("documentID", None),
        ("versionID", None),
        ("renditionClass", None),
        ("renditionParams", None),
        ("manager", None),
        ("managerVariant", None),
        ("manageTo", None),
        ("manageUI", None),
    ],
};

/// The 2005 edition's `Version`, the item type of `xmpMM:Versions`, whose `event` is a
/// [`RESOURCE_EVENT`].
static VERSION: ValueStructure = ValueStructure {
    name: "Version",
    uris: &["http://ns.adobe.com/xap/1.0/sType/Version#"],
    fields: &[
        ("comments", None),
        ("event", Some(&RESOURCE_EVENT)),
        ("modifyDate", None),
        ("modifier", None),
        ("version", None),
    ],
};

/// The 2005 edition's `Thumbnail`, the item type of `xmp:Thumbnails`.
static THUMBNAIL: ValueStructure = ValueStructure {
    name: "Thumbnail",
    uris: &["http://ns.adobe.com/xap/1.0/g/img/"],
    fields: &[
        ("format", None),
        ("height", None),
        ("image", None),
        ("width", None),
    ],
};

/// The 2005 edition's `Dimensions`, the type of `xmpTPg:MaxPageSize` and `xmpDM:videoFrameSize`.
static DIMENSIONS: ValueStructure = ValueStructure {
    name: "Dimensions",
    uris: &["http://ns.adobe.com/xap/1.0/sType/Dimensions#"],
    fields: &[("h", None), ("unit", None), ("w", None)],
};

/// The 2005 edition's `Font`, the item type of `xmpTPg:Fonts`.
///
/// **Two namespaces, and the second is a reading.** The edition prints this type's field namespace
/// without the `//` after `http:`. The edition before it printed `Dimensions`' the same way, and
/// this edition's own list of changes names that one a correction to `http://`, so the misprint is
/// the edition's and not the type's: a structure in either spelling is a value of this type, and
/// neither is refused over a defect of the text (`doc/adr/2318`).
static FONT: ValueStructure = ValueStructure {
    name: "Font",
    uris: &[
        "http://ns.adobe.com/xap/1.0/sType/Font#",
        "http:ns.adobe.com/xap/1.0/sType/Font#",
    ],
    fields: &[
        ("childFontFiles", None),
        ("composite", None),
        ("fontFace", None),
        ("fontFamily", None),
        ("fontFileName", None),
        ("fontName", None),
        ("fontType", None),
        ("versionString", None),
    ],
};

/// The 2005 edition's `Colorant`, the item type of `xmpTPg:Colorants` and the type of
/// `xmpDM:videoAlphaPremultipleColor`.
///
/// Thirteen fields; `tint`, which later editions add for a spot colour, is not one of them.
static COLORANT: ValueStructure = ValueStructure {
    name: "Colorant",
    uris: &["http://ns.adobe.com/xap/1.0/g/"],
    fields: &[
        ("A", None),
        ("B", None),
        ("L", None),
        ("black", None),
        ("blue", None),
        ("cyan", None),
        ("green", None),
        ("magenta", None),
        ("mode", None),
        ("red", None),
        ("swatchName", None),
        ("type", None),
        ("yellow", None),
    ],
};

/// The 2005 edition's `Job`, the item type of `xmpBJ:JobRef`.
static JOB: ValueStructure = ValueStructure {
    name: "Job",
    uris: &["http://ns.adobe.com/xap/1.0/sType/Job#"],
    fields: &[("id", None), ("name", None), ("url", None)],
};

/// The field namespace the 2005 edition gives every Dynamic Media value type: the schema's own.
const DYNAMIC_MEDIA_URI: &str = "http://ns.adobe.com/xmp/1.0/DynamicMedia/";

/// The 2005 edition's `Time`, the type of four `xmpDM` properties and of four fields below.
static TIME: ValueStructure = ValueStructure {
    name: "Time",
    uris: &[DYNAMIC_MEDIA_URI],
    fields: &[("scale", None), ("value", None)],
};

/// The 2005 edition's `Timecode`, the type of `xmpDM:startTimecode` and `xmpDM:altTimecode`.
static TIMECODE: ValueStructure = ValueStructure {
    name: "Timecode",
    uris: &[DYNAMIC_MEDIA_URI],
    fields: &[("timeFormat", None), ("timeValue", None)],
};

/// The 2005 edition's `beatSpliceStretch`, the type of `xmpDM:beatSpliceParams`.
static BEAT_SPLICE_STRETCH: ValueStructure = ValueStructure {
    name: "beatSpliceStretch",
    uris: &[DYNAMIC_MEDIA_URI],
    fields: &[
        ("riseInDecibel", None),
        ("riseInTimeDuration", Some(&TIME)),
        ("useFileBeatsMarker", None),
    ],
};

/// The 2005 edition's `Marker`, the item type of `xmpDM:markers`.
///
/// Its `startTime` and `duration` are a [`TIME`] in this edition; later editions make them a
/// frame count written as text, and a marker written to those is not a value of this type.
static MARKER: ValueStructure = ValueStructure {
    name: "Marker",
    uris: &[DYNAMIC_MEDIA_URI],
    fields: &[
        ("comment", None),
        ("duration", Some(&TIME)),
        ("location", None),
        ("name", None),
        ("startTime", Some(&TIME)),
        ("target", None),
        ("type", None),
    ],
};

/// The 2005 edition's `Media`, the item type of `xmpDM:contributedMedia`.
static MEDIA: ValueStructure = ValueStructure {
    name: "Media",
    uris: &[DYNAMIC_MEDIA_URI],
    fields: &[
        ("duration", Some(&TIME)),
        ("managed", None),
        ("path", None),
        ("startTime", Some(&TIME)),
        ("track", None),
        ("webStatement", None),
    ],
};

/// The 2005 edition's `ProjectLink`, the type of `xmpDM:projectRef`.
static PROJECT_LINK: ValueStructure = ValueStructure {
    name: "ProjectLink",
    uris: &[DYNAMIC_MEDIA_URI],
    fields: &[("path", None), ("type", None)],
};

/// The 2005 edition's `resampleStretch`, the type of `xmpDM:resampleParams`.
static RESAMPLE_STRETCH: ValueStructure = ValueStructure {
    name: "resampleStretch",
    uris: &[DYNAMIC_MEDIA_URI],
    fields: &[("quality", None)],
};

/// The 2005 edition's `timeScaleStretch`, the type of `xmpDM:timeScaleParams`.
///
/// Its table prints `frameOverlappingPercentage` across two lines of the field column, and it is
/// one field.
static TIME_SCALE_STRETCH: ValueStructure = ValueStructure {
    name: "timeScaleStretch",
    uris: &[DYNAMIC_MEDIA_URI],
    fields: &[
        ("frameOverlappingPercentage", None),
        ("frameSize", None),
        ("quality", None),
    ],
};

/// The field namespace the 2005 edition gives every EXIF value type: the schema's own.
const EXIF_URI: &str = "http://ns.adobe.com/exif/1.0/";

/// The 2005 edition's `Flash`, the type of `exif:Flash`.
static FLASH: ValueStructure = ValueStructure {
    name: "Flash",
    uris: &[EXIF_URI],
    fields: &[
        ("Fired", None),
        ("Function", None),
        ("Mode", None),
        ("RedEyeMode", None),
        ("Return", None),
    ],
};

/// The 2005 edition's `OECF/SFR`, the type of `exif:OECF` and `exif:SpatialFrequencyResponse`.
static OECF_SFR: ValueStructure = ValueStructure {
    name: "OECF/SFR",
    uris: &[EXIF_URI],
    fields: &[
        ("Columns", None),
        ("Names", None),
        ("Rows", None),
        ("Values", None),
    ],
};

/// The 2005 edition's `CFAPattern`, the type of `exif:CFAPattern`.
static CFA_PATTERN: ValueStructure = ValueStructure {
    name: "CFAPattern",
    uris: &[EXIF_URI],
    fields: &[("Columns", None), ("Rows", None), ("Values", None)],
};

/// The 2005 edition's `DeviceSettings`, the type of `exif:DeviceSettingDescription`.
static DEVICE_SETTINGS: ValueStructure = ValueStructure {
    name: "DeviceSettings",
    uris: &[EXIF_URI],
    fields: &[("Columns", None), ("Rows", None), ("Settings", None)],
};

/// Every structured value type of the September 2005 edition, as [`STRUCTURE_TYPES`] names them.
static VALUE_STRUCTURES: &[&ValueStructure] = &[
    &BEAT_SPLICE_STRETCH,
    &CFA_PATTERN,
    &COLORANT,
    &DEVICE_SETTINGS,
    &DIMENSIONS,
    &FLASH,
    &FONT,
    &JOB,
    &MARKER,
    &MEDIA,
    &OECF_SFR,
    &PROJECT_LINK,
    &RESAMPLE_STRETCH,
    &RESOURCE_EVENT,
    &RESOURCE_REF,
    &THUMBNAIL,
    &TIME,
    &TIMECODE,
    &TIME_SCALE_STRETCH,
    &VERSION,
];

/// The September 2005 edition's structured value type whose fields are stated in `namespace`,
/// where there is one: its name and the fields its table defines.
///
/// A structure stating only those fields, in that namespace, is a value of that type as this crate
/// holds a value to one (`doc/adr/2295`), and a converter describing it names that type rather
/// than describing it again under a name of its own (`doc/adr/7030`).
#[must_use]
pub fn predefined_structure_type(namespace: &str) -> Option<(&'static str, Vec<&'static str>)> {
    VALUE_STRUCTURES
        .iter()
        .find(|structure| structure.uris.contains(&namespace))
        .map(|structure| {
            (
                structure.name,
                structure.fields.iter().map(|(name, _)| *name).collect(),
            )
        })
}

/// The XMP Basic schema's namespace.
const BASIC_URI: &str = "http://ns.adobe.com/xap/1.0/";
/// The Basic Job Ticket schema's namespace.
const BASIC_JOB_URI: &str = "http://ns.adobe.com/xap/1.0/bj/";
/// The Paged-Text schema's namespace.
const PAGED_TEXT_URI: &str = "http://ns.adobe.com/xap/1.0/t/pg/";

/// Which predefined properties hold one of [`ValueStructure`]'s types — the value itself, or each
/// item of the array it is.
///
/// Every property of the September 2005 edition whose value type is a structure, or an array of
/// one: the edition's chapter 4, schema by schema, with the type its table names for the property
/// (`doc/adr/2295`, `doc/adr/2318`). `the_structured_properties_are_the_tables_own` holds each
/// row to a [`PREDEFINED`] property of a shape that can carry a structure.
static STRUCTURED: &[(&str, &str, &ValueStructure)] = &[
    (BASIC_URI, "Thumbnails", &THUMBNAIL),
    (MEDIA_MANAGEMENT_URI, "DerivedFrom", &RESOURCE_REF),
    (MEDIA_MANAGEMENT_URI, "History", &RESOURCE_EVENT),
    (MEDIA_MANAGEMENT_URI, "ManagedFrom", &RESOURCE_REF),
    (MEDIA_MANAGEMENT_URI, "RenditionOf", &RESOURCE_REF),
    (MEDIA_MANAGEMENT_URI, "Versions", &VERSION),
    (BASIC_JOB_URI, "JobRef", &JOB),
    (PAGED_TEXT_URI, "Colorants", &COLORANT),
    (PAGED_TEXT_URI, "Fonts", &FONT),
    (PAGED_TEXT_URI, "MaxPageSize", &DIMENSIONS),
    (DYNAMIC_MEDIA_URI, "altTimecode", &TIMECODE),
    (DYNAMIC_MEDIA_URI, "beatSpliceParams", &BEAT_SPLICE_STRETCH),
    (DYNAMIC_MEDIA_URI, "contributedMedia", &MEDIA),
    (DYNAMIC_MEDIA_URI, "duration", &TIME),
    (DYNAMIC_MEDIA_URI, "introTime", &TIME),
    (DYNAMIC_MEDIA_URI, "markers", &MARKER),
    (DYNAMIC_MEDIA_URI, "outCue", &TIME),
    (DYNAMIC_MEDIA_URI, "projectRef", &PROJECT_LINK),
    (DYNAMIC_MEDIA_URI, "relativeTimestamp", &TIME),
    (DYNAMIC_MEDIA_URI, "resampleParams", &RESAMPLE_STRETCH),
    (DYNAMIC_MEDIA_URI, "startTimecode", &TIMECODE),
    (DYNAMIC_MEDIA_URI, "timeScaleParams", &TIME_SCALE_STRETCH),
    (DYNAMIC_MEDIA_URI, "videoAlphaPremultipleColor", &COLORANT),
    (DYNAMIC_MEDIA_URI, "videoFrameSize", &DIMENSIONS),
    (EXIF_URI, "CFAPattern", &CFA_PATTERN),
    (EXIF_URI, "DeviceSettingDescription", &DEVICE_SETTINGS),
    (EXIF_URI, "Flash", &FLASH),
    (EXIF_URI, "OECF", &OECF_SFR),
    (EXIF_URI, "SpatialFrequencyResponse", &OECF_SFR),
];

/// Every field of a structured value its type does not define, as findings.
///
/// `holder` says where the structure is, in the words a finding uses — the property, or an item
/// of it — and a value that is not a structure where the type asks for one is a finding as well.
fn undefined_fields(
    holder: &str,
    structure: &ValueStructure,
    value: &Detail,
    out: &mut Vec<String>,
) {
    let Some(fields) = value.fields() else {
        out.push(format!(
            "{holder} is a {}, which is a structure, and the packet states {}",
            structure.name,
            shaped(value)
        ));
        return;
    };
    for field in fields {
        let defined = structure
            .uris
            .contains(&field.name.namespace.as_str())
            .then(|| {
                structure
                    .fields
                    .iter()
                    .find(|(local, _)| *local == field.name.local)
            })
            .flatten();
        match defined {
            None => out.push(format!(
                "{holder} is a {}, whose fields the September 2005 XMP Specification lists, and \
                 the packet states a field {}:{} in {} that is not one of them",
                structure.name, field.prefix, field.name.local, field.name.namespace
            )),
            Some((local, Some(inner))) => {
                undefined_fields(&format!("its {local} field"), inner, &field.value, out);
            }
            Some((_, None)) => {}
        }
    }
}

/// Whether a namespace is one ISO 19005 itself defines rather than the XMP Specification.
///
/// ISO 19005-2 section 6.6.2.3.1 admits the schemas of ISO 19005-1 and of part 2 alongside the XMP
/// Specification's: the identification schema of each part's own subclause, and section 6.6.2.3.3's
/// container schema together with the four value types whose fields it is built from.
fn defined_by_iso_19005(namespace: &str) -> bool {
    IDENTIFICATION_URIS.contains(&namespace)
        || matches!(
            namespace,
            EXTENSION_URI | SCHEMA_URI | PROPERTY_URI | TYPE_URI | FIELD_URI
        )
}

/// Every metadata stream's packet, read with the structure fields `Value` drops.
///
/// A packet that will not parse is [`xmp_packets_well_formed`]'s finding and not these rows',
/// which is why one is passed over here in silence rather than reported twice.
fn for_each_packet(exam: &Examination<'_>, mut visit: impl FnMut(ObjectId, &[XmpProperty])) {
    let document = exam.document;
    for_each_metadata_stream(exam, |id, stream| {
        let Some(bytes) = document.decoded_stream_data(stream) else {
            return;
        };
        if let Ok(properties) = Xmp::parse_detail(&bytes) {
            visit(id, &properties);
        }
    });
}

/// A property as a finding spells it: the preferred prefix where the schema is predefined, and
/// the packet's own where it is not.
fn spelled(property: &XmpProperty) -> String {
    let prefix = predefined(&property.name.namespace)
        .map_or(property.prefix.as_str(), |schema| schema.prefix);
    if prefix.is_empty() {
        property.name.local.clone()
    } else {
        format!("{prefix}:{}", property.name.local)
    }
}

/// ISO 19005-2 section 6.6.2.3.1.
///
/// The subclause requires every property to use a predefined schema or an extension schema
/// complying with section 6.6.2.3.2, and *using* a schema is more than borrowing its namespace: a
/// property the specification gives a value type has to carry a value of that type, or the file
/// has invented a property inside somebody else's schema. So this row judges the predefined half
/// — the shape of the value, the lexical form of its scalar, and the language qualifiers a
/// language alternative's items are defined to have. The other half, a namespace no predefined
/// schema owns, is [`extension_schemas_embedded`]'s row, because section 6.6.2.3.1 states it by
/// deferring to section 6.6.2.3.2 and a reader that reported both would report each file twice.
///
/// **A property whose local name the table does not carry is not judged here**: it uses no
/// predefined schema, so it needs an extension schema's description, and
/// [`extension_schemas_embedded`] is the row that asks for one. [`PREDEFINED`] is the September
/// 2005 edition of the XMP Specification, the one document ISO 19005-2 identifies by that name
/// (`doc/adr/1991`).
///
/// # `TechNote 0010` A020, which is the committee saying how far this row may go
///
/// The working group resolved that parts 1 to 3 are read as if an XMP value were validated **on
/// its type alone**, with any other meaning inferable from a property's name or description
/// disregarded. That is the approach this row already took — a value is held to the shape and the
/// lexical form its type has, and to nothing a human-readable description says about permitted
/// values — and A020 also settles the one place it went further than a type: a `Rational` is now
/// admitted as any string, which [`Lexical`] records with the rest of the note's list and the
/// reasons this table's readings agree or are asked about in `doc/questions/Q53`.
///
/// The language-qualifier finding below survives the resolution and is worth saying why: an `Alt`
/// whose items carry `xml:lang` is what the *type* language alternative is, in the XMP
/// Specification's own definition of it, rather than something read off the property's name.
///
/// # The described half
///
/// The same subclause admits an extension schema's property only as that schema complies with
/// section 6.6.2.3.2, and a description naming a value type has said what form the value takes:
/// `judge_against_description` holds the property to it. The description is read where
/// [`extension_schema_structure_fields`] reads it, in the property's own stream and in the
/// catalog's.
fn properties_use_known_schemas(exam: &Examination<'_>, findings: &mut Findings) {
    let inherited = Described::of(catalog_detail(exam.document).as_deref());
    for_each_packet(exam, |id, properties| {
        let described = Described::by(properties, &inherited);
        for property in properties {
            let complaints = judge_against_schema(property)
                .into_iter()
                .chain(judge_against_description(property, &described));
            for complaint in complaints {
                findings.record(Where::object(id).named(spelled(property)), complaint);
            }
        }
    });
}

/// One property ISO 19005-2 section 6.6.2.3.1's predefined half rejects.
///
/// **The reading as a list rather than as a verdict**, because a converter has to act on it and
/// `doc/pdf-a-conversion-limits.md` section 3.9's only open route is removing the property. The
/// requirement's own row is `properties_use_known_schemas` and the judgement is one function
/// for both, so a converter cannot cut a property this crate would have passed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MisusedProperty {
    /// The property's name as ISO 16684-1 section 6.2 defines one: a namespace URI and a local
    /// name, never a prefix.
    pub name: Name,
    /// How a report spells it — the predefined schema's own prefix, and the local name.
    pub spelled: String,
    /// What the packet stated for it, cut down to something a report can print.
    pub stated: String,
    /// Why the schema does not define that, in the words the requirement's own finding uses.
    pub because: String,
}

/// One extension schema a packet uses and describes nowhere, with what the packet itself states
/// about it.
///
/// **The population `extension_schemas_embedded` reports over, as the material a container
/// would be written from.** Everything here comes out of the packet: the namespace URI the
/// property named, the prefix the packet spelled it with, and each property's local name and the
/// XMP value type its own serialisation shows. What a container also needs and this does not
/// carry — the schema's human-readable name, each property's description and its category — is
/// nowhere in the file, which is why those are the converter's documented choice rather than a
/// field of this struct.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndescribedSchema {
    /// The namespace URI, which is `pdfaSchema:namespaceURI`.
    pub namespace: String,
    /// The prefix the packet spelled its properties with, which is `pdfaSchema:prefix`.
    pub prefix: String,
    /// Each property of it the packet states, in the order stated.
    pub properties: Vec<UndescribedProperty>,
}

/// One property of an undescribed schema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndescribedProperty {
    /// The local name, which is `pdfaProperty:name`.
    pub local: String,
    /// The XMP value type the packet's own serialisation shows, where it shows one.
    ///
    /// `None` for a structured value, whose fields would need a custom value type described in
    /// its own right — and the names of *those* fields' types are no more in the file than this
    /// one's would be. `doc/pdf-a-mitigations.md`'s entry calls that the undeterminable case.
    pub value_type: Option<&'static str>,
}

/// The XMP value type one serialised value shows, where the serialisation decides it.
///
/// A *form* rather than a type, which is the same coarseness
/// [`xmp_packets_meet_the_xmp_data_model`] holds an array's items to: a serialisation shows that
/// a value is text or an ordered array of text, and nothing in it says whether that text is a
/// date, a URI or a proper name. So what is read off is the form, and a form is what a container
/// written from it may claim.
fn serialised_value_type(value: &Detail) -> Option<&'static str> {
    let all_text = |items: &[&Detail]| items.iter().all(|item| item.text().is_some());
    match value {
        Detail::Text(_) => Some("Text"),
        Detail::Alt(items) => {
            all_text(&items.iter().map(|(_, item)| item).collect::<Vec<_>>()).then_some("Lang Alt")
        }
        Detail::Seq(items) => all_text(&items.iter().collect::<Vec<_>>()).then_some("Seq Text"),
        Detail::Bag(items) => all_text(&items.iter().collect::<Vec<_>>()).then_some("Bag Text"),
        Detail::Structure(_) => None,
    }
}

/// Every extension schema one packet uses that nothing describes, grouped by namespace.
///
/// `described` is the catalog's own packet where the caller holds one, because ISO 19005-2
/// section 6.6.2.3.2 admits a description in the stream the property is in *or* in the catalog's,
/// which is the same two places `extension_schemas_embedded` looks. A packet that does not parse
/// yields nothing, as [`properties_outside_their_schema`] does.
#[must_use]
pub fn undescribed_schemas(packet: &[u8], described: Option<&[u8]>) -> Vec<UndescribedSchema> {
    let Ok(properties) = Xmp::parse_detail(packet) else {
        return Vec::new();
    };
    let inherited = described.and_then(|bytes| Xmp::parse_detail(bytes).ok());
    let mut named = inherited.as_deref().map_or_default(described_properties);
    named.extend(described_properties(&properties));
    let mut out: Vec<UndescribedSchema> = Vec::new();
    for property in &properties {
        let namespace = &property.name.namespace;
        if !needs_a_description(property, &named) {
            continue;
        }
        let described = UndescribedProperty {
            local: property.name.local.clone(),
            value_type: serialised_value_type(&property.value),
        };
        match out.iter_mut().find(|schema| &schema.namespace == namespace) {
            Some(schema) => {
                if !schema
                    .properties
                    .iter()
                    .any(|stated| stated.local == described.local)
                {
                    schema.properties.push(described);
                }
            }
            None => out.push(UndescribedSchema {
                namespace: namespace.clone(),
                prefix: property.prefix.clone(),
                properties: vec![described],
            }),
        }
    }
    out
}

/// Which of ISO 19005-2 section 6.6.2.1's packet rules one metadata stream breaks.
///
/// **A second reading of four rows' predicates, as a population rather than as a verdict**, and
/// it is here for `doc/adr/1234`'s reason: a findings list is capped where a document's metadata
/// streams are not, so a rewrite driven off findings half-edits a file carrying more bad packets
/// than the bound keeps. The judgements themselves are the rows' own functions, called from here,
/// so a converter cannot act on a packet this crate would have passed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PacketFault {
    /// The stream's data would not decode, so there are no packet bytes to read.
    WillNotDecode,
    /// The packet is not well-formed: `metadata/xmp-packets-well-formed`.
    WillNotParse,
    /// The packet uses a namespace prefix no declaration in scope binds, which makes it not
    /// well-formed under the same row: `metadata/xmp-packets-well-formed` (`doc/adr/2412`).
    UndeclaredPrefix,
    /// The packet serialises more than one `rdf:RDF` element:
    /// `metadata/xmp-packets-state-one-rdf-element`.
    ManyRdfElements,
    /// The packet breaks ISO 16684-1 clause 6's data model:
    /// `metadata/xmp-packets-meet-the-xmp-data-model`.
    BreaksTheDataModel,
    /// The packet uses RDF syntax ISO 16684-1 clause 7 does not present:
    /// `metadata/xmp-packets-use-only-the-rdf-xmp-presents`.
    OutsideThePresentedRdf,
}

impl PacketFault {
    /// The requirement identifier whose row reports this fault.
    #[must_use]
    pub const fn requirement(self) -> &'static str {
        match self {
            Self::WillNotDecode | Self::WillNotParse | Self::UndeclaredPrefix => {
                "metadata/xmp-packets-well-formed"
            }
            Self::ManyRdfElements => "metadata/xmp-packets-state-one-rdf-element",
            Self::BreaksTheDataModel => "metadata/xmp-packets-meet-the-xmp-data-model",
            Self::OutsideThePresentedRdf => "metadata/xmp-packets-use-only-the-rdf-xmp-presents",
        }
    }
}

/// Every metadata stream a document's cross-reference sections name, by declaration or by
/// position, in object-number order.
///
/// The population every row of this module walks (`for_each_metadata_stream`), answered for a
/// document alone so that a converter reaching for it does not need an [`Examination`]. Both
/// parts exempt an indirect object no cross-reference section names (ISO 19005-2 section 6.1.4,
/// ISO 19005-4 section 6.1.4), which is why the walk is the table's rather than a traversal's.
#[must_use]
pub fn metadata_streams(document: &Document) -> Vec<ObjectId> {
    let objects: Vec<(ObjectId, Object)> = document
        .xref()
        .object_numbers()
        .map(|number| {
            let id = document.defined_id(number);
            (id, document.get(id))
        })
        .collect();
    metadata_population(document, objects.iter().map(|(id, object)| (*id, object)))
        .into_iter()
        .collect()
}

/// Which of the four packet rules one packet's bytes break, in [`PacketFault`] order.
///
/// A packet that will not parse is reported as that and nothing else: the two rows after it read
/// a parsed packet, so reporting them over one that did not parse would say a file broke rules
/// nothing established it had reached.
#[must_use]
pub fn packet_faults(packet: &[u8]) -> Vec<PacketFault> {
    if Xmp::parse(packet).is_err() {
        return vec![PacketFault::WillNotParse];
    }
    let mut out = Vec::new();
    if Xmp::undeclared_prefixes(packet).is_ok_and(|prefixes| !prefixes.is_empty()) {
        out.push(PacketFault::UndeclaredPrefix);
    }
    if Xmp::rdf_elements(packet).is_ok_and(|roots| roots > 1) {
        out.push(PacketFault::ManyRdfElements);
    }
    if let Ok(properties) = Xmp::parse_detail(packet) {
        // The rows' own judgements, run into a findings list nobody reads, because what is wanted
        // here is the predicate rather than its sentences — and writing the predicate a second
        // time is how the two come to disagree.
        let mut findings = Findings::default();
        let anywhere = ObjectId::new(0, 0);
        report_repeated_names(anywhere, &properties, "the packet", &mut findings);
        for property in &properties {
            judge_against_the_data_model(anywhere, property, &mut findings);
        }
        if findings.seen() > 0 {
            out.push(PacketFault::BreaksTheDataModel);
        }
    }
    if Xmp::rdf_serialisation(packet).is_ok_and(|read| !read.departures.is_empty()) {
        out.push(PacketFault::OutsideThePresentedRdf);
    }
    out
}

/// Every property one XMP packet states that its own predefined schema does not define.
///
/// The population `properties_use_known_schemas` reports over, answered for one packet's bytes
/// so that a caller holding a metadata stream can ask without a document. A packet that does not
/// parse yields nothing: that is `metadata/xmp-packets-well-formed`'s finding rather than this
/// subclause's, and a caller told nothing here is a caller whose file fails elsewhere.
#[must_use]
pub fn properties_outside_their_schema(packet: &[u8]) -> Vec<MisusedProperty> {
    let Ok(properties) = Xmp::parse_detail(packet) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for property in &properties {
        let mut complaints = judge_against_schema(property);
        if complaints.is_empty() {
            continue;
        }
        out.push(MisusedProperty {
            name: property.name.clone(),
            spelled: spelled(property),
            stated: rendered(&property.value),
            // The first is the one that decided it; the rest are the same property's other
            // scalars, and a report that printed all of them would print a paragraph per value.
            because: complaints.swap_remove(0),
        });
    }
    out
}

/// Every property one XMP packet states outside the form its extension schema's description
/// gives it.
///
/// The population `judge_against_description` reports over in
/// `metadata/properties-use-known-schemas`, answered for one packet's bytes as
/// [`properties_outside_their_schema`] answers the predefined half. `described` is the catalog's
/// own packet where the caller holds one, for section 6.6.2.3.2's reason [`undescribed_schemas`]
/// gives. A packet that does not parse yields nothing.
#[must_use]
pub fn properties_outside_their_description(
    packet: &[u8],
    described: Option<&[u8]>,
) -> Vec<MisusedProperty> {
    let Ok(properties) = Xmp::parse_detail(packet) else {
        return Vec::new();
    };
    let seen = Described::by_packet(&properties, described);
    properties
        .iter()
        .filter_map(|property| {
            Some(MisusedProperty {
                name: property.name.clone(),
                spelled: spelled(property),
                stated: rendered(&property.value),
                because: judge_against_description(property, &seen)?,
            })
        })
        .collect()
}

/// What one item of a described value is, where its type fixes that.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ItemForm {
    /// One string: a simple type.
    Text,
    /// A structure: one of the edition's structured types, or a custom type a description names.
    Structure,
}

/// The value types the September 2005 edition of the XMP Specification defines as simple.
///
/// Chapter 4's "Property Value Types" (pp. 73–86), each heading whose entry defines a string
/// rather than fields: `Choice` is a `Text` drawn from a vocabulary, and `Rational` and
/// `GPSCoordinate` are the EXIF value types written as one string.
const SIMPLE_TYPES: &[&str] = &[
    "AgentName",
    "Boolean",
    "Choice",
    "Date",
    "GPSCoordinate",
    "Integer",
    "Locale",
    "MIMEType",
    "ProperName",
    "Rational",
    "Real",
    "RenditionClass",
    "Text",
    "URI",
    "URL",
    "XPath",
];

/// The value types the same chapter defines by their fields.
const STRUCTURE_TYPES: &[&str] = &[
    "beatSpliceStretch",
    "CFAPattern",
    "Colorant",
    "DeviceSettings",
    "Dimensions",
    "Flash",
    "Font",
    "Job",
    "Marker",
    "Media",
    "OECF/SFR",
    "ProjectLink",
    "resampleStretch",
    "ResourceEvent",
    "ResourceRef",
    "Thumbnail",
    "Time",
    "Timecode",
    "timeScaleStretch",
    "Version",
];

/// The form an item of the named type takes, where the type is one the edition or a description
/// defines and the definition fixes a form; `None` otherwise.
///
/// A name neither defines is `metadata/extension-property-value-types-are-defined`'s question
/// rather than this one's; `by` is the schema description naming it ([`Described::custom`]). A
/// custom type describing no field fixes no form: ISO 19005-2 section
/// 6.6.2.3.3's Table 5 makes a custom type a structure through its `pdfaType:field` items and
/// nothing else, and `TechNote 0010`'s A029 lets them be absent, so such a type states nothing a
/// value could contradict (ADR 6559).
fn item_form(name: &str, described: &Described, by: usize) -> Option<ItemForm> {
    if SIMPLE_TYPES.contains(&name) {
        Some(ItemForm::Text)
    } else if STRUCTURE_TYPES.contains(&name)
        || described
            .custom(name, by)
            .is_some_and(|custom| !custom.fields.is_empty())
    {
        Some(ItemForm::Structure)
    } else {
        None
    }
}

/// The shape a described value type gives a value, and what each of its items is.
///
/// `Lang Alt` is the edition's own name for a language alternative of text; any other type is a
/// container's name and then its item type's, as [`item_type`] reads it, or a single type. A
/// choice is its own type's form, whatever vocabulary its values are drawn from ([`chosen`]).
fn described_shape(
    value_type: &str,
    described: &Described,
    by: usize,
) -> Option<(Shape, ItemForm, Lexical)> {
    let value_type = value_type.trim();
    if value_type == "Lang Alt" {
        return Some((Shape::Language, ItemForm::Text, Lexical::Any));
    }
    let item = item_type(value_type);
    let named = chosen(item);
    let form = item_form(named, described, by)?;
    let shape = if item == value_type {
        match form {
            ItemForm::Text => Shape::Simple,
            ItemForm::Structure => Shape::Structure,
        }
    } else if value_type.starts_with("Bag") {
        Shape::Unordered
    } else if value_type.starts_with("Seq") {
        Shape::Ordered
    } else {
        Shape::Alternative
    };
    let lexical = match form {
        ItemForm::Text => described_lexical(named),
        ItemForm::Structure => Lexical::Any,
    };
    Some((shape, form, lexical))
}

/// The type a choice is of, and any other type's own name: `Open Choice of Integer` is written as
/// an `Integer` is, and a choice stated bare is the `Choice` type of [`SIMPLE_TYPES`].
fn chosen(item: &str) -> &str {
    if matches!(item, "Open Choice" | "Closed Choice") {
        return "Choice";
    }
    ["Open Choice of ", "Closed Choice of "]
        .iter()
        .find_map(|choice| item.strip_prefix(choice))
        .map_or(item, str::trim)
}

/// The lexical form a value of one of [`SIMPLE_TYPES`] is written in, as [`PREDEFINED`] holds a
/// predefined property of the type to it: `TechNote 0010` A020 has a value validated on its type
/// whichever schema gives it the type, and leaves the types not listed here any string.
fn described_lexical(name: &str) -> Lexical {
    match name {
        "Boolean" => Lexical::Boolean,
        "Integer" => Lexical::Integer,
        "Real" => Lexical::Real,
        "Rational" => Lexical::Rational,
        "Date" => Lexical::Date,
        "GPSCoordinate" => Lexical::Coordinate,
        _ => Lexical::Any,
    }
}

/// Why one property breaks the form the extension schema describing it fixes, where it does.
///
/// ISO 19005-2 section 6.6.2.3.1 admits a property no predefined schema defines only as an
/// extension schema complying with section 6.6.2.3.2 describes it, and a description is held to
/// by the form its `pdfaProperty:valueType` names: a simple type is one string, a structured one
/// a structure, and a container's items each its item type's form. The value is held to the rest
/// of its type as [`judge_against_schema`] holds a predefined property's: a language
/// alternative's items each carry `xml:lang`, and a scalar is written in its type's lexical form
/// (ADR 9654). A property the predefined
/// schema does define is [`judge_against_schema`]'s, whatever a description says; one in a
/// namespace ISO 19005 defines itself is its own rows'.
fn judge_against_description(property: &XmpProperty, described: &Described) -> Option<String> {
    let namespace = &property.name.namespace;
    if defined_by_iso_19005(namespace)
        || predefined(namespace)
            .is_some_and(|schema| schema.property(&property.name.local).is_some())
    {
        return None;
    }
    let (value_type, by) = described.value_type_of(namespace, &property.name.local)?;
    let (shape, form, lexical) = described_shape(value_type, described, by)?;
    let refused = |stated: &str| {
        format!(
            "the extension schema describing {} gives it the value type {}, and the packet \
             states {stated}",
            spelled(property),
            value_type.trim()
        )
    };
    if !shape.accepts(&property.value) {
        return Some(refused(shaped(&property.value)));
    }
    let items: Vec<&Detail> = match unqualified(&property.value) {
        Detail::Alt(items) => items.iter().map(|(_, item)| item).collect(),
        Detail::Seq(items) | Detail::Bag(items) => items.iter().collect(),
        Detail::Text(_) | Detail::Structure(_) => Vec::new(),
    };
    let misformed = (1usize..).zip(items).find(|(_, item)| {
        let stated = match unqualified(item) {
            Detail::Text(_) => ItemForm::Text,
            Detail::Structure(_) => ItemForm::Structure,
            Detail::Alt(_) | Detail::Seq(_) | Detail::Bag(_) => return true,
        };
        stated != form
    });
    if let Some((ordinal, item)) = misformed {
        return Some(refused(&format!(
            "{} as item {ordinal} of it",
            shaped(item)
        )));
    }
    if shape == Shape::Language && lacks_a_language(&property.value) {
        return Some(refused("an item of it with no xml:lang qualifier"));
    }
    scalars(&property.value).into_iter().find_map(|text| {
        let because = lexical.refused(text)?;
        Some(refused(&format!("{}{because}", short(text))))
    })
}

/// Whether a language alternative states an item that names no language.
fn lacks_a_language(value: &Detail) -> bool {
    unqualified(value)
        .alternatives()
        .is_some_and(|items| items.iter().any(|(language, _)| language.is_none()))
}

/// Every scalar one packet states for a property the XMP Specification types as a `Date`, each
/// with the property spelled as a finding spells it.
///
/// The population `examples/dates.rs` counts — which of the forms ISO/WD 8601-1 defines the
/// producers of the corpora actually write, and which values `Lexical::Date` refuses — answered
/// for one packet's bytes so that the census needs no document. A packet that does not parse
/// yields nothing, as [`properties_outside_their_schema`] does.
#[must_use]
pub fn dates_stated(packet: &[u8]) -> Vec<(String, String)> {
    let Ok(properties) = Xmp::parse_detail(packet) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for property in &properties {
        let Some(schema) = predefined(&property.name.namespace) else {
            continue;
        };
        let Some((_, Lexical::Date)) = schema.property(&property.name.local) else {
            continue;
        };
        for text in scalars(&property.value) {
            out.push((spelled(property), text.to_owned()));
        }
    }
    out
}

/// One property held to the value type its predefined schema gives it.
///
/// Empty for a property in a namespace no predefined schema owns — that half of the subclause is
/// [`extension_schemas_embedded`]'s row — and for one whose local name [`PREDEFINED`] does not
/// carry, which is the reading the row's own comment gives.
fn judge_against_schema(property: &XmpProperty) -> Vec<String> {
    let Some(schema) = predefined(&property.name.namespace) else {
        return Vec::new();
    };
    let Some((shape, lexical)) = schema.property(&property.name.local) else {
        return Vec::new();
    };
    if !shape.accepts(&property.value) {
        return vec![format!(
            "the {} schema defines {} as {}, and the packet states {}",
            schema.name,
            spelled(property),
            shape.describe(),
            shaped(&property.value)
        )];
    }
    let mut out = Vec::new();
    if let Some((_, _, structure)) = STRUCTURED.iter().find(|(namespace, local, _)| {
        *namespace == property.name.namespace && *local == property.name.local
    }) {
        let holder = spelled(property);
        // One finding per property, as the shape's own is: a history of forty events each stating
        // `changed` is one property used outside its type, and the converter's remedy is the
        // property's removal whatever the count.
        let mut fields = Vec::new();
        // `xmp:Thumbnails` is an alternative array of `Thumbnail`, so an `rdf:Alt`'s items are
        // items here as a `Seq`'s and a `Bag`'s are.
        let items: Option<Vec<&Detail>> = match unqualified(&property.value) {
            Detail::Alt(items) => Some(items.iter().map(|(_, item)| item).collect()),
            value => value.array().map(|items| items.iter().collect()),
        };
        match items {
            Some(items) => {
                for (ordinal, item) in (1usize..).zip(items) {
                    undefined_fields(
                        &format!("item {ordinal} of {holder}"),
                        structure,
                        unqualified(item),
                        &mut fields,
                    );
                }
            }
            None => undefined_fields(
                &holder,
                structure,
                unqualified(&property.value),
                &mut fields,
            ),
        }
        out.extend(fields.into_iter().take(1));
    }
    if shape == Shape::Language && lacks_a_language(&property.value) {
        out.push(format!(
            "{} is a language alternative, whose items are each defined to carry an \
             xml:lang qualifier, and one of them states none",
            spelled(property)
        ));
    }
    for text in scalars(&property.value) {
        if let Some(because) = lexical.refused(text) {
            out.push(format!(
                "the {} schema defines {} as {}, and the packet states {}{because}",
                schema.name,
                spelled(property),
                lexical.describe(),
                short(text)
            ));
        }
    }
    out
}

/// A value as a report prints it: its scalars where it has any, and its shape where it has none.
fn rendered(value: &Detail) -> String {
    let scalars = scalars(value);
    if scalars.is_empty() {
        return shaped(value).to_owned();
    }
    short(&scalars.join(", "))
}

/// What to call the shape a packet actually stated, for a finding, a qualified value's being the
/// shape of the value it qualifies ([`unqualified`]).
fn shaped(stated: &Detail) -> &'static str {
    match unqualified(stated) {
        Detail::Text(_) => Shape::Simple.describe(),
        Detail::Alt(_) => Shape::Alternative.describe(),
        Detail::Seq(_) => Shape::Ordered.describe(),
        Detail::Bag(_) => Shape::Unordered.describe(),
        Detail::Structure(_) => Shape::Structure.describe(),
    }
}

/// The strings a value holds directly: itself where it is simple, its items where it is an array.
///
/// A structure's fields are not among them: the specification types a field inside its own value
/// type's table rather than in the schema's, and this reader carries the schema tables only.
fn scalars(value: &Detail) -> Vec<&str> {
    match unqualified(value) {
        Detail::Text(text) => vec![text.as_str()],
        Detail::Alt(items) => items
            .iter()
            .filter_map(|(_, item)| unqualified(item).text())
            .collect(),
        Detail::Seq(items) | Detail::Bag(items) => items
            .iter()
            .filter_map(|item| unqualified(item).text())
            .collect(),
        Detail::Structure(_) => Vec::new(),
    }
}

/// The properties the extension schemas described in one packet name, each as its schema's
/// namespace URI and the property's local name.
///
/// What [`described_schemas`] answers by namespace, answered by property: a predefined
/// namespace's own properties need no description, so a description naming that namespace is
/// read for the properties it lists rather than as covering the namespace whole (`doc/adr/1991`).
fn described_properties(properties: &[XmpProperty]) -> Vec<(String, String)> {
    let mut described = Vec::new();
    for property in properties {
        if property.name.namespace != EXTENSION_URI || property.name.local != "schemas" {
            continue;
        }
        for schema in property.value.array().unwrap_or_default() {
            let Some(uri) = schema
                .field(SCHEMA_URI, "namespaceURI")
                .and_then(|field| field.value.text())
            else {
                continue;
            };
            let listed = schema
                .field(SCHEMA_URI, "property")
                .and_then(|field| field.value.array())
                .unwrap_or_default();
            for item in listed {
                if let Some(name) = item
                    .field(PROPERTY_URI, "name")
                    .and_then(|field| field.value.text())
                {
                    described.push((uri.trim().to_owned(), name.trim().to_owned()));
                }
            }
        }
    }
    described
}

/// Whether a property needs an extension schema's description, and has none.
///
/// ISO 19005-2 section 6.6.2.3.1 admits a property of a predefined schema or of an extension
/// schema complying with section 6.6.2.3.2, so two kinds of property need a description: one in a
/// namespace no predefined schema owns, and one in a predefined namespace under a local name the
/// predefined schema does not define — the `xmpTPg:HasVisibleTransparency` an editor writes
/// beside the five properties the Paged-Text schema has. Either is described only by a
/// description listing it by name: Table 3's `pdfaSchema:property` is the list of a schema's
/// properties, so naming a namespace describes the properties listed under it and no others
/// (ADR 5854), and a predefined namespace's own properties need nothing.
fn needs_a_description(property: &XmpProperty, named: &[(String, String)]) -> bool {
    let namespace = &property.name.namespace;
    if namespace.is_empty() || defined_by_iso_19005(namespace) {
        return false;
    }
    match predefined(namespace) {
        Some(schema) => {
            schema.property(&property.name.local).is_none()
                && !named
                    .iter()
                    .any(|(uri, local)| uri == namespace && *local == property.name.local)
        }
        // A description of the namespace describes the properties it lists and no others:
        // Table 3's `pdfaSchema:property` is the list of the schema's properties, so a name it
        // does not list is a property no schema the packet holds defines (ADR 5854).
        None => !named
            .iter()
            .any(|(uri, local)| uri == namespace && *local == property.name.local),
    }
}

/// The namespace URIs the extension schemas described in one packet name.
///
/// Table 2's container is a bag; a sequence is accepted here as well, because what this function
/// answers is which schemas a packet *describes*, and a producer that ordered the bag has still
/// described them. Whether the container has the shape the table gives it is
/// [`extension_schema_container_fields`]'s row.
fn described_schemas(properties: &[XmpProperty]) -> Vec<String> {
    let mut described = Vec::new();
    for property in properties {
        if property.name.namespace != EXTENSION_URI || property.name.local != "schemas" {
            continue;
        }
        for schema in property.value.array().unwrap_or_default() {
            if let Some(field) = schema.field(SCHEMA_URI, "namespaceURI")
                && let Some(uri) = field.value.text()
            {
                described.push(uri.trim().to_owned());
            }
        }
    }
    described
}

/// ISO 19005-2 section 6.6.2.3.2.
///
/// A property no predefined schema defines needs an extension schema describing it —
/// [`needs_a_description`] says which those are — and the subclause says where that description
/// may be: in the stream the property is in, or in
/// the catalog's, whose schemas every stream inherits. So the catalog's packet is read once and
/// its descriptions carried into every stream.
///
/// A property in no namespace at all is passed over: the packet has not named a schema for it,
/// and neither can this row.
fn extension_schemas_embedded(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let catalog = catalog_detail(document);
    let inherited = catalog.as_deref().map_or_default(described_schemas);
    let inherited_names = catalog.as_deref().map_or_default(described_properties);
    for_each_packet(exam, |id, properties| {
        let mut described = inherited.clone();
        described.extend(described_schemas(properties));
        let mut named = inherited_names.clone();
        named.extend(described_properties(properties));
        for property in properties {
            if !needs_a_description(property, &named) {
                continue;
            }
            let namespace = &property.name.namespace;
            let complaint = match predefined(namespace) {
                Some(schema) => format!(
                    "the packet states {}, which the {} schema of the XMP Specification of \
                     September 2005 does not define, and no extension schema in this stream or \
                     the catalog's describes it",
                    spelled(property),
                    schema.name
                ),
                None if described.iter().any(|uri| uri == namespace) => format!(
                    "the packet states {}, which the extension schema describing {namespace} \
                     does not list among its properties",
                    spelled(property)
                ),
                None => format!(
                    "the packet states {}, whose schema {namespace} is neither predefined nor \
                     described by an extension schema in this stream or the catalog's",
                    spelled(property)
                ),
            };
            findings.record(Where::object(id).named(spelled(property)), complaint);
        }
    });
}

/// The catalog's packet, read with its structure fields.
fn catalog_detail(document: &Document) -> Option<Vec<XmpProperty>> {
    let catalog = document.catalog().ok()?;
    let stream = document.get_key(&catalog, "Metadata");
    let bytes = document.decoded_stream_data(stream.as_stream()?)?;
    Xmp::parse_detail(&bytes).ok()
}

/// One of ISO 19005-2 section 6.6.2.3.3's four value types, as its table defines it.
struct ValueType {
    /// The field namespace URI the table gives it.
    uri: &'static str,
    /// The prefix the table *requires* — section 6.6.2.2 makes a prefix meaningless except where
    /// one is identified as required, and each of these four tables identifies one.
    prefix: &'static str,
    /// What to call it in a finding.
    name: &'static str,
    /// Every field the table describes, all of which section 6.6.2.3.2 requires to be present.
    fields: &'static [&'static str],
    /// The fields of that list a validator allows to be absent, and why they are allowed.
    ///
    /// Two of them, and both come from PDF Association `TechNote 0010`'s item A029, where the
    /// ISO working group resolved that parts 1 to 3 are read as if a schema describing no custom
    /// value types may omit `pdfaSchema:valueType`, and a value type describing no structured
    /// fields may omit `pdfaType:field` — a validator allowing each absence and treating it as
    /// an empty array. `crate::clarification` carries the record and the report cites it.
    ///
    /// It is a field of the table rather than a branch in the predicate because the exemption is
    /// a property of *which table* a structure is held to, which is what this type is.
    may_be_absent: &'static [&'static str],
    /// The fields the table types as a closed choice, each with the values the choice admits.
    ///
    /// A closed choice admits the values its vocabulary lists and no other (the XMP
    /// Specification's own meaning of the type), and the table's explanation is the vocabulary:
    /// Table 4 types `pdfaProperty:category` a closed choice of text and lists `internal` and
    /// `external`. It is the only closed choice the four tables state — Tables 4 and 6 type
    /// `valueType` an *open* choice — so the other three tables carry none (ADR 4813).
    closed: &'static [(&'static str, &'static [&'static str])],
}

/// Table 3, the Schema value type.
static SCHEMA_TYPE: ValueType = ValueType {
    uri: SCHEMA_URI,
    prefix: "pdfaSchema",
    name: "extension schema description",
    fields: &["schema", "namespaceURI", "prefix", "property", "valueType"],
    may_be_absent: &["valueType"],
    closed: &[],
};

/// Table 4, the Property value type.
static PROPERTY_TYPE: ValueType = ValueType {
    uri: PROPERTY_URI,
    prefix: "pdfaProperty",
    name: "extension schema property",
    fields: &["name", "valueType", "category", "description"],
    may_be_absent: &[],
    closed: &[("category", &["internal", "external"])],
};

/// Table 5, the `ValueType` value type.
static TYPE_TYPE: ValueType = ValueType {
    uri: TYPE_URI,
    prefix: "pdfaType",
    name: "extension schema value type",
    fields: &["type", "namespaceURI", "prefix", "description", "field"],
    may_be_absent: &["field"],
    closed: &[],
};

/// Table 6, the Field value type.
static FIELD_TYPE: ValueType = ValueType {
    uri: FIELD_URI,
    prefix: "pdfaField",
    name: "extension schema value type field",
    fields: &["name", "valueType", "description"],
    may_be_absent: &[],
    closed: &[],
};

/// ISO 19005-2 section 6.6.2.3.3, and the sentence of section 6.6.2.3.2 that binds it.
///
/// Section 6.6.2.3.2 requires every field described in each of section 6.6.2.3.3's tables to be
/// present in any extension schema container schema, and each of those tables names the prefix its
/// fields are required to be spelled with — which section 6.6.2.2 makes load-bearing by saying a
/// prefix means nothing *except* where one is identified as required.
///
/// **One of Table 3's five fields is exempt and one is not, and the difference is a document this
/// tree now holds.** `TechNote 0010`'s A029 records the ISO working group resolving that a schema
/// describing no custom value types may omit `pdfaSchema:valueType`, and a value type describing
/// no structured fields may omit `pdfaType:field`; each absence is allowed and read as an empty
/// array, which [`ValueType::may_be_absent`] implements. The resolution reaches those two field
/// names and no others — so a schema that describes no properties still has to state
/// `pdfaSchema:property`, on the sentence as published. That asymmetry is the clarification's own
/// and is why the corpus's two witnesses for this subclause are now ruled opposite ways
/// (`tests/corpus.rs`, `doc/adr/0931`).
///
/// **A field present is also held to the type its table gives it where that type is closed.**
/// Table 4 types `pdfaProperty:category` a closed choice and lists its two values, so a category
/// stating any other is a field the table does not describe; [`ValueType::closed`] carries the
/// list and [`closed_choice_fault`] the comparison (ADR 4813).
fn extension_schema_container_fields(exam: &Examination<'_>, findings: &mut Findings) {
    for_each_packet(exam, |id, properties| {
        for fault in container_faults(properties) {
            findings.record(Where::object(id).named(fault.named), fault.complaint);
        }
    });
}

/// One thing ISO 19005-2 section 6.6.2.3.3's four tables reject about a container's fields.
///
/// **The reading as a list rather than as a verdict**, [`MisusedProperty`]'s construction and for
/// its reason: a converter has to act on it, and what it may do turns on [`Self::misspelled`] —
/// the one fault of the four whose content is entirely in the file already.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContainerField {
    /// How a report names the place — the table's own prefix, and the field name.
    pub named: String,
    /// What the finding says about it, in the requirement's own words.
    pub complaint: String,
    /// Whether the field is *stated*, in the field namespace its table gives it, and spelled with
    /// another prefix.
    ///
    /// The distinction a converter turns on. A misspelling is a fact about the serialisation and
    /// nothing else: the namespace URI, the local name and the value are the producer's, and the
    /// prefix is what section 6.6.2.2 makes load-bearing here. Every other fault — a field absent,
    /// a structure that is not one, a bag that is not a bag — is content the file does not carry.
    pub misspelled: bool,
    /// The value of a closed choice the field means, where it states that value in other letter
    /// case.
    ///
    /// The other fault whose content is in the file. Table 4's two values differ in more than
    /// case, so a stated category that matches one of them with ASCII case set aside names that
    /// one and no other, and restating it moves letters and nothing the producer chose. A
    /// category matching neither — another word, an empty text, a structure — states no category
    /// the choice admits, which is content the file does not carry (ADR 4813).
    pub restated: Option<&'static str>,
}

impl ContainerField {
    /// Whether the fault is one the file already holds the answer to: a prefix to respell, or a
    /// closed choice's value to restate in its own letters.
    #[must_use]
    pub fn corrects_in_place(&self) -> bool {
        self.misspelled || self.restated.is_some()
    }
}

/// Every field of one packet's extension schema containers the four tables reject.
///
/// The population `extension_schema_container_fields` reports over, answered for one packet's
/// bytes so that a caller holding a metadata stream can ask without a document.
/// [`properties_outside_their_schema`]'s construction, for its reason, and with its behaviour on a
/// packet that does not parse: nothing, because that is a different requirement's finding.
///
/// **The value types are in the same reading** (ADR 4918): a property or a field whose `valueType`
/// names no type the clause admits is the finding of
/// `metadata/extension-property-value-types-are-defined` rather than of the container row, but it
/// is the same kind of fault for a converter — a description stating something the file does not
/// otherwise carry — and the one cut answers both, so the one reading a converter asks returns both
/// rows' faults.
#[must_use]
pub fn extension_container_fields(packet: &[u8]) -> Vec<ContainerField> {
    let Ok(properties) = Xmp::parse_detail(packet) else {
        return Vec::new();
    };
    let mut faults = container_faults(&properties);
    faults.extend(value_type_faults(&properties));
    faults
}

/// ISO 19005-2 section 6.6.2.3.3, the sentence below Table 4 and Table 6's explanation of
/// `pdfaField:valueType`.
///
/// The section says a property's value type is drawn from the XMP Specification or is a custom
/// value type defined within the extension schema, and Table 6 says the same of a structure's
/// field, inside the same extension schema as the field's description. Table 4 and Table 6 type
/// both fields an *open* choice, which is why the container row, which holds each table's closed
/// choices (ADR 4813), reads nothing of these two: an open choice admits values outside a list,
/// and the sentence is what draws its edge.
///
/// **What the XMP Specification defines** is read as [`value_type_is_defined`] says: its simple
/// and structured types by name ([`SIMPLE_TYPES`], [`STRUCTURE_TYPES`]), a language alternative,
/// and the forms the specification writes its own tables in from those — an array of them (`Bag`,
/// `Seq`, `Alt` and the item type), and a choice of one (`Open Choice of` or `Closed Choice of`
/// and the type). A custom type counts where **this** schema description's `pdfaSchema:valueType`
/// states a `pdfaType:type` of that name, which is the clause's "within the extension schema":
/// a type another description defines does not reach.
///
/// An absent `valueType` is the container row's finding (a field its table describes is left
/// out), so it is passed over here, and so is a value that is not one text, for the same reason.
/// Names compare as written: XMP names are case-sensitive, and no case-only witness exists to
/// argue a restatement from (ADR 4918).
fn extension_property_value_types_are_defined(exam: &Examination<'_>, findings: &mut Findings) {
    for_each_packet(exam, |id, properties| {
        for fault in value_type_faults(properties) {
            findings.record(Where::object(id).named(fault.named), fault.complaint);
        }
    });
}

/// Every `pdfaProperty:valueType` and `pdfaField:valueType` in one packet's containers naming a
/// value type neither the XMP Specification nor its own schema description defines.
fn value_type_faults(properties: &[XmpProperty]) -> Vec<ContainerField> {
    let mut faults = Vec::new();
    for property in properties {
        if property.name.namespace != EXTENSION_URI || property.name.local != "schemas" {
            continue;
        }
        for schema in property.value.array().unwrap_or_default() {
            undefined_value_types(schema, &mut faults);
        }
    }
    faults
}

/// One schema description's value types held to [`value_type_is_defined`], against the custom
/// types the same description defines.
fn undefined_value_types(schema: &Detail, faults: &mut Vec<ContainerField>) {
    let described = sequence(schema, SCHEMA_URI, "valueType");
    let own: Vec<String> = described
        .iter()
        .filter_map(|kind| text_field(kind, TYPE_URI, "type"))
        .collect();
    let mut held = |stated: Option<String>, prefix: &str, what: &str| {
        if let Some(stated) = stated
            && !value_type_is_defined(&stated, &own)
        {
            faults.push(ContainerField {
                named: format!("{prefix}:valueType"),
                complaint: format!(
                    "an {what} names the value type \"{stated}\", which neither the XMP \
                     Specification nor its own extension schema defines"
                ),
                misspelled: false,
                restated: None,
            });
        }
    };
    for property in sequence(schema, SCHEMA_URI, "property") {
        held(
            text_field(property, PROPERTY_URI, "valueType"),
            "pdfaProperty",
            PROPERTY_TYPE.name,
        );
    }
    for kind in described {
        for field in sequence(kind, TYPE_URI, "field") {
            held(
                text_field(field, FIELD_URI, "valueType"),
                "pdfaField",
                FIELD_TYPE.name,
            );
        }
    }
}

/// Whether a stated value type is one ISO 19005-2 section 6.6.2.3.3 admits: one the XMP
/// Specification defines, or one of `own`, the custom types the same schema description defines.
///
/// The specification's forms are taken off one at a time, in the order its tables write them —
/// an array's container first (`Bag Text`), then a choice's (`Closed Choice of Text`) — and the
/// name left is looked up. A bare `Open Choice` or `Closed Choice` is the `Choice` type itself
/// with its openness stated, and a choice is of a simple type, so a choice of a structure is not
/// one of the specification's forms.
fn value_type_is_defined(stated: &str, own: &[String]) -> bool {
    let stated = stated.trim();
    if stated == "Lang Alt" {
        return true;
    }
    let item = item_type(stated);
    if matches!(item, "Open Choice" | "Closed Choice") {
        return true;
    }
    if let Some(chosen) = ["Open Choice of ", "Closed Choice of "]
        .iter()
        .find_map(|choice| item.strip_prefix(choice))
    {
        return SIMPLE_TYPES.contains(&chosen.trim());
    }
    SIMPLE_TYPES.contains(&item)
        || STRUCTURE_TYPES.contains(&item)
        || own.iter().any(|name| name == item)
}

/// One custom value type an extension schema describes: where its fields live and what they are.
///
/// Built from ISO 19005-2 section 6.6.2.3.3's Table 5 — `pdfaType:type` names it,
/// `pdfaType:namespaceURI` is the namespace its fields are named in, and each item of
/// `pdfaType:field` is a Table 6 structure carrying one field's `pdfaField:name` and
/// `pdfaField:valueType`. A type stating no `pdfaType:field` describes no field at all, which is
/// `TechNote 0010`'s A029: the working group resolved that the absence is allowed and read as an
/// empty array.
#[derive(Clone)]
struct CustomType {
    /// `pdfaType:type`, the name a property's `pdfaProperty:valueType` selects it by.
    name: String,
    /// `pdfaType:namespaceURI`, the namespace a field of this type is named in.
    namespace: String,
    /// Each described field's `pdfaField:name` and `pdfaField:valueType`.
    fields: Vec<(String, String)>,
    /// Whether the description is complete enough to say what a field of this type *is*.
    ///
    /// **This is what keeps one fault from being reported twice.** A type stating no
    /// `pdfaType:namespaceURI`, or a `pdfaType:field` item stating no `pdfaField:name`, has left a
    /// field of section 6.6.2.3.3's own tables out — which is section 6.6.2.3.2's sentence and
    /// [`extension_schema_container_fields`]'s finding, and is a different fault from a packet
    /// contradicting a description it did write. Three of the four documents in the seven read
    /// corpora that reach this rule are of the first kind and the container row already fails each;
    /// only `6-6-2-3-3-t03-fail-b` is of the second, and it is the one this rule exists for.
    ///
    /// A type whose `pdfaType:field` is *absent altogether* is complete, and that is `TechNote
    /// 0010`'s A029 rather than an exception to this: the working group allowed the absence and
    /// read it as an empty array, so the type describes no field and says so.
    complete: bool,
    /// Which of [`Described::schemas`] defines it, which is where its fields' own types are
    /// looked up.
    described_by: usize,
}

/// One schema description: the properties and the value types it describes.
#[derive(Clone)]
struct DescribedSchema {
    /// `pdfaSchema:namespaceURI`, the namespace its properties are named in.
    namespace: String,
    /// Each described property's local name and stated value type.
    properties: Vec<(String, String)>,
    /// Every `pdfaSchema:valueType` item naming a type.
    types: Vec<CustomType>,
}

/// Every extension schema description one packet can see, as this rule reads them: the packet's
/// own, then those the catalog's packet passes down.
///
/// **The order is ISO 19005-2 section 6.6.2.3.2's.** Every stream inherits the catalog's
/// descriptions, and one a stream states itself may extend or replace what it inherits of the
/// same schema, so the first description of a property is the one in force (ADR 9654).
#[derive(Clone, Default)]
struct Described {
    /// The descriptions, the packet's own first.
    schemas: Vec<DescribedSchema>,
}

impl Described {
    /// What one packet's own properties describe, where there is a packet.
    fn of(properties: Option<&[XmpProperty]>) -> Self {
        let mut described = Self::default();
        if let Some(properties) = properties {
            describe(properties, &mut described);
        }
        described
    }

    /// What a packet of `properties` can see, `inherited` being what the catalog's describes.
    fn by(properties: &[XmpProperty], inherited: &Self) -> Self {
        let mut described = Self::of(Some(properties));
        let own = described.schemas.len();
        described
            .schemas
            .extend(inherited.schemas.iter().cloned().map(|mut schema| {
                for kind in &mut schema.types {
                    kind.described_by = kind.described_by.saturating_add(own);
                }
                schema
            }));
        described
    }

    /// [`Self::by`], the catalog's packet given as its bytes, where the caller holds one.
    fn by_packet(properties: &[XmpProperty], catalog: Option<&[u8]>) -> Self {
        let inherited = catalog.and_then(|bytes| Xmp::parse_detail(bytes).ok());
        Self::by(properties, &Self::of(inherited.as_deref()))
    }

    /// The value type one schema gives one of its properties, where a description names the
    /// property, and which of [`Self::schemas`] does.
    fn value_type_of(&self, namespace: &str, local: &str) -> Option<(&str, usize)> {
        self.schemas.iter().enumerate().find_map(|(by, schema)| {
            if schema.namespace != namespace {
                return None;
            }
            let (_, value_type) = schema.properties.iter().find(|(name, _)| name == local)?;
            Some((value_type.as_str(), by))
        })
    }

    /// The custom type that name selects from the schema description `by`.
    ///
    /// Section 6.6.2.3.3's Table 4 has a custom type defined within the extension schema whose
    /// property names it, so that schema's own is the one meant. Where it defines none of the
    /// name, [`extension_property_value_types_are_defined`] reports the description, and any
    /// other description's type is taken here rather than a second fault found in the value.
    fn custom(&self, name: &str, by: usize) -> Option<&CustomType> {
        let own = self.schemas.get(by).into_iter();
        own.chain(&self.schemas)
            .flat_map(|schema| &schema.types)
            .find(|kind| kind.name == name)
    }
}

/// Reads one packet's `pdfaExtension:schemas` into [`Described`], after what is there.
fn describe(properties: &[XmpProperty], into: &mut Described) {
    for property in properties {
        if property.name.namespace != EXTENSION_URI || property.name.local != "schemas" {
            continue;
        }
        for schema in property.value.array().unwrap_or_default() {
            let described_by = into.schemas.len();
            let mut read = DescribedSchema {
                namespace: text_field(schema, SCHEMA_URI, "namespaceURI").unwrap_or_default(),
                properties: Vec::new(),
                types: Vec::new(),
            };
            for described in sequence(schema, SCHEMA_URI, "property") {
                if let Some(name) = text_field(described, PROPERTY_URI, "name")
                    && let Some(value_type) = text_field(described, PROPERTY_URI, "valueType")
                {
                    read.properties.push((name, value_type));
                }
            }
            for described in sequence(schema, SCHEMA_URI, "valueType") {
                let Some(name) = text_field(described, TYPE_URI, "type") else {
                    continue;
                };
                let stated = sequence(described, TYPE_URI, "field");
                let fields: Vec<(String, String)> = stated
                    .iter()
                    .filter_map(|field| {
                        Some((
                            text_field(field, FIELD_URI, "name")?,
                            text_field(field, FIELD_URI, "valueType").unwrap_or_default(),
                        ))
                    })
                    .collect();
                let namespace = text_field(described, TYPE_URI, "namespaceURI").unwrap_or_default();
                read.types.push(CustomType {
                    complete: !namespace.is_empty() && fields.len() == stated.len(),
                    name,
                    namespace,
                    fields,
                    described_by,
                });
            }
            into.schemas.push(read);
        }
    }
}

/// One field of a structure, as trimmed text, where that field is a simple value.
fn text_field(structure: &Detail, uri: &str, local: &str) -> Option<String> {
    structure
        .field(uri, local)
        .and_then(|field| field.value.text())
        .map(|text| text.trim().to_owned())
}

/// The type name a stated value type selects, with a container token taken off the front.
///
/// The XMP Specification writes a container-valued property's type as the container's name and
/// then the item's — `Bag Schema` is how ISO 19005-2's own Table 2 states one — so a property
/// whose items are a custom structure states two words and the second is the type.
fn item_type(value_type: &str) -> &str {
    for container in ["Bag", "Seq", "Alt"] {
        if let Some(rest) = value_type.strip_prefix(container)
            && rest.starts_with(char::is_whitespace)
        {
            return rest.trim();
        }
    }
    value_type
}

/// How deep a structure is followed before this rule stops asking.
///
/// A field of a custom type may itself be of a custom type (Table 6's `pdfaField:valueType`), so
/// the walk recurses — and a description whose types name one another in a circle would recurse
/// for ever. Eight is past anything a schema description plausibly nests, and the walk stops
/// there rather than reporting, which under-reports in the direction this rule under-reports
/// everywhere else.
const DESCRIPTION_DEPTH: usize = 8;

/// ISO 19005-2 section 6.6.2.3.1, the half of it that reaches inside a structure.
///
/// The subclause requires every property specified in XMP form to use a predefined schema or an
/// extension schema complying with section 6.6.2.3.2, and [`properties_use_known_schemas`] states
/// what *using* one means: more than borrowing a namespace — a property the schema gives a value
/// type has to carry a value of that type. That row judges the predefined half, and
/// [`extension_schemas_embedded`] judges whether a namespace is described at all; between them
/// they never look inside a structure, and an extension schema's value type is precisely a
/// statement about what is inside one.
///
/// **What it asks, in the narrowest form it can be asked.** Where a packet describes a property,
/// gives it a value type its own description defines, and then states a structure for that
/// property, every field of the structure has to be one the value type lists: named in the
/// namespace `pdfaType:namespaceURI` gives it, with a local name some `pdfaField:name` states. A
/// field outside that list is a property in a namespace nothing has described — a value type's
/// field namespace is legitimised by the description and by nothing else, and Table 6 is the whole
/// of what a description says about it.
///
/// **Every other shape is passed over, each for a reason rather than for convenience.** A property
/// whose namespace no description owns is [`extension_schemas_embedded`]'s finding; a property no
/// schema describes is a question this row does not ask; a value type no description defines is
/// [`extension_property_value_types_are_defined`]'s finding (ADR 4918); a value type whose own
/// description is short of a field of Table 5 or Table 6 is [`extension_schema_container_fields`]'s
/// finding ([`CustomType::complete`]); a value that is not a structure states no fields. So a
/// packet reaches this finding only by describing a type whole and then contradicting its own
/// description.
///
/// **The witness is `6-6-2-3-3-t03-fail-b`**, whose value type states no `pdfaType:field` and
/// whose one property then carries `cvt:field1`. A029 is why the absent entry is not itself the
/// fault — the working group allowed it and read it as an empty array — and the empty array is
/// what this row then holds the packet to. Until this row existed that document was the corpus
/// comparison's one `missed`.
fn extension_schema_structure_fields(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let inherited = Described::of(catalog_detail(document).as_deref());
    for_each_packet(exam, |id, properties| {
        let described = Described::by(properties, &inherited);
        for property in properties {
            let Some((value_type, by)) =
                described.value_type_of(&property.name.namespace, &property.name.local)
            else {
                continue;
            };
            let Some(kind) = described.custom(item_type(value_type), by) else {
                continue;
            };
            let place = spelled(property);
            judge_structures(&property.value, kind, &described, 0, &mut |kind, field| {
                findings.record(
                    Where::object(id).named(place.clone()),
                    format!(
                        "the packet states a {} field for a property of the extension schema \
                         value type {}, which describes {}",
                        spelled(field),
                        kind.name,
                        describes(kind)
                    ),
                );
            });
        }
    });
}

/// Holds every structure one value reaches to the value type that value is declared to be.
///
/// A container's items are of the property's item type, so an array is walked through; a
/// structure is judged; anything else is a value that states no field. An `rdf:Alt` is not walked
/// — `Detail::array` is `Seq` and `Bag` — which under-reports a shape the XMP Specification
/// defines for language alternatives of text rather than for structures.
fn judge_structures(
    value: &Detail,
    kind: &CustomType,
    described: &Described,
    depth: usize,
    report: &mut impl FnMut(&CustomType, &XmpProperty),
) {
    if depth >= DESCRIPTION_DEPTH || !kind.complete {
        return;
    }
    if let Some(items) = value.array() {
        for item in items {
            judge_structures(item, kind, described, depth.saturating_add(1), report);
        }
        return;
    }
    let Some(fields) = value.fields() else {
        return;
    };
    for field in fields {
        let stated = (field.name.namespace == kind.namespace)
            .then(|| {
                kind.fields
                    .iter()
                    .find(|(name, _)| *name == field.name.local)
            })
            .flatten();
        let Some((_, field_type)) = stated else {
            report(kind, field);
            continue;
        };
        // Table 6: a field's own value type may be another custom type of the same description,
        // and a structure stated for such a field is that type's rather than this one's.
        if let Some(inner) = described.custom(item_type(field_type), kind.described_by) {
            judge_structures(
                &field.value,
                inner,
                described,
                depth.saturating_add(1),
                report,
            );
        }
    }
}

/// One structure field a packet states and its value type does not describe.
///
/// **The same reading as `extension_schema_structure_fields`, as a population rather than as a
/// verdict**, for `doc/adr/1234`'s reason: a findings list is capped where a packet's structures
/// are not, so a converter describing the fields off findings would half-edit a packet holding
/// more of them than the bound keeps. Every field here is one that row reports, and no other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndescribedField {
    /// The value type's `pdfaType:type`, the name the property's description selects it by.
    pub type_name: String,
    /// The value type's `pdfaType:namespaceURI`, the namespace its fields are named in.
    pub type_namespace: String,
    /// The namespace URI the packet names the field in.
    pub namespace: String,
    /// The field's local name, which a `pdfaField:name` describing it would state.
    pub local: String,
    /// The XMP value type the field's own serialisation shows, where it shows one.
    ///
    /// `None` for a structured value, for [`UndescribedProperty::value_type`]'s reason.
    pub value_type: Option<&'static str>,
}

/// Every structure field one packet states that its own value type does not describe.
///
/// `described` is the catalog's own packet where the caller holds one: ISO 19005-2 section
/// 6.6.2.3.2 lets every stream inherit the catalog's descriptions, and the row reads the two
/// together in the same way. A packet that does not parse yields nothing, as
/// [`undescribed_schemas`] does. Listed once per value type and field name, in the order stated.
#[must_use]
pub fn undescribed_fields(packet: &[u8], described: Option<&[u8]>) -> Vec<UndescribedField> {
    let Ok(properties) = Xmp::parse_detail(packet) else {
        return Vec::new();
    };
    let known = Described::by_packet(&properties, described);
    let mut out: Vec<UndescribedField> = Vec::new();
    for property in &properties {
        let Some((value_type, by)) =
            known.value_type_of(&property.name.namespace, &property.name.local)
        else {
            continue;
        };
        let Some(kind) = known.custom(item_type(value_type), by) else {
            continue;
        };
        judge_structures(&property.value, kind, &known, 0, &mut |kind, field| {
            let found = UndescribedField {
                type_name: kind.name.clone(),
                type_namespace: kind.namespace.clone(),
                namespace: field.name.namespace.clone(),
                local: field.name.local.clone(),
                value_type: serialised_value_type(&field.value),
            };
            let listed = out.iter().any(|stated| {
                stated.type_name == found.type_name
                    && stated.namespace == found.namespace
                    && stated.local == found.local
            });
            if !listed {
                out.push(found);
            }
        });
    }
    out
}

/// What a value type describes, for a finding that has to say what the alternative was.
fn describes(kind: &CustomType) -> String {
    if kind.fields.is_empty() {
        return "no field at all".to_owned();
    }
    let names: Vec<&str> = kind.fields.iter().map(|(name, _)| name.as_str()).collect();
    format!("{} in {}", names.join(", "), kind.namespace)
}

/// The namespace and required prefix of section 6.6.2.3.3's container schema and of each of its four
/// value types.
///
/// The tables' own, stated once: `SCHEMA_TYPE` and the three beside it are what a finding is
/// written from, and this is the same four pairs in the shape a writer that respells a packet
/// takes them in.
pub const REQUIRED_PREFIXES: [(&str, &str); 5] = [
    (EXTENSION_URI, EXTENSION_PREFIX),
    (SCHEMA_URI, SCHEMA_TYPE.prefix),
    (PROPERTY_URI, PROPERTY_TYPE.prefix),
    (TYPE_URI, TYPE_TYPE.prefix),
    (FIELD_URI, FIELD_TYPE.prefix),
];

/// One packet's containers held to the four tables, as a list of faults.
fn container_faults(properties: &[XmpProperty]) -> Vec<ContainerField> {
    let mut faults = Vec::new();
    for property in properties {
        if property.name.namespace != EXTENSION_URI || property.name.local != "schemas" {
            continue;
        }
        // Section 6.6.2.3.3 names `pdfaExtension` as the container's required prefix, which
        // section 6.6.2.2 makes load-bearing; the namespace, the name and the bag are the
        // producer's, so the fault is a misspelling a writer can correct (ADR 5853).
        if property.prefix != EXTENSION_PREFIX {
            faults.push(ContainerField {
                named: format!("{EXTENSION_PREFIX}:schemas"),
                complaint: format!(
                    "the extension schema container is spelled with the prefix {} where section \
                     6.6.2.3.3 requires {EXTENSION_PREFIX}",
                    short(&property.prefix)
                ),
                misspelled: true,
                restated: None,
            });
        }
        let Some(schemas) = property.value.array() else {
            faults.push(ContainerField {
                named: "pdfaExtension:schemas".to_owned(),
                complaint: format!(
                    "the extension schema container states {} where Table 2 gives it a bag of \
                     schema descriptions",
                    shaped(&property.value)
                ),
                misspelled: false,
                restated: None,
            });
            continue;
        };
        // Table 2 types the container a bag; an ordered array holds the same descriptions under
        // a shape the table does not give it (ADR 5853).
        if !matches!(property.value, Detail::Bag(_)) {
            faults.push(ContainerField {
                named: format!("{EXTENSION_PREFIX}:schemas"),
                complaint: format!(
                    "the extension schema container states {} where Table 2 gives it a bag of \
                     schema descriptions",
                    shaped(&property.value)
                ),
                misspelled: false,
                restated: None,
            });
        }
        for schema in schemas {
            check_schema(schema, &mut faults);
        }
    }
    faults
}

/// One schema description held to section 6.6.2.3.3's four tables: Table 2's own fields, every
/// property it describes against Table 4, and every value type against Tables 5 and 6.
fn check_schema(schema: &Detail, faults: &mut Vec<ContainerField>) {
    check_value_type(schema, &SCHEMA_TYPE, faults);
    check_sequence(schema, &SCHEMA_TYPE, "property", &PROPERTY_TYPE, faults);
    check_ordered(schema, &SCHEMA_TYPE, "valueType", faults);
    for value_type in sequence(schema, SCHEMA_URI, "valueType") {
        check_value_type(value_type, &TYPE_TYPE, faults);
        check_sequence(value_type, &TYPE_TYPE, "field", &FIELD_TYPE, faults);
    }
}

/// The positions, in the container's bag, of the schema descriptions that leave out content the
/// file does not carry — every fault of [`extension_container_fields`] other than a misspelling,
/// read one description at a time.
///
/// `None` where the answer is not one list: a packet that does not parse, one stating no
/// container or more than one, or a container whose value is not the bag of descriptions Table 2
/// gives it. A converter cutting the incomplete descriptions out of one container needs to know
/// which items of *that* bag they are, and each of those shapes leaves it unable to say.
#[must_use]
pub fn incomplete_schema_descriptions(packet: &[u8]) -> Option<Vec<usize>> {
    let properties = Xmp::parse_detail(packet).ok()?;
    let mut containers = properties.iter().filter(|property| {
        property.name.namespace == EXTENSION_URI && property.name.local == "schemas"
    });
    let container = containers.next()?;
    if containers.next().is_some() {
        return None;
    }
    let schemas = container.value.array()?;
    Some(
        schemas
            .iter()
            .enumerate()
            .filter(|(_, schema)| {
                let mut faults = Vec::new();
                check_schema(schema, &mut faults);
                undefined_value_types(schema, &mut faults);
                faults.iter().any(|fault| !fault.corrects_in_place())
            })
            .map(|(position, _)| position)
            .collect(),
    )
}

/// The items of one field of a structure, where that field is an array.
fn sequence<'a>(structure: &'a Detail, uri: &str, local: &str) -> &'a [Detail] {
    structure
        .field(uri, local)
        .and_then(|field| field.value.array())
        .unwrap_or_default()
}

/// One list of a description held to the ordered array Tables 3 and 5 type it as: a bag states no
/// order, and any other value describes nothing (ADR 9654). A list left out is
/// [`check_value_type`]'s question.
fn check_ordered(
    structure: &Detail,
    holder: &ValueType,
    local: &str,
    faults: &mut Vec<ContainerField>,
) {
    let Some(list) = structure.field(holder.uri, local) else {
        return;
    };
    if !matches!(unqualified(&list.value), Detail::Seq(_)) {
        faults.push(ContainerField {
            named: format!("{}:{local}", holder.prefix),
            complaint: format!(
                "an {} states {} for {}:{local}, which its table gives as an ordered array",
                holder.name,
                shaped(&list.value),
                holder.prefix
            ),
            misspelled: false,
            restated: None,
        });
    }
}

/// One list of a description held to its form, and every item of it to a value type's table.
fn check_sequence(
    structure: &Detail,
    holder: &ValueType,
    local: &str,
    expected: &ValueType,
    faults: &mut Vec<ContainerField>,
) {
    check_ordered(structure, holder, local, faults);
    for item in sequence(structure, holder.uri, local) {
        check_value_type(item, expected, faults);
    }
}

/// One structure held to the table that defines it: every field present, spelled with the
/// prefix the table requires.
fn check_value_type(structure: &Detail, expected: &ValueType, faults: &mut Vec<ContainerField>) {
    let place = |name: &str| format!("{}:{name}", expected.prefix);
    let Some(fields) = structure.fields() else {
        faults.push(ContainerField {
            named: expected.name.to_owned(),
            complaint: format!(
                "an {} is {} where section 6.6.2.3.3 defines it as a structure",
                expected.name,
                shaped(structure)
            ),
            misspelled: false,
            restated: None,
        });
        return;
    };
    for wanted in expected.fields {
        let stated = fields
            .iter()
            .find(|field| field.name.namespace == expected.uri && field.name.local == *wanted);
        match stated {
            None if expected.may_be_absent.contains(wanted) => {}
            None => faults.push(ContainerField {
                named: place(wanted),
                complaint: format!(
                    "an {} states no {}:{wanted}, which its table describes",
                    expected.name, expected.prefix
                ),
                misspelled: false,
                restated: None,
            }),
            Some(field) if field.prefix != expected.prefix => faults.push(ContainerField {
                named: place(wanted),
                complaint: format!(
                    "an {} spells {wanted} with the prefix {}, where its table requires {}",
                    expected.name, field.prefix, expected.prefix
                ),
                misspelled: true,
                restated: None,
            }),
            Some(_) => {}
        }
    }
    for (wanted, values) in expected.closed {
        let Some(field) = fields
            .iter()
            .find(|field| field.name.namespace == expected.uri && field.name.local == *wanted)
        else {
            continue;
        };
        if let Some(fault) = closed_choice_fault(expected, wanted, values, &field.value) {
            faults.push(fault);
        }
    }
}

/// What one closed-choice field states against the values its table lists, where that is not
/// one of them.
///
/// A value differing from one listed value in ASCII letter case alone is that value, restated;
/// anything else names no value the choice admits (ADR 4813). The comparison is of the value as
/// this crate's reader reads it, and XMP text is case-sensitive, so `Internal` is not the listed
/// word; no other difference is guessed at.
fn closed_choice_fault(
    expected: &ValueType,
    wanted: &str,
    values: &[&'static str],
    stated: &Detail,
) -> Option<ContainerField> {
    let named = format!("{}:{wanted}", expected.prefix);
    let listed = values.join(" or ");
    let Some(text) = stated.text() else {
        return Some(ContainerField {
            named,
            complaint: format!(
                "an {} states {} for {}:{wanted}, a closed choice of {listed}",
                expected.name,
                shaped(stated),
                expected.prefix
            ),
            misspelled: false,
            restated: None,
        });
    };
    if values.contains(&text) {
        return None;
    }
    let meant = values
        .iter()
        .copied()
        .find(|value| value.eq_ignore_ascii_case(text));
    Some(ContainerField {
        named,
        complaint: format!(
            "an {} states {}:{wanted} as \"{text}\", where its table closes the choice to {listed}",
            expected.name, expected.prefix
        ),
        misspelled: false,
        restated: meant,
    })
}

/// The XMP Media Management namespace, whose `History` property records the actions.
///
/// ISO 19005-2 Table 1 and ISO 19005-4 Table 1 both bind it to the `xmpMM` prefix, and both
/// Section 6.6.6 and section 6.7.5 name the property by that prefix.
const MEDIA_MANAGEMENT_URI: &str = "http://ns.adobe.com/xap/1.0/mm/";

/// The field namespace of the XMP Specification's `ResourceEvent` value type.
///
/// **Where this comes from.** ISO 19005-2 section 6.6.6 and ISO 19005-4 section 6.7.5 name the
/// fields — `action`, `parameters`, `when` — and name no namespace for them, because the structure
/// they are fields of is the XMP Specification's: `xmpMM:History` is a sequence of `ResourceEvent`
/// structures, and that value type is where the field names are defined. That specification is the
/// same one [`PREDEFINED`] is read from, for the same reason and on the same terms — ISO 19005-2
/// lists it in its bibliography with a public address — so this is a primary source already in use
/// here rather than a new one, and `doc/questions/A20`'s prohibition on checking from a secondary
/// source is not engaged.
const RESOURCE_EVENT_URI: &str = "http://ns.adobe.com/xap/1.0/sType/ResourceEvent#";

/// The prefix the XMP Specification uses for [`RESOURCE_EVENT_URI`], for a finding to print.
///
/// **Not a required prefix and not treated as one**: the lookup is by namespace URI, as section
/// 6.6.2.2 and section 6.7.2.2 require of every prefix neither part identifies as required. This is
/// here only so that a message names the field the way the reader's packet spells it.
const RESOURCE_EVENT_PREFIX: &str = "stEvt";

/// Every action the catalog's packet records, as ISO 19005-2 section 6.6.6 and ISO 19005-4 section
/// 6.7.5 mean the phrase: one item of `xmpMM:History`.
///
/// **The catalog's packet and no other.** Both subclauses say the property is inside the metadata
/// stream that is the value of the `Metadata` entry in the document catalog dictionary, so a
/// history in a page's or a font's stream is not what either clause is about.
///
/// A `History` that is not an array is passed over here: what shape the property takes is
/// [`properties_use_known_schemas`]'s row, which holds it to the XMP Specification's `seq`, and
/// reporting the same fault under two requirements would make a report state it twice.
fn for_each_recorded_action(document: &Document, visit: impl FnMut(usize, &Detail)) {
    let Some(properties) = catalog_detail(document) else {
        return;
    };
    recorded_actions_in(&properties, visit);
}

/// [`for_each_recorded_action`]'s walk over one packet's properties, ordinals counted from one
/// across every `xmpMM:History` the packet states.
fn recorded_actions_in(properties: &[XmpProperty], mut visit: impl FnMut(usize, &Detail)) {
    let mut ordinal = 0usize;
    for property in properties.iter().filter(|property| is_history(property)) {
        for action in property.value.array().unwrap_or_default() {
            ordinal = ordinal.saturating_add(1);
            visit(ordinal, action);
        }
    }
}

/// Whether a property is `xmpMM:History`, by namespace and local name and never by prefix.
fn is_history(property: &XmpProperty) -> bool {
    property.name.namespace == MEDIA_MANAGEMENT_URI && property.name.local == "History"
}

/// ISO 19005-2 section 6.6.5, ISO 19005-4 section 6.7.4: a revision that adds an `xmpMM:History`
/// entry moves the changing half of the trailer's `ID`.
///
/// Both subclauses state it in one conditional sentence, and both halves of it are about two
/// revisions of one file: the condition is that an entry was *added* — the history after the
/// update holds one the history before it did not — and the obligation is that the second string
/// of `ID`, which section 6.1.3 of each part sends to ISO 32000-2 §14.4, is then not the one the
/// earlier revision stated. ISO 32000-2 §7.5.6's incremental update keeps every earlier revision in
/// the file, and [`Document::each_revision`] reads each one through the table it had, so both
/// revisions' packets and trailers are read with the accessors every other row uses (ADR 5581).
///
/// **Three cases state nothing, and each is passed over rather than failed.**
///
/// - A revision with no catalog is not a document anybody could open at its `%%EOF`, so it has no
///   history to compare. The walk meets one in every linearised file: Annex F makes the first-page
///   section an update over the main one, whose trailer F.3.11 leaves stating `Size` alone.
/// - A revision whose `ID` is not two entries is section 6.1.3's row to report, and a missing
///   earlier identifier that the update then states has been modified rather than kept.
/// - A history that is not a sequence is [`properties_use_known_schemas`]'s to report, through
///   [`for_each_recorded_action`].
///
/// **Why part 2's sentence is not outside validation with section 6.6.6.** `TechNote 0010`'s A021
/// names section 6.6.6 as the subclause it pertains to and resolves that requirements *on the
/// `xmpMM:History` property* are the writing application's. This sentence requires nothing of the
/// property: it reads the property to decide whether a requirement on the trailer binds, and
/// section 6.6.5 is not among the subclauses A021 names.
fn file_identifier_changes_with_history(exam: &Examination<'_>, findings: &mut Findings) {
    identifier_kept_where_history_grew(exam.document, findings, &mut |revision| {
        let mut history = Vec::new();
        for_each_recorded_action(revision, |_, action| history.push(action.clone()));
        history
    });
}

/// The body of [`file_identifier_changes_with_history`], with the read of one revision's history
/// handed in so that a test can count how many revisions it costs.
///
/// **The identifier is read first, because the obligation is the cheap half.** The sentence is an
/// implication — an entry added *then* the changing identifier modified — so an update that moved
/// the identifier satisfies it whatever its history says, and only a pair of revisions stating the
/// same changing identifier can fail it. Each trailer's `ID` is in the cross-reference walk
/// itself, while each history is a catalog and a packet read through a revision's empty object
/// caches: 0.5 s on a 65 563-object file whose catalog sits in an object stream (ADR 6037). So the
/// first walk reads no object, and a file of one revision, or one whose every update moved the
/// identifier, is answered by it.
///
/// **The second walk is the comparison as it always was**, run only where two revisions that name
/// a catalog state identifiers that could be equal. The superset is deliberate: a revision whose
/// `Root` names no dictionary is passed over, which pairs its neighbours, so the first walk asks
/// of *any* two catalog-naming revisions rather than of consecutive ones, and an identifier stated
/// by reference counts as possibly equal to every other. Each revision's history is read at most
/// once and carried forward, so a revision is never read again for the pair it closes.
fn identifier_kept_where_history_grew(
    document: &Document,
    findings: &mut Findings,
    read_history: &mut impl FnMut(&Document) -> Vec<Detail>,
) {
    let mut stated: Vec<StatedIdentifier> = Vec::new();
    document.each_revision(|revision| {
        if revision.trailer().get("Root").is_some() {
            stated.push(StatedIdentifier::of(revision));
        }
    });
    let may_be_kept = stated
        .iter()
        .enumerate()
        .any(|(later, now)| stated[..later].iter().any(|was| was.may_equal(now)));
    if !may_be_kept {
        return;
    }
    let mut previous: Option<(Vec<Detail>, Option<Object>)> = None;
    let mut ordinal = 0usize;
    document.each_revision(|revision| {
        ordinal = ordinal.saturating_add(1);
        if revision.catalog().is_err() {
            return;
        }
        let history = read_history(revision);
        let changing = changing_identifier(revision);
        if let Some((earlier_history, earlier_changing)) = &previous
            && adds_an_entry(earlier_history, &history)
            && let (Some(was), Some(now)) = (earlier_changing, &changing)
            && was == now
        {
            findings.record(
                Where::file().named("ID"),
                format!(
                    "revision {ordinal} of the file adds an xmpMM:History entry and states the \
                     same changing identifier, the second string of the trailer's ID, as the \
                     revision before it"
                ),
            );
        }
        previous = Some((history, changing));
    });
}

/// The second string of a revision's two-entry trailer `ID`, resolved through that revision.
fn changing_identifier(revision: &Document) -> Option<Object> {
    revision
        .resolve(revision.trailer().get("ID")?)
        .as_array()
        .filter(|parts| parts.len() == 2)
        .and_then(|parts| parts.get(1))
        .map(|part| revision.resolve(part))
}

/// What one catalog-naming revision's trailer states of the changing identifier, read without
/// fetching an object.
enum StatedIdentifier {
    /// No two-entry `ID`: nothing to compare, so equal to nothing.
    Absent,
    /// A direct second string, compared as it stands.
    Direct(Object),
    /// An `ID`, or its second entry, stated by reference, which only a read could compare, so it
    /// may equal any identifier.
    ByReference,
}

impl StatedIdentifier {
    fn of(revision: &Document) -> Self {
        let stated = revision.trailer().get("ID");
        if matches!(stated, Some(Object::Reference(_))) {
            return Self::ByReference;
        }
        match stated
            .and_then(Object::as_array)
            .filter(|parts| parts.len() == 2)
            .and_then(|parts| parts.get(1))
        {
            None => Self::Absent,
            Some(Object::Reference(_)) => Self::ByReference,
            Some(part) => Self::Direct(part.clone()),
        }
    }

    /// Whether the two could be the same identifier once read.
    fn may_equal(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Absent, _) | (_, Self::Absent) => false,
            (Self::Direct(one), Self::Direct(two)) => one == two,
            (Self::ByReference, _) | (_, Self::ByReference) => true,
        }
    }
}

/// Whether `after` holds an entry `before` does not, each entry of `before` matching one of
/// `after` at most once.
///
/// Matched as a multiset rather than by length or by position: an update that removes one entry
/// and adds another has added one, and one that reorders the sequence has added none.
fn adds_an_entry(before: &[Detail], after: &[Detail]) -> bool {
    let mut unmatched: Vec<&Detail> = before.iter().collect();
    after.iter().any(
        |entry| match unmatched.iter().position(|earlier| *earlier == entry) {
            Some(at) => {
                unmatched.swap_remove(at);
                false
            }
            None => true,
        },
    )
}

/// Every action recorded in the history states the fields the part requires of it.
///
/// **This used to be the shared body of two rows and is now part 4's alone.** Part 2's row is a
/// [`Check::OutsideValidation`] on `TechNote 0010`'s A021, so the list is no longer a parameter
/// that varies by part; it stays a parameter because the caller reads better for naming the two
/// fields it is about, and because a part that added a third would add it there.
fn recorded_action_fields(document: &Document, findings: &mut Findings, required: &[&str]) {
    for_each_recorded_action(document, |ordinal, action| {
        for (named, said) in action_faults(ordinal, action, required) {
            findings.record(Where::file().named(named), said);
        }
    });
}

/// What one recorded action leaves out of the fields `required` names: for each fault, the name a
/// finding is placed at and its sentence. Empty where the action states every one.
///
/// **One reading for the row and for a converter** ([`incomplete_history_entries`]), so that an
/// entry a converter cuts is exactly an entry the row faults, and no other.
fn action_faults(ordinal: usize, action: &Detail, required: &[&str]) -> Vec<(String, String)> {
    let Some(fields) = action.fields() else {
        return vec![(
            "xmpMM:History".to_owned(),
            format!(
                "history entry {ordinal} is {} where a recorded action is a structure of fields",
                shaped(action)
            ),
        )];
    };
    required
        .iter()
        .filter(|wanted| {
            !fields.iter().any(|field| {
                field.name.namespace == RESOURCE_EVENT_URI && field.name.local == **wanted
            })
        })
        .map(|wanted| {
            (
                format!("{RESOURCE_EVENT_PREFIX}:{wanted}"),
                format!(
                    "history entry {ordinal} specifies no {wanted} field, which the subclause \
                     requires of each recorded action"
                ),
            )
        })
        .collect()
}

/// The two fields ISO 19005-4 section 6.7.5 requires of each recorded action.
const PART_FOUR_ACTION_FIELDS: [&str; 2] = ["action", "when"];

/// One recorded action of a packet's `xmpMM:History` that ISO 19005-4 section 6.7.5 faults.
///
/// **The reading as a list rather than as a verdict**, for [`MisusedProperty`]'s reason: a
/// converter has to act on it, and the route `doc/adr/7471` leaves open is removing the entry,
/// since completing it would write down a provenance nobody has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncompleteAction {
    /// The entry's place in the history's array, counted from zero in the order the packet writes
    /// the items — the position `pdf_model::xmp::remove_items` takes.
    pub position: usize,
    /// What the entry states, each field as `prefix:name` and its text, for a report to print.
    pub stated: String,
    /// The row's own finding sentences for the entry, joined.
    pub because: String,
}

/// Every recorded action of one packet's `xmpMM:History` that ISO 19005-4 section 6.7.5's row
/// faults, read as `metadata/provenance-recorded-action-fields-four` reads the catalog's packet.
///
/// **Nothing where the packet does not parse, and nothing where it states the property more than
/// once**: a position names an item of one array, and a packet writing two histories has no one
/// array the positions count in, so a caller is told there is nothing it can cut rather than given
/// positions into the wrong one. An empty list is a packet whose history the row passes.
#[must_use]
pub fn incomplete_history_entries(packet: &[u8]) -> Option<Vec<IncompleteAction>> {
    let properties = Xmp::parse_detail(packet).ok()?;
    if properties
        .iter()
        .filter(|property| is_history(property))
        .count()
        > 1
    {
        return None;
    }
    let mut incomplete = Vec::new();
    recorded_actions_in(&properties, |ordinal, action| {
        let faults = action_faults(ordinal, action, &PART_FOUR_ACTION_FIELDS);
        if faults.is_empty() {
            return;
        }
        incomplete.push(IncompleteAction {
            position: ordinal.saturating_sub(1),
            stated: stated_fields(action),
            because: faults
                .into_iter()
                .map(|(_, said)| said)
                .collect::<Vec<_>>()
                .join("; "),
        });
    });
    Some(incomplete)
}

/// A recorded action's fields as a report prints them: `prefix:name text`, separated by commas,
/// and the action's shape where it is not a structure.
fn stated_fields(action: &Detail) -> String {
    let Some(fields) = action.fields() else {
        return shaped(action).to_owned();
    };
    fields
        .iter()
        .map(|field| {
            let name = if field.prefix.is_empty() {
                field.name.local.clone()
            } else {
                format!("{}:{}", field.prefix, field.name.local)
            };
            match field.value.text() {
                Some(text) => format!("{name} {text}"),
                None => format!("{name} ({})", shaped(&field.value)),
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// ISO 19005-4 section 6.7.5.
///
/// Part 4 states that the actions *may* be recorded and then requires two fields of each action
/// that is, so the rule is conditional on the file's own `xmpMM:History` and vacuous for a file
/// that states none. `parameters` is a recommendation here, alongside `softwareAgent` and
/// `instanceID`.
///
/// **Why part 2's twin is outside validation and this row is not.** `TechNote 0010`'s A021 names
/// ISO 19005-2 and ISO 19005-3 and no other part, and it appends a note that the proposal was
/// accepted in principle for the part then being drafted. That part was published in 2020 as
/// ISO 19005-4 — and it states these two fields as requirements anyway. Where a note about an
/// intention and a published standard disagree, the standard is the one this project reads
/// (`CLAUDE.md` principle 5), so the later text governs and the clause binds.
fn provenance_recorded_action_fields_four(exam: &Examination<'_>, findings: &mut Findings) {
    recorded_action_fields(exam.document, findings, &PART_FOUR_ACTION_FIELDS);
}

#[cfg(test)]
mod tests {
    use crate::Examination;
    use std::fmt::Write as _;

    use pdf_syntax::Document;

    use super::{
        Findings, Lexical, PREDEFINED, REQUIREMENTS, STRUCTURE_TYPES, VALUE_STRUCTURES,
        catalog_metadata_stream, extension_property_value_types_are_defined,
        extension_schema_container_fields, extension_schema_structure_fields,
        extension_schemas_embedded, file_identifier_changes_with_history,
        identification_conformance_level, identification_declares_flavour_f,
        identification_declares_level_a, identification_part_four, identification_part_two,
        identification_revision_year, identification_states_no_flavour,
        identifier_kept_where_history_grew, packet_header, predefined_structure_type,
        properties_use_known_schemas, provenance_recorded_action_fields_four, states_attribute,
        value_type_is_defined, xmp_packet_header_attributes, xmp_packets_describe_one_resource,
        xmp_packets_meet_the_xmp_data_model, xmp_packets_state_one_rdf_element,
        xmp_packets_use_only_the_rdf_xmp_presents, xmp_packets_well_formed,
    };
    use super::{
        PacketFault, declared_target, extension_container_fields, identification_schema_prefix,
        incomplete_schema_descriptions, packet_faults, properties_outside_their_description,
        undescribed_fields, undescribed_schemas,
    };
    use crate::target::{Flavour, Level, Target};

    /// A one-page document whose catalog names object 4 as its metadata stream, carrying `packet`.
    ///
    /// Passing an empty `packet` builds the same document with no `/Metadata` at all, which is the
    /// case every identification row has to answer.
    fn document(packet: &str) -> Document {
        document_of_bytes(packet.as_bytes())
    }

    /// [`document`], with the metadata stream's bytes given as bytes: a packet in an encoding
    /// other than UTF-8 is not a `&str`.
    fn document_of_bytes(packet: &[u8]) -> Document {
        let metadata = if packet.is_empty() {
            ""
        } else {
            " /Metadata 4 0 R"
        };
        let mut objects = vec![
            format!("1 0 obj\n<< /Type /Catalog /Pages 2 0 R{metadata} >>\nendobj\n").into_bytes(),
            b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".to_vec(),
            b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>\nendobj\n".to_vec(),
        ];
        if !packet.is_empty() {
            let mut object = format!(
                "4 0 obj\n<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n",
                packet.len()
            )
            .into_bytes();
            object.extend_from_slice(packet);
            object.extend_from_slice(b"\nendstream\nendobj\n");
            objects.push(object);
        }

        let mut out = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for object in &objects {
            offsets.push(out.len());
            out.extend_from_slice(object);
        }
        let xref_at = out.len();
        let size = offsets.len().saturating_add(1);
        let mut tail = String::new();
        let _ = writeln!(tail, "xref\n0 {size}");
        tail.push_str("0000000000 65535 f \n");
        for offset in &offsets {
            let _ = writeln!(tail, "{offset:010} 00000 n ");
        }
        let _ = write!(
            tail,
            "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
        );
        out.extend_from_slice(tail.as_bytes());
        Document::open(out).expect("the fixture is a valid PDF")
    }

    /// An XMP packet stating the identification properties given, under `namespace`.
    fn packet(namespace: &str, properties: &str) -> String {
        format!(
            "<?xpacket begin=\"\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
             <x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
             <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
             <rdf:Description rdf:about=\"\" xmlns:pdfaid=\"{namespace}\">\n\
             {properties}\n\
             </rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>"
        )
    }

    /// A catalog packet whose `xmpMM:History` records one `ResourceEvent` per action named.
    fn history_of(actions: &[&str]) -> String {
        let mut items = String::new();
        for action in actions {
            let _ = write!(
                items,
                "<rdf:li rdf:parseType=\"Resource\"><stEvt:action>{action}</stEvt:action>\
                 <stEvt:when>2026-12-09T10:00:00Z</stEvt:when></rdf:li>"
            );
        }
        format!(
            "<?xpacket begin=\"\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
             <x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
             <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
             <rdf:Description rdf:about=\"\" \
             xmlns:xmpMM=\"http://ns.adobe.com/xap/1.0/mm/\" \
             xmlns:stEvt=\"http://ns.adobe.com/xap/1.0/sType/ResourceEvent#\">\n\
             <xmpMM:History><rdf:Seq>{items}</rdf:Seq></xmpMM:History>\n\
             </rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>"
        )
    }

    /// A file written once with `first` as its catalog's packet and `ID [<AA> <first_id>]`, then
    /// updated incrementally (ISO 32000-2 §7.5.6) to carry `second` and `ID [<AA> <second_id>]`:
    /// the update appends a new object 4, a one-entry section and a trailer naming the first.
    fn updated(first: &str, first_id: &str, second: &str, second_id: &str) -> Document {
        let metadata = |packet: &str| {
            format!(
                "4 0 obj\n<< /Type /Metadata /Subtype /XML /Length {} >>\n\
                 stream\n{packet}\nendstream\nendobj\n",
                packet.len()
            )
        };
        let body = format!(
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>\nendobj\n{}",
            metadata(first)
        );
        let mut out = String::from("%PDF-1.7\n");
        let mut offsets = Vec::new();
        for object in body.split_inclusive("endobj\n") {
            offsets.push(out.len());
            out.push_str(object);
        }
        let first_xref = out.len();
        let _ = writeln!(out, "xref\n0 5\n0000000000 65535 f ");
        for offset in &offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size 5 /Root 1 0 R /ID [<AA> <{first_id}>] >>\n\
             startxref\n{first_xref}\n%%EOF\n"
        );
        let replaced = out.len();
        out.push_str(&metadata(second));
        let second_xref = out.len();
        let _ = write!(
            out,
            "xref\n0 1\n0000000000 65535 f \n4 1\n{replaced:010} 00000 n \n\
             trailer\n<< /Size 5 /Root 1 0 R /Prev {first_xref} /ID [<AA> <{second_id}>] >>\n\
             startxref\n{second_xref}\n%%EOF\n"
        );
        Document::open(out.into_bytes()).expect("the fixture is a valid PDF")
    }

    /// ISO 19005-2 section 6.6.5 and ISO 19005-4 section 6.7.4: an update that adds a history
    /// entry and keeps the changing identifier fails at both parts, and the same update with the
    /// identifier moved does not.
    #[test]
    fn a_history_entry_added_without_a_new_changing_identifier_fails() {
        let one = history_of(&["created"]);
        let two = history_of(&["created", "saved"]);
        for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
            let kept = updated(&one, "BB", &two, "BB");
            assert_eq!(
                found_at(file_identifier_changes_with_history, &kept, target),
                1
            );
            let moved = updated(&one, "BB", &two, "CC");
            assert_eq!(
                found_at(file_identifier_changes_with_history, &moved, target),
                0
            );
        }
    }

    /// The changing identifier is compared wherever §7.3.10 lets the trailer state it: the same
    /// string by reference is the same identifier, and another one is not.
    #[test]
    fn a_changing_identifier_stated_by_reference_is_compared() {
        let one = history_of(&["created"]);
        let two = history_of(&["created", "saved"]);
        for (second, expected) in [("BB", 1), ("CC", 0)] {
            let bytes = updated(&one, "BB", &two, second)
                .bytes()
                .whole()
                .expect("the fixture is in memory")
                .to_vec();
            // The packets are UTF-8 and the rest ASCII, so the file is text; the identifier's
            // array goes past the last table, where no offset moves, and is found by its own.
            let text = String::from_utf8(bytes).expect("the fixture is text");
            let kept = text
                .rfind("xref\n0 1\n")
                .expect("the update's cross-reference table");
            let (before, _) = text.split_at(kept);
            let first = text.find("xref\n0 5\n").expect("the first table");
            let replaced = text.rfind("4 0 obj\n").expect("the update's object");
            let at = before.len();
            let array = format!("5 0 obj\n[<AA> <{second}>]\nendobj\n");
            let section = at + array.len();
            let file = format!(
                "{before}{array}xref\n0 1\n0000000000 65535 f \n4 2\n{replaced:010} 00000 n \n\
                 {at:010} 00000 n \ntrailer\n<< /Size 6 /Root 1 0 R /Prev {first} /ID 5 0 R >>\n\
                 startxref\n{section}\n%%EOF\n"
            );
            let document = Document::open(file.into_bytes()).expect("the fixture opens");
            assert_eq!(
                found(file_identifier_changes_with_history, &document),
                expected,
                "{second}"
            );
        }
    }

    /// The condition is an entry *added*: an update that changes no history binds nothing, and one
    /// that replaces an entry with another has added one, however long the sequence stays.
    #[test]
    fn only_an_added_history_entry_binds_the_identifier() {
        let one = history_of(&["created"]);
        let unchanged = updated(&one, "BB", &one, "BB");
        assert_eq!(found(file_identifier_changes_with_history, &unchanged), 0);
        let replaced = updated(&one, "BB", &history_of(&["converted"]), "BB");
        assert_eq!(found(file_identifier_changes_with_history, &replaced), 1);
        let first_written = updated("", "BB", &one, "BB");
        assert_eq!(
            found(file_identifier_changes_with_history, &first_written),
            1
        );
        // A file written once has no earlier revision to compare with.
        assert_eq!(
            found(file_identifier_changes_with_history, &document(&one)),
            0
        );
    }

    /// ISO 19005-2 section 6.6.5's sentence binds only where the changing identifier stayed, so a
    /// revision's history is read only where two revisions state the same one: none for a file
    /// written once or for an update that moved the identifier, both where it was kept (ADR 6037).
    #[test]
    fn a_history_is_read_only_where_the_identifier_was_kept() {
        let one = history_of(&["created"]);
        let two = history_of(&["created", "saved"]);
        let reads = |document: &Document| {
            let mut count = 0usize;
            let mut findings = Findings::default();
            identifier_kept_where_history_grew(document, &mut findings, &mut |_| {
                count = count.saturating_add(1);
                Vec::new()
            });
            count
        };
        assert_eq!(reads(&document(&one)), 0);
        assert_eq!(reads(&updated(&one, "BB", &two, "CC")), 0);
        assert_eq!(reads(&updated(&one, "BB", &two, "BB")), 2);
    }

    /// How many places a predicate found, which is all most of these assertions need.
    fn found(predicate: fn(&Examination<'_>, &mut Findings), document: &Document) -> usize {
        let mut findings = Findings::default();
        let exam = Examination::new(document, Target::Four(Flavour::Plain));
        predicate(&exam, &mut findings);
        findings.seen()
    }

    /// How many places a predicate found with the file held to `target`.
    fn found_at(
        predicate: fn(&Examination<'_>, &mut Findings),
        document: &Document,
        target: Target,
    ) -> usize {
        let mut findings = Findings::default();
        predicate(&Examination::new(document, target), &mut findings);
        findings.seen()
    }

    /// ISO 19005-2 section 6.6.4 binds each level to its own letter, and clauses 5.3 and 5.4
    /// exempt neither Level B nor Level U from it: a file stating a level below the one it is
    /// held to has not stated that level.
    #[test]
    fn a_part_two_claim_below_the_target_level_fails_identification() {
        let claiming = |level: &str| {
            document(&packet(
                "http://www.aiim.org/pdfa/ns/id/",
                &format!(
                    "<pdfaid:part>2</pdfaid:part>\n\
                     <pdfaid:conformance>{level}</pdfaid:conformance>"
                ),
            ))
        };
        let held = |level: &str, target: Level| {
            found_at(
                identification_conformance_level,
                &claiming(level),
                Target::Two(target),
            )
        };
        assert_eq!(held("B", Level::U), 1, "B is not U");
        assert_eq!(held("B", Level::A), 1, "B is not A");
        assert_eq!(held("U", Level::A), 1, "U is not A");
        assert_eq!(held("B", Level::B), 0);
        assert_eq!(held("U", Level::U), 0);
        assert_eq!(held("A", Level::A), 0);
        // A claim above the target meets it (doc/questions/A1248, ADR 4024).
        assert_eq!(held("A", Level::B), 0);
        assert_eq!(held("U", Level::B), 0);
        assert_eq!(held("A", Level::U), 0);
    }

    /// `doc/questions/A1248`: at part 2 a higher claim meets a lower target and a lower claim
    /// fails a higher one, judged over every identification row the target binds — so the Level A
    /// row that binds only at 2a is in the verdict as well as the letter row (ADR 4024).
    #[test]
    fn a_part_two_claim_meets_every_target_at_or_below_its_level() {
        let fails_identification = |claim: &str, held: Level| {
            let document = document(&packet(
                "http://www.aiim.org/pdfa/ns/id/",
                &format!(
                    "<pdfaid:part>2</pdfaid:part>\n\
                     <pdfaid:conformance>{claim}</pdfaid:conformance>"
                ),
            ));
            let target = Target::Two(held);
            let exam = Examination::new(&document, target);
            crate::table::binding(target)
                .filter(|row| row.id.starts_with("metadata/identification-"))
                .filter_map(|row| match row.check {
                    crate::Check::Implemented(predicate) => {
                        let mut findings = Findings::default();
                        predicate(&exam, &mut findings);
                        (findings.seen() > 0).then_some(row.id)
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let none: [&str; 0] = [];
        // Section 5.2's Level A meets every requirement, so a file stating A is a 2b and a 2u file.
        assert_eq!(fails_identification("A", Level::B), none);
        assert_eq!(fails_identification("A", Level::U), none);
        assert_eq!(fails_identification("A", Level::A), none);
        // Level U is Level B's requirements and section 6.2.11.7.2 besides.
        assert_eq!(fails_identification("U", Level::B), none);
        assert_eq!(fails_identification("U", Level::U), none);
        assert_eq!(fails_identification("B", Level::B), none);
        // A claim below the target fails it.
        assert_eq!(
            fails_identification("B", Level::U),
            ["metadata/identification-conformance-level"]
        );
        assert_eq!(
            fails_identification("B", Level::A),
            [
                "metadata/identification-conformance-level",
                "metadata/identification-declares-level-a"
            ]
        );
        assert_eq!(
            fails_identification("U", Level::A),
            [
                "metadata/identification-conformance-level",
                "metadata/identification-declares-level-a"
            ]
        );
    }

    /// The population readers say what the rows say, over the bytes a converter holds.
    ///
    /// `doc/adr/1245`: a rewrite driven off a capped findings list half-edits a document with
    /// more bad packets than the cap keeps, so the judgement is read a second time as a
    /// population — and the judgement has to be the rows' own, or a converter could act on a
    /// packet this crate would have passed.
    #[test]
    fn a_packets_faults_are_the_rows_own_findings_read_as_a_population() {
        let conforming = b"<?xpacket begin=\"\"?>\n<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
             <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
             <rdf:Description rdf:about=\"\"></rdf:Description>\n\
             </rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>";
        assert_eq!(packet_faults(conforming), [] as [PacketFault; 0]);

        // An element closed by another element's tag: not well-formed XML, which ISO 16684-1
        // section 7.1 makes not well-formed XMP. Nothing else is reported over it, because the
        // two rows after that one read a packet that parsed.
        let broken = b"<?xpacket begin=\"\"?>\n<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
             <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
             </rdf:RDFF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>";
        assert_eq!(packet_faults(broken), vec![PacketFault::WillNotParse]);
        assert_eq!(
            PacketFault::WillNotParse.requirement(),
            "metadata/xmp-packets-well-formed"
        );

        // Two `rdf:RDF` elements parse, so the fault is the other row's.
        let two = b"<?xpacket begin=\"\"?>\n<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
             <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"></rdf:RDF>\n\
             <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"></rdf:RDF>\n\
             </x:xmpmeta>\n<?xpacket end=\"w\"?>";
        assert_eq!(packet_faults(two), vec![PacketFault::ManyRdfElements]);

        // pdf.js's issue20453: a description declaring `pdf` and writing `dc`. The packet parses,
        // and Namespaces in XML refuses it before the data model is reached, so the well-formed
        // row reports it at part 4 as well as at part 2 (`doc/adr/2412`); the data-model row's own
        // finding, a name in no namespace, is reported beside it where that row binds.
        let undeclared = "<?xpacket begin=\"\"?>\n<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
             <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
             <rdf:Description rdf:about=\"\" xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\">\n\
             <dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\"></rdf:li></rdf:Alt></dc:title>\n\
             </rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>";
        assert_eq!(
            packet_faults(undeclared.as_bytes()),
            vec![
                PacketFault::UndeclaredPrefix,
                PacketFault::BreaksTheDataModel
            ]
        );
        assert_eq!(
            PacketFault::UndeclaredPrefix.requirement(),
            "metadata/xmp-packets-well-formed"
        );
        assert_eq!(
            found(xmp_packets_well_formed, &document(undeclared)),
            1,
            "held to part 4, the one prefix is the one finding"
        );
    }

    /// An undescribed schema is read with what the packet states and nothing more.
    #[test]
    fn an_undescribed_schema_carries_the_packets_own_prefix_names_and_forms() {
        let packet = b"<?xpacket begin=\"\"?>\n<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
             <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
             <rdf:Description rdf:about=\"\" xmlns:acme=\"http://acme.example/ns/1.0/\">\n\
             <acme:BatchNumber>4417</acme:BatchNumber>\n\
             <acme:Line rdf:parseType=\"Resource\"><acme:when>x</acme:when></acme:Line>\n\
             </rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>";
        let schemas = undescribed_schemas(packet, None);
        assert_eq!(schemas.len(), 1, "one namespace: {schemas:?}");
        let schema = schemas.first().expect("the schema");
        assert_eq!(schema.namespace, "http://acme.example/ns/1.0/");
        assert_eq!(schema.prefix, "acme");
        assert_eq!(
            schema
                .properties
                .iter()
                .map(|property| (property.local.as_str(), property.value_type))
                .collect::<Vec<_>>(),
            vec![("BatchNumber", Some("Text")), ("Line", None)],
            "the form a serialisation shows, and nothing for a structure — whose own custom value \
             type's field names are no more in the file than the schema's name is"
        );
    }

    /// The three rows that bind exactly one target, which is how a predicate with no view of the
    /// target still checks a rule that depends on it.
    ///
    /// `Applies::FromLevel(Level::A)` on a clause only part 2 states reaches Level A and nothing
    /// else, because a part 4 target fails the `stated` half of `Requirement::binds`; and
    /// `Applies::Flavours` names its flavour outright.
    #[test]
    fn the_rows_that_depend_on_the_target_bind_exactly_one_of_them() {
        for (id, only) in [
            (
                "metadata/identification-declares-level-a",
                Target::Two(Level::A),
            ),
            (
                "metadata/identification-declares-flavour-e",
                Target::Four(Flavour::E),
            ),
            (
                "metadata/identification-declares-flavour-f",
                Target::Four(Flavour::F),
            ),
            (
                "metadata/identification-states-no-flavour",
                Target::Four(Flavour::Plain),
            ),
        ] {
            let row = REQUIREMENTS
                .iter()
                .find(|requirement| requirement.id == id)
                .expect("the row is in this module");
            for target in Target::ALL {
                assert_eq!(row.binds(target), target == only, "{id} against {target}");
            }
        }
    }

    /// ISO 19005-4 section 6.7.2.1 holds every metadata stream to ISO 32000-2 §14.3.2, which the
    /// working group's Issue #296 corrects to ask for UTF-8 (ADR 3581): a packet behind a UTF-16 or
    /// UTF-32 mark fails, and so do bytes that are not UTF-8 and state no mark; UTF-8 passes with
    /// its own mark or without one. Parts 2 and 3 embed the packet in ISO 32000-1:2008, whose
    /// 14.3.2 states no encoding, so the row binds part 4 and its flavours alone.
    #[test]
    fn a_packet_is_held_to_utf_8_at_part_four_alone() {
        let row = REQUIREMENTS
            .iter()
            .find(|requirement| requirement.id == "metadata/xmp-packets-encoded-as-utf-8")
            .expect("the row is in this module");
        for target in Target::ALL {
            assert_eq!(
                row.binds(target),
                matches!(target, Target::Four(_)),
                "{target}"
            );
        }
        let crate::Check::Implemented(check) = row.check else {
            panic!("the row is checked");
        };
        let text = packet(
            "http://www.aiim.org/pdfa/ns/id/",
            "<pdfaid:part>4</pdfaid:part>\n<pdfaid:rev>2020</pdfaid:rev>",
        );
        let units = |order: fn(u16) -> [u8; 2]| text.encode_utf16().flat_map(order);
        let quads = |order: fn(u32) -> [u8; 4]| text.chars().map(u32::from).flat_map(order);
        let marked = |mark: &[u8], rest: &mut dyn Iterator<Item = u8>| -> Vec<u8> {
            mark.iter().copied().chain(rest).collect()
        };
        // The same text with an e acute in it, one byte a character: ISO 8859-1, which UTF-8 does
        // not read, and no mark naming anything.
        let latin_1: Vec<u8> = text
            .replacen("2020<", "2020\u{e9}<", 1)
            .chars()
            .map(|c| u8::try_from(u32::from(c)).expect("the text is ISO 8859-1"))
            .collect();
        for (bytes, faults, what) in [
            (text.as_bytes().to_vec(), 0, "UTF-8"),
            (
                marked(&[0xEF, 0xBB, 0xBF], &mut text.bytes()),
                0,
                "UTF-8 behind its mark",
            ),
            (
                marked(&[0xFF, 0xFE], &mut units(u16::to_le_bytes)),
                1,
                "UTF-16LE",
            ),
            (
                marked(&[0xFE, 0xFF], &mut units(u16::to_be_bytes)),
                1,
                "UTF-16BE",
            ),
            (
                marked(&[0xFF, 0xFE, 0, 0], &mut quads(u32::to_le_bytes)),
                1,
                "UTF-32LE",
            ),
            (
                marked(&[0, 0, 0xFE, 0xFF], &mut quads(u32::to_be_bytes)),
                1,
                "UTF-32BE",
            ),
            (latin_1, 1, "ISO 8859-1 with no mark"),
        ] {
            assert_eq!(found(check, &document_of_bytes(&bytes)), faults, "{what}");
        }
    }

    /// An XMP packet stating `properties` under a namespace bound to `prefix`.
    fn schema_packet(prefix: &str, namespace: &str, properties: &str) -> String {
        format!(
            "<?xpacket begin=\"\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
             <x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
             <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
             <rdf:Description rdf:about=\"\" xmlns:{prefix}=\"{namespace}\"\n\
               xmlns:pdfaExtension=\"http://www.aiim.org/pdfa/ns/extension/\"\n\
               xmlns:pdfaSchema=\"http://www.aiim.org/pdfa/ns/schema#\"\n\
               xmlns:pdfaProperty=\"http://www.aiim.org/pdfa/ns/property#\"\n\
               xmlns:pdfaType=\"http://www.aiim.org/pdfa/ns/type#\"\n\
               xmlns:pdfaField=\"http://www.aiim.org/pdfa/ns/field#\">\n\
             {properties}\n\
             </rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>"
        )
    }

    /// An XMP packet whose `rdf:RDF` element holds the descriptions given.
    ///
    /// Separate from [`schema_packet`] because the data-model rows are about names and shapes
    /// rather than about one schema: the bindings are declared on the root so that a description
    /// can be written as one line.
    fn model_packet(descriptions: &str) -> String {
        format!(
            "<?xpacket begin=\"\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
             <x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
             <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"\n\
               xmlns:dc=\"http://purl.org/dc/elements/1.1/\"\n\
               xmlns:xe=\"http://ns.example.test/1.0/\">\n\
             {descriptions}\n\
             </rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>"
        )
    }

    /// One `rdf:Description` holding `properties`.
    fn described(properties: &str) -> String {
        format!("<rdf:Description rdf:about=\"\">\n{properties}\n</rdf:Description>")
    }

    /// ISO 19005-2 section 6.6.2.1, through ISO 16684-1's clause 6: the data-model rules a
    /// parsed packet shows, each against a packet built to break it.
    ///
    /// One packet per rule, because a packet breaking two of them would not say which predicate
    /// found which — and trap 13 is that a sweep is believed only after it has been run against
    /// the defect it looks for.
    #[test]
    fn the_data_model_rules_a_parsed_packet_shows_are_each_reported() {
        for (why, properties, expected) in [
            (
                "a name stated twice in one packet",
                described("<dc:format>application/pdf</dc:format>")
                    + &described("<dc:format>application/pdf</dc:format>"),
                1,
            ),
            (
                "a property with no namespace at all",
                described("<format>application/pdf</format>"),
                1,
            ),
            (
                "a property in the RDF namespace that is not rdf:type",
                described("<rdf:value>borrowed</rdf:value>"),
                1,
            ),
            (
                "rdf:type, which the sentence exempts",
                described("<rdf:type>http://ns.example.test/kind</rdf:type>"),
                0,
            ),
            (
                "a structure stating one field name twice",
                described(
                    "<xe:size rdf:parseType=\"Resource\"><xe:w>1</xe:w><xe:w>2</xe:w></xe:size>",
                ),
                1,
            ),
            (
                "an array holding a simple value beside a structure",
                described(
                    "<dc:subject><rdf:Bag><rdf:li>one</rdf:li>\
                     <rdf:li rdf:parseType=\"Resource\"><xe:w>1</xe:w></rdf:li>\
                     </rdf:Bag></dc:subject>",
                ),
                1,
            ),
            (
                // ISO 16684-1 section 6.4 attaches qualifiers without changing the form of the
                // value, and section 7.8 spells them as `rdf:value` beside the qualifiers: the
                // shape of veraPDF's 6-6-2-3-1-t07-pass-j, which ISO 19005-2 section 6.6.2.1 admits.
                "an array of values each stated with a qualifier, beside one stated bare",
                described(
                    "<dc:subject><rdf:Bag>\
                     <rdf:li rdf:parseType=\"Resource\"><rdf:value>one</rdf:value>\
                     <xe:scheme>first</xe:scheme></rdf:li>\
                     <rdf:li><rdf:Description><rdf:value>two</rdf:value>\
                     <xe:scheme>second</xe:scheme></rdf:Description></rdf:li>\
                     <rdf:li>three</rdf:li>\
                     </rdf:Bag></dc:subject>",
                ),
                0,
            ),
            (
                // Section 6.2 keeps the RDF namespace from a qualifier save for rdf:type, so only
                // `rdf:value` itself is the serialisation's.
                "a qualifier in the RDF namespace",
                described(
                    "<xe:note rdf:parseType=\"Resource\"><rdf:value>text</rdf:value>\
                     <rdf:borrowed>no</rdf:borrowed></xe:note>",
                ),
                1,
            ),
            (
                "a qualified value whose array mixes text and a structure",
                described(
                    "<dc:subject><rdf:Bag>\
                     <rdf:li rdf:parseType=\"Resource\"><rdf:value>one</rdf:value>\
                     <xe:scheme>first</xe:scheme></rdf:li>\
                     <rdf:li rdf:parseType=\"Resource\"><xe:w>1</xe:w></rdf:li>\
                     </rdf:Bag></dc:subject>",
                ),
                1,
            ),
            (
                "a packet that breaks none of them",
                described(
                    "<dc:format>application/pdf</dc:format>\
                     <dc:subject><rdf:Bag><rdf:li>one</rdf:li><rdf:li>two</rdf:li></rdf:Bag>\
                     </dc:subject>\
                     <xe:size rdf:parseType=\"Resource\"><xe:w>1</xe:w><xe:h>2</xe:h></xe:size>",
                ),
                0,
            ),
        ] {
            let file = document(&model_packet(&properties));
            assert_eq!(
                found(xmp_packets_meet_the_xmp_data_model, &file),
                expected,
                "{why}"
            );
        }
    }

    /// ISO 16684-1 section 7.1 serialises one packet as one `rdf:RDF` element.
    ///
    /// A stream stating none is not a finding, for the reason the predicate's comment gives: the
    /// sentence says how a packet is serialised and a stream with no packet has not broken it.
    #[test]
    fn a_second_rdf_element_in_one_stream_is_reported_and_none_is_not() {
        let one = document(&model_packet(&described(
            "<dc:format>application/pdf</dc:format>",
        )));
        assert_eq!(found(xmp_packets_state_one_rdf_element, &one), 0);

        let two = document(
            "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
             <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"/>\n\
             <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"/>\n\
             </x:xmpmeta>",
        );
        assert_eq!(found(xmp_packets_state_one_rdf_element, &two), 1);

        let none = document("<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"/>");
        assert_eq!(found(xmp_packets_state_one_rdf_element, &none), 0);
    }

    /// ADR 7110: what a spelling shows of ISO 16684-1 clause 7 without each value's form. The
    /// canonical description departs from nothing; an `rdf:_1` member (section 7.9.3.3), an
    /// `rdf:parseType="Literal"` (section 7.5), a top-level typed node (sections 7.4 and 7.9.2.5),
    /// a nested `rdf:about` (section 7.4) and `xml:lang` on a container (section 7.8) are each
    /// one place.
    #[test]
    fn rdf_the_xmp_standard_does_not_present_is_reported() {
        let rule = xmp_packets_use_only_the_rdf_xmp_presents;
        let canonical = document(&model_packet(&described(
            "<dc:format>application/pdf</dc:format>",
        )));
        assert_eq!(found(rule, &canonical), 0);
        for (body, why) in [
            (
                "<dc:subject><rdf:Bag><rdf:_1>a</rdf:_1></rdf:Bag></dc:subject>",
                "rdf:_n",
            ),
            (
                "<dc:rights rdf:parseType=\"Literal\">x</dc:rights>",
                "a Literal parse type",
            ),
            (
                "<dc:source><rdf:Description rdf:about=\"u\"><dc:x>1</dc:x></rdf:Description>\
                 </dc:source>",
                "a nested rdf:about",
            ),
            (
                "<dc:subject><rdf:Bag xml:lang=\"en\"><rdf:li>a</rdf:li></rdf:Bag></dc:subject>",
                "xml:lang on a container",
            ),
        ] {
            assert_eq!(
                found(rule, &document(&model_packet(&described(body)))),
                1,
                "{why}"
            );
        }
        let typed = document(
            "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" \
             xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:Thing/></rdf:RDF>",
        );
        assert_eq!(found(rule, &typed), 1, "a top-level typed node");
    }

    /// ISO 16684-1 section 6.1's single resource, spelled by section 7.4's top-level `rdf:about`:
    /// two different non-empty subjects in one packet are two resources, at part 2. An empty
    /// `rdf:about` beside a non-empty one names no second subject.
    #[test]
    fn two_subjects_in_one_packet_are_two_resources() {
        let packet = |abouts: [&str; 2]| {
            document(&format!(
                "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" \
                 xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\
                 <rdf:Description rdf:about=\"{}\"><dc:format>a</dc:format></rdf:Description>\
                 <rdf:Description rdf:about=\"{}\"><dc:source>b</dc:source></rdf:Description>\
                 </rdf:RDF>",
                abouts[0], abouts[1]
            ))
        };
        let rule = xmp_packets_describe_one_resource;
        let two = Target::Two(Level::B);
        assert_eq!(found_at(rule, &packet(["uuid:a", "uuid:a"]), two), 0);
        assert_eq!(found_at(rule, &packet(["uuid:a", ""]), two), 0);
        assert_eq!(found_at(rule, &packet(["uuid:a", "uuid:b"]), two), 1);
    }

    /// The Dublin Core schema is `dc`, and the packet's own prefix for it makes no difference.
    const DC: &str = "http://purl.org/dc/elements/1.1/";
    /// The XMP Dynamic Media schema, whose properties are the ones the corpus exercises most.
    const DM: &str = "http://ns.adobe.com/xmp/1.0/DynamicMedia/";

    /// ISO 19005-2 section 6.6.2.3.1: a predefined property carrying a value of another type has
    /// borrowed the namespace rather than used the schema.
    #[test]
    fn a_predefined_property_is_held_to_the_value_type_its_schema_gives_it() {
        // `xmpDM:logComment` is text and `xmpDM:projectRef` is a structure.
        let wrong = document(&schema_packet(
            "dm",
            DM,
            "<dm:logComment><rdf:Seq><rdf:li>a comment</rdf:li></rdf:Seq></dm:logComment>\n\
             <dm:projectRef>http://example.test/</dm:projectRef>",
        ));
        assert_eq!(found(properties_use_known_schemas, &wrong), 2);

        let right = document(&schema_packet(
            "dm",
            DM,
            "<dm:logComment>a comment</dm:logComment>\n\
             <dm:projectRef rdf:parseType=\"Resource\"><dm:type>custom</dm:type></dm:projectRef>",
        ));
        assert_eq!(found(properties_use_known_schemas, &right), 0);

        // ISO 16684-1 section 6.4: a qualifier changes nothing about the form of the value it is
        // attached to, so a text stated with one through section 7.8's `rdf:value` is still text.
        let qualified = document(&schema_packet(
            "dm",
            DM,
            "<dm:logComment rdf:parseType=\"Resource\"><rdf:value>a comment</rdf:value>\
             <dm:note>a qualifier</dm:note></dm:logComment>",
        ));
        assert_eq!(found(properties_use_known_schemas, &qualified), 0);
    }

    /// The scalar half of the same rule, and the one property whose type the current edition of
    /// the XMP Specification widens.
    #[test]
    fn a_scalar_is_held_to_the_form_the_specification_spells_out() {
        // `tiff:ImageWidth` is an integer, `crs:AutoBrightness` a boolean spelled exactly.
        let wrong = document(&schema_packet(
            "tiff",
            "http://ns.adobe.com/tiff/1.0/",
            "<tiff:ImageWidth>256 mm</tiff:ImageWidth>",
        ));
        assert_eq!(found(properties_use_known_schemas, &wrong), 1);
        let lowercase = document(&schema_packet(
            "crs",
            "http://ns.adobe.com/camera-raw-settings/1.0/",
            "<crs:AutoBrightness>false</crs:AutoBrightness>",
        ));
        assert_eq!(found(properties_use_known_schemas, &lowercase), 1);

        // A rating is a closed choice of integers in the September 2005 edition, the one ISO
        // 19005-2 identifies (`doc/adr/1991`): a later edition's real is not a value of the type.
        for (rating, findings) in [("1", 0), ("1.0", 1)] {
            let file = document(&schema_packet(
                "xmp",
                "http://ns.adobe.com/xap/1.0/",
                &format!("<xmp:Rating>{rating}</xmp:Rating>"),
            ));
            assert_eq!(
                found(properties_use_known_schemas, &file),
                findings,
                "{rating}"
            );
        }
    }

    /// ISO 19005-2 section 6.6.2.3.1 by way of section 6.6.2.3.2: a name the September 2005
    /// edition's schema does not define needs a description, and one naming it is enough.
    #[test]
    fn a_name_its_predefined_schema_does_not_define_needs_a_description() {
        for local in ["HasVisibleTransparency", "HasVisibleOverprint"] {
            let file = document(&schema_packet(
                "xmpTPg",
                "http://ns.adobe.com/xap/1.0/t/pg/",
                &format!("<xmpTPg:{local}>False</xmpTPg:{local}>"),
            ));
            assert_eq!(found(extension_schemas_embedded, &file), 1, "{local}");
            assert_eq!(found(properties_use_known_schemas, &file), 0, "{local}");
        }
        let defined = document(&schema_packet(
            "xmpTPg",
            "http://ns.adobe.com/xap/1.0/t/pg/",
            "<xmpTPg:NPages>2</xmpTPg:NPages>",
        ));
        assert_eq!(found(extension_schemas_embedded, &defined), 0);
        let later = document(&schema_packet(
            "xmpMM",
            "http://ns.adobe.com/xap/1.0/mm/",
            "<xmpMM:OriginalDocumentID>uuid:1</xmpMM:OriginalDocumentID>",
        ));
        assert_eq!(found(extension_schemas_embedded, &later), 1);
        let undescribed = schema_packet(
            "xmpMM",
            "http://ns.adobe.com/xap/1.0/mm/",
            "<xmpMM:OriginalDocumentID>uuid:1</xmpMM:OriginalDocumentID>",
        );
        let listed = undescribed_schemas(undescribed.as_bytes(), None);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].properties[0].local, "OriginalDocumentID");

        // A description naming the property satisfies it; one naming the namespace for another
        // property does not, since the namespace's own properties needed none.
        let describing = |name: &str| {
            DESCRIPTION
                .replace(
                    "http://example.test/ns/",
                    "http://ns.adobe.com/xap/1.0/t/pg/",
                )
                .replace("<pdfaSchema:prefix>ex<", "<pdfaSchema:prefix>xmpTPg<")
                .replace(">Serial<", &format!(">{name}<"))
        };
        for (name, findings) in [("HasVisibleTransparency", 0), ("HasVisibleOverprint", 1)] {
            let file = document(&schema_packet(
                "xmpTPg",
                "http://ns.adobe.com/xap/1.0/t/pg/",
                &format!(
                    "<xmpTPg:HasVisibleTransparency>False</xmpTPg:HasVisibleTransparency>\n{}",
                    describing(name)
                ),
            ));
            assert_eq!(found(extension_schemas_embedded, &file), findings, "{name}");
        }
    }

    /// `TechNote 0010` A020: a `Rational` is one of the types validated as any string.
    ///
    /// `tiff:XResolution` is a rational, and this crate used to require the quotient the XMP
    /// Specification writes one as. The working group's list of the basic types puts the type
    /// beside `Text` and `URI` rather than beside `Integer` and `Real`, so a validator holding it
    /// to a form is validating more than the type — which is the whole of what A020 withdraws.
    #[test]
    fn a_rational_admits_any_string() {
        for value in ["72/1", "72", "seventy-two", "1/0"] {
            let file = document(&schema_packet(
                "tiff",
                "http://ns.adobe.com/tiff/1.0/",
                &format!("<tiff:XResolution>{value}</tiff:XResolution>"),
            ));
            assert_eq!(found(properties_use_known_schemas, &file), 0, "{value}");
        }

        // The shape of the value is still the type's, and A020 does not touch that: an ordered
        // array where the schema defines a simple value is not a rational spelled oddly.
        let shaped = document(&schema_packet(
            "tiff",
            "http://ns.adobe.com/tiff/1.0/",
            "<tiff:XResolution><rdf:Seq><rdf:li>72/1</rdf:li></rdf:Seq></tiff:XResolution>",
        ));
        assert_eq!(found(properties_use_known_schemas, &shaped), 1);
    }

    /// A language alternative's items are each defined to carry a language, which is what
    /// separates one from an alternative array of anything else.
    #[test]
    fn a_language_alternative_states_a_language_on_every_item() {
        let unqualified = document(&schema_packet(
            "dc",
            DC,
            "<dc:title><rdf:Alt><rdf:li>Report</rdf:li></rdf:Alt></dc:title>",
        ));
        assert_eq!(found(properties_use_known_schemas, &unqualified), 1);

        let qualified = document(&schema_packet(
            "dc",
            DC,
            "<dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">Report</rdf:li></rdf:Alt></dc:title>",
        ));
        assert_eq!(found(properties_use_known_schemas, &qualified), 0);
    }

    /// A property in a schema nobody predefines needs an extension schema describing it —
    /// ISO 19005-2 section 6.6.2.3.2 — and this row is the one that says so.
    #[test]
    fn a_custom_property_needs_a_schema_description_and_the_description_satisfies_it() {
        let bare = document(&schema_packet(
            "ex",
            "http://example.test/ns/",
            "<ex:Serial>17</ex:Serial>",
        ));
        assert_eq!(found(extension_schemas_embedded, &bare), 1);
        assert_eq!(
            found(properties_use_known_schemas, &bare),
            0,
            "and the predefined-schema row says nothing about a schema nobody predefines"
        );

        let described = document(&schema_packet(
            "ex",
            "http://example.test/ns/",
            &format!("<ex:Serial>17</ex:Serial>\n{DESCRIPTION}"),
        ));
        assert_eq!(found(extension_schemas_embedded, &described), 0);
        assert_eq!(found(extension_schema_container_fields, &described), 0);
    }

    /// ISO 19005-2 section 6.6.2.3.1 by way of section 6.6.2.3.2, for a namespace nothing
    /// predefines: a description of the namespace describes the properties its
    /// `pdfaSchema:property` lists, and a property it does not list uses no schema at all.
    ///
    /// The witness is `isartor-6-7-8-t02-fail-d`, whose description of
    /// `http://www.acme.com/ns/email/1/` lists `Receive-Date` and whose packet states
    /// `Delivery-Date` (ADR 5854).
    #[test]
    fn a_described_namespace_describes_only_the_properties_it_lists() {
        let unlisted = schema_packet(
            "ex",
            "http://example.test/ns/",
            &format!("<ex:Serial>17</ex:Serial>\n<ex:Batch>4</ex:Batch>\n{DESCRIPTION}"),
        );
        assert_eq!(found(extension_schemas_embedded, &document(&unlisted)), 1);
        let listed = undescribed_schemas(unlisted.as_bytes(), None);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].properties.len(), 1);
        assert_eq!(listed[0].properties[0].local, "Batch");
    }

    /// A complete extension schema description of `http://example.test/ns/`, with every field of
    /// ISO 19005-2 section 6.6.2.3.3's four tables.
    const DESCRIPTION: &str = r#"<pdfaExtension:schemas><rdf:Bag><rdf:li rdf:parseType="Resource">
      <pdfaSchema:schema>Example</pdfaSchema:schema>
      <pdfaSchema:namespaceURI>http://example.test/ns/</pdfaSchema:namespaceURI>
      <pdfaSchema:prefix>ex</pdfaSchema:prefix>
      <pdfaSchema:property><rdf:Seq><rdf:li rdf:parseType="Resource">
        <pdfaProperty:name>Serial</pdfaProperty:name>
        <pdfaProperty:valueType>Text</pdfaProperty:valueType>
        <pdfaProperty:category>internal</pdfaProperty:category>
        <pdfaProperty:description>A serial number</pdfaProperty:description>
      </rdf:li></rdf:Seq></pdfaSchema:property>
      <pdfaSchema:valueType><rdf:Seq><rdf:li rdf:parseType="Resource">
        <pdfaType:type>Machine</pdfaType:type>
        <pdfaType:namespaceURI>http://example.test/ns/machine#</pdfaType:namespaceURI>
        <pdfaType:prefix>mc</pdfaType:prefix>
        <pdfaType:description>A machine</pdfaType:description>
        <pdfaType:field><rdf:Seq><rdf:li rdf:parseType="Resource">
          <pdfaField:name>model</pdfaField:name>
          <pdfaField:valueType>Text</pdfaField:valueType>
          <pdfaField:description>The model</pdfaField:description>
        </rdf:li></rdf:Seq></pdfaType:field>
      </rdf:li></rdf:Seq></pdfaSchema:valueType>
    </rdf:li></rdf:Bag></pdfaExtension:schemas>"#;

    /// ISO 19005-2 section 6.6.2.3.3: every field of every table, spelled with the required prefix.
    #[test]
    fn a_container_schema_states_every_field_with_the_prefix_its_table_requires() {
        let whole = document(&schema_packet("ex", "http://example.test/ns/", DESCRIPTION));
        assert_eq!(found(extension_schema_container_fields, &whole), 0);

        // One field taken out of each of the four tables, found once each.
        for gone in [
            "<pdfaSchema:prefix>ex</pdfaSchema:prefix>",
            "<pdfaProperty:category>internal</pdfaProperty:category>",
            "<pdfaType:prefix>mc</pdfaType:prefix>",
            "<pdfaField:valueType>Text</pdfaField:valueType>",
        ] {
            let short = DESCRIPTION.replace(gone, "");
            let file = document(&schema_packet("ex", "http://example.test/ns/", &short));
            assert_eq!(
                found(extension_schema_container_fields, &file),
                1,
                "removing {gone}"
            );
        }

        // The prefix is required, so the same field under the same namespace under another
        // prefix is not the field the table describes.
        let renamed = schema_packet("ex", "http://example.test/ns/", DESCRIPTION)
            .replace("xmlns:pdfaSchema=", "xmlns:other=")
            .replace("pdfaSchema:", "other:");
        assert_eq!(
            found(extension_schema_container_fields, &document(&renamed)),
            5,
            "all five of Table 3's fields are spelled with a prefix the table does not name"
        );
    }

    /// ISO 19005-2 section 6.6.2.3.3: the container schema's own property is spelled with the
    /// prefix the subclause requires, `pdfaExtension`, as its four value types' fields are.
    ///
    /// The witness is `isartor-6-7-8-t02-fail-a`, whose container is `pdfaExt:schemas` under the
    /// right namespace (ADR 5853).
    #[test]
    fn the_container_is_spelled_with_the_prefix_the_subclause_requires() {
        let renamed = schema_packet("ex", "http://example.test/ns/", DESCRIPTION)
            .replace("xmlns:pdfaExtension=", "xmlns:pdfaExt=")
            .replace("pdfaExtension:", "pdfaExt:");
        assert_eq!(
            found(extension_schema_container_fields, &document(&renamed)),
            1
        );
        let faults = extension_container_fields(renamed.as_bytes());
        assert_eq!(faults.len(), 1);
        assert!(
            faults[0].misspelled,
            "the namespace and the bag are the producer's"
        );
    }

    /// ISO 19005-2 section 6.6.2.3.3's Table 2 types the container a bag of schema descriptions,
    /// so an ordered array is not the container the table describes. The witness is
    /// `isartor-6-7-8-t02-fail-c`, whose `pdfaExtension:schemas` is an `rdf:Seq` (ADR 5853).
    #[test]
    fn the_container_is_a_bag() {
        let ordered = DESCRIPTION
            .replace(
                "<pdfaExtension:schemas><rdf:Bag>",
                "<pdfaExtension:schemas><rdf:Seq>",
            )
            .replace(
                "</rdf:Bag></pdfaExtension:schemas>",
                "</rdf:Seq></pdfaExtension:schemas>",
            );
        let file = document(&schema_packet("ex", "http://example.test/ns/", &ordered));
        assert_eq!(found(extension_schema_container_fields, &file), 1);
    }

    /// ISO 19005-2 section 6.6.2.3.3's Table 4: a property's category is a closed choice of
    /// `internal` and `external`, and a value in other letter case is reported with the one it
    /// means, anything else with none (ADR 4813).
    #[test]
    fn a_property_category_is_one_of_its_closed_choices_two_values() {
        let stated = "<pdfaProperty:category>internal</pdfaProperty:category>";
        let with = |category: &str| {
            let description = DESCRIPTION.replace(stated, category);
            schema_packet("ex", "http://example.test/ns/", &description)
        };
        let external = with("<pdfaProperty:category>external</pdfaProperty:category>");
        assert_eq!(
            found(extension_schema_container_fields, &document(&external)),
            0
        );
        for (category, meant) in [
            (
                "<pdfaProperty:category>Internal</pdfaProperty:category>",
                Some("internal"),
            ),
            (
                "<pdfaProperty:category>EXTERNAL</pdfaProperty:category>",
                Some("external"),
            ),
            (
                "<pdfaProperty:category>Intern</pdfaProperty:category>",
                None,
            ),
            (
                "<pdfaProperty:category><rdf:Bag/></pdfaProperty:category>",
                None,
            ),
        ] {
            let packet = with(category);
            assert_eq!(
                found(extension_schema_container_fields, &document(&packet)),
                1,
                "{category}"
            );
            let faults = extension_container_fields(packet.as_bytes());
            assert_eq!(faults.len(), 1, "{category}");
            assert_eq!(faults[0].restated, meant, "{category}");
            assert!(!faults[0].misspelled, "{category}");
            // A category naming no value is content the file lacks, so its description is the
            // one a converter cuts; one in other letter case is corrected in place.
            let cut: Vec<usize> = if meant.is_some() { vec![] } else { vec![0] };
            assert_eq!(
                incomplete_schema_descriptions(packet.as_bytes()),
                Some(cut),
                "{category}"
            );
        }
        // The attribute spelling of the same field, as the PDF/UA-2 samples write it, is held to
        // the same list.
        let attribute = schema_packet(
            "ex",
            "http://example.test/ns/",
            r#"<pdfaExtension:schemas><rdf:Bag><rdf:li rdf:parseType="Resource">
      <pdfaSchema:schema>Example</pdfaSchema:schema>
      <pdfaSchema:namespaceURI>http://example.test/ns/</pdfaSchema:namespaceURI>
      <pdfaSchema:prefix>ex</pdfaSchema:prefix>
      <pdfaSchema:property><rdf:Seq><rdf:li pdfaProperty:name="Serial"
        pdfaProperty:valueType="Text" pdfaProperty:category="Internal"
        pdfaProperty:description="A serial number"/></rdf:Seq></pdfaSchema:property>
    </rdf:li></rdf:Bag></pdfaExtension:schemas>"#,
        );
        let faults = extension_container_fields(attribute.as_bytes());
        assert_eq!(
            faults
                .iter()
                .map(|fault| fault.restated)
                .collect::<Vec<_>>(),
            vec![Some("internal")],
            "{attribute}"
        );
    }

    /// ISO 19005-2 section 6.6.2.3.1: a structure carries the fields its value type describes.
    ///
    /// The description is [`DESCRIPTION`] with `Serial` retyped from `Text` to its own `Machine`,
    /// so the packet describes the type, uses it, and the row has something to hold the value to.
    #[test]
    fn a_structure_carries_only_the_fields_its_extension_value_type_describes() {
        let machine = DESCRIPTION.replace(
            "<pdfaProperty:valueType>Text</pdfaProperty:valueType>",
            "<pdfaProperty:valueType>Machine</pdfaProperty:valueType>",
        );
        let stated = |field: &str, description: &str| {
            document(&schema_packet(
                "ex",
                "http://example.test/ns/",
                &format!(
                    "<ex:Serial rdf:parseType=\"Resource\" \
                     xmlns:mc=\"http://example.test/ns/machine#\">{field}</ex:Serial>\n\
                     {description}"
                ),
            ))
        };

        let described = stated("<mc:model>A17</mc:model>", &machine);
        assert_eq!(found(extension_schema_structure_fields, &described), 0);

        let undescribed = stated("<mc:colour>red</mc:colour>", &machine);
        assert_eq!(found(extension_schema_structure_fields, &undescribed), 1);

        // A field in the right namespace by name only: `pdfaType:namespaceURI` is what says
        // where a field of this type is named, so the same local name elsewhere is not it.
        let elsewhere = stated(
            "<other:model xmlns:other=\"http://example.test/other#\">A17</other:model>",
            &machine,
        );
        assert_eq!(found(extension_schema_structure_fields, &elsewhere), 1);
    }

    /// `TechNote 0010`'s A029 read as an empty array, which is the corpus witness's shape.
    ///
    /// `6-6-2-3-3-t03-fail-b` omits `pdfaType:field` and then states a field of that type. A029
    /// allows the omission, so the container row says nothing; the empty array it is read as is
    /// what this row holds the packet to, and that is why the document is a failure rather than a
    /// conforming file.
    #[test]
    fn a_value_type_describing_no_field_admits_none() {
        let fieldless = DESCRIPTION
            .replace(
                "<pdfaProperty:valueType>Text</pdfaProperty:valueType>",
                "<pdfaProperty:valueType>Machine</pdfaProperty:valueType>",
            )
            .replace(
                "<pdfaType:field><rdf:Seq><rdf:li rdf:parseType=\"Resource\">
          <pdfaField:name>model</pdfaField:name>
          <pdfaField:valueType>Text</pdfaField:valueType>
          <pdfaField:description>The model</pdfaField:description>
        </rdf:li></rdf:Seq></pdfaType:field>",
                "",
            );
        let file = document(&schema_packet(
            "ex",
            "http://example.test/ns/",
            &format!(
                "<ex:Serial rdf:parseType=\"Resource\" \
                 xmlns:mc=\"http://example.test/ns/machine#\">\
                 <mc:model>A17</mc:model></ex:Serial>\n{fieldless}"
            ),
        ));
        assert_eq!(
            found(extension_schema_container_fields, &file),
            0,
            "A029 allows the absent pdfaType:field"
        );
        assert_eq!(found(extension_schema_structure_fields, &file), 1);
    }

    /// A description too short to say what a field *is* is the container row's finding, not this
    /// one's.
    ///
    /// Three of the four documents in the seven read corpora that reach this rule are of this
    /// shape — a type with no `pdfaType:namespaceURI`, or a field description with no
    /// `pdfaField:name` — and the container row already fails each. Both halves are asserted here
    /// because both are ways a description stops being one.
    #[test]
    fn an_incomplete_value_type_is_the_container_rows_finding() {
        let machine = DESCRIPTION.replace(
            "<pdfaProperty:valueType>Text</pdfaProperty:valueType>",
            "<pdfaProperty:valueType>Machine</pdfaProperty:valueType>",
        );
        let stated = |description: &str| {
            document(&schema_packet(
                "ex",
                "http://example.test/ns/",
                &format!(
                    "<ex:Serial rdf:parseType=\"Resource\" \
                     xmlns:mc=\"http://example.test/ns/machine#\">\
                     <mc:colour>red</mc:colour></ex:Serial>\n{description}"
                ),
            ))
        };

        for gone in [
            "<pdfaType:namespaceURI>http://example.test/ns/machine#</pdfaType:namespaceURI>",
            "<pdfaField:name>model</pdfaField:name>",
        ] {
            let file = stated(&machine.replace(gone, ""));
            assert_eq!(
                found(extension_schema_container_fields, &file),
                1,
                "removing {gone}"
            );
            assert_eq!(
                found(extension_schema_structure_fields, &file),
                0,
                "removing {gone}"
            );
        }
    }

    /// A property whose value type is not one the packet describes is not this row's question.
    ///
    /// `DESCRIPTION` types `Serial` as `Text`, so a structure stated for it is judged by nothing
    /// here: whether `Text` is a type the XMP Specification defines is
    /// [`extension_property_value_types_are_defined`]'s question.
    #[test]
    fn a_property_typed_outside_the_description_is_passed_over() {
        let file = document(&schema_packet(
            "ex",
            "http://example.test/ns/",
            &format!(
                "<ex:Serial rdf:parseType=\"Resource\" \
                 xmlns:mc=\"http://example.test/ns/machine#\">\
                 <mc:colour>red</mc:colour></ex:Serial>\n{DESCRIPTION}"
            ),
        ));
        assert_eq!(found(extension_schema_structure_fields, &file), 0);
    }

    /// ISO 19005-2 section 6.6.2.3.3 draws a property's value type from the XMP Specification or
    /// from the custom types the same extension schema defines, and Table 6 says the same of
    /// `pdfaField:valueType` (ADR 4918).
    ///
    /// Calibrated both ways: each of the specification's forms its own tables use, and a custom
    /// type the same description defines, is admitted; a name neither defines, a custom type a
    /// letter-case away, and a choice of a structure are each named.
    #[test]
    fn a_value_type_is_one_the_xmp_specification_or_its_own_schema_defines() {
        let own = ["Machine".to_owned()];
        for admitted in [
            "Text",
            " Integer ",
            "Lang Alt",
            "Bag ProperName",
            "Seq ResourceEvent",
            "Alt Thumbnail",
            "Open Choice of Integer",
            "Closed Choice of Text",
            "Bag Open Choice of Text",
            "Closed Choice",
            "Machine",
            "Seq Machine",
        ] {
            assert!(value_type_is_defined(admitted, &own), "{admitted}");
        }
        for named in [
            "mailaddress",
            "machine",
            "text",
            "Open Choice of Dimensions",
            "Bag",
            "",
        ] {
            assert!(!value_type_is_defined(named, &own), "{named}");
        }
    }

    /// The row reports a property typed by a name nothing defines, and a field likewise, and
    /// nothing in the fixture's own description, whose `Serial` is `Text` (ADR 4918).
    #[test]
    fn an_undefined_value_type_is_named_where_it_is_stated() {
        let clean = document(&schema_packet("ex", "http://example.test/ns/", DESCRIPTION));
        assert_eq!(found(extension_property_value_types_are_defined, &clean), 0);
        let undefined = DESCRIPTION.replacen(">Text<", ">mailaddress<", 1);
        assert_ne!(
            undefined, DESCRIPTION,
            "the fixture states Text as an element's text"
        );
        let file = document(&schema_packet("ex", "http://example.test/ns/", &undefined));
        assert_eq!(found(extension_property_value_types_are_defined, &file), 1);
        assert_eq!(
            incomplete_schema_descriptions(
                schema_packet("ex", "http://example.test/ns/", &undefined).as_bytes()
            ),
            Some(vec![0]),
            "the description is the converter's to cut"
        );
    }

    /// The table is sorted and free of repeats, which is what makes a lookup in it answerable.
    #[test]
    fn every_predefined_schema_lists_its_properties_once() {
        for schema in PREDEFINED {
            let mut names: Vec<&str> = schema.properties.iter().map(|(name, _, _)| *name).collect();
            let stated = names.len();
            names.sort_unstable();
            names.dedup();
            assert_eq!(names.len(), stated, "{} repeats a property", schema.name);
            assert_ne!(schema.uri, "");
        }
    }

    /// The date check, calibrated both ways: the six profiles the XMP Specification lists and
    /// the forms ISO/WD 8601-1 defines beyond them are admitted; what neither defines is refused
    /// with the form named. `crate::iso_8601`'s own tests hold the grammar clause by clause; this
    /// one holds the seam — that the row asks it, trims first, and prints its answer.
    #[test]
    fn a_date_is_any_form_the_working_draft_defines_and_nothing_else() {
        for admitted in [
            // The XMP Specification's six profiles.
            "2016",
            "2016-02",
            "2016-02-01",
            "2016-02-01T13:19Z",
            "2016-02-01T13:19:21+01:00",
            "2016-02-01T13:19:21.5-06:00",
            // Forms the WD defines that the six profiles do not: `doc/questions/Q53`'s own
            // example, a local time, a difference in hours alone, an ordinal and a week date.
            "20260910",
            "2026-09-10T10:15:30",
            "2026-09-10T10:15:30.000+03",
            "2026-253",
            "2026-W37-4T10:15Z",
            // Surrounding white space is the element's, not the value's.
            " 2016-02-01 ",
            "",
        ] {
            assert!(Lexical::Date.accepts(admitted), "{admitted}");
        }
        for (refused, because) in [
            ("Date: 2016-02-01T13:19:21+01:00", "with a space"),
            ("D:20221116191452+00'00", "with 'D' after the year"),
            ("2016-02-01 13:19:21", "with a space"),
            ("2016-02-01T13:19:21Z+01:00", "after the UTC designator"),
            ("16-02-01", "a run of 2 digits"),
            ("2016-2-1", "a run of 1 digit(s) after the year's hyphen"),
            (
                "2016-02-01T13:19:21.Z",
                "a decimal sign followed by no digit",
            ),
            ("2016-13-01", "a month of 13"),
            (
                "2016-02-01T13:19:21+0100",
                "basic and extended format mixed",
            ),
        ] {
            let phrase = Lexical::Date
                .refused(refused)
                .unwrap_or_else(|| panic!("{refused} was admitted"));
            assert!(phrase.starts_with(", "), "{phrase:?}");
            assert!(phrase.contains(because), "{refused}: {phrase:?}");
        }
        assert_eq!(
            Lexical::Integer.refused("x").as_deref(),
            Some(""),
            "every other type refuses without a phrase of its own"
        );
    }

    /// ISO 19005-2 section 6.6.4, read off a packet spelled the way a producer spells one.
    #[test]
    fn a_part_two_identification_is_read_and_its_level_is_checked_against_the_target() {
        let file = document(&packet(
            "http://www.aiim.org/pdfa/ns/id/",
            "<pdfaid:part>2</pdfaid:part>\n<pdfaid:conformance>B</pdfaid:conformance>",
        ));
        assert_eq!(found(catalog_metadata_stream, &file), 0);
        assert_eq!(found(xmp_packets_well_formed, &file), 0);
        assert_eq!(found(identification_part_two, &file), 0);
        assert_eq!(found(identification_conformance_level, &file), 0);
        assert_eq!(
            found(identification_declares_level_a, &file),
            1,
            "the file claims Level B, and the Level A row is the one that binds only 2a"
        );
        assert_eq!(
            found(identification_part_four, &file),
            1,
            "a part 2 claim is not a part 4 claim"
        );
    }

    /// The two parts print the schema's namespace with different schemes, and both are the schema.
    #[test]
    fn either_printing_of_the_namespace_names_the_same_schema() {
        for namespace in [
            "http://www.aiim.org/pdfa/ns/id/",
            "https://www.aiim.org/pdfa/ns/id/",
        ] {
            let file = document(&packet(
                namespace,
                "<pdfaid:part>4</pdfaid:part>\n<pdfaid:rev>2020</pdfaid:rev>",
            ));
            assert_eq!(found(identification_part_four, &file), 0, "{namespace}");
            assert_eq!(found(identification_revision_year, &file), 0, "{namespace}");
            assert_eq!(
                found(identification_states_no_flavour, &file),
                0,
                "{namespace}: a plain PDF/A-4 file states no conformance property"
            );
            assert_eq!(
                found(identification_declares_flavour_f, &file),
                1,
                "{namespace}: and therefore does not claim to be PDF/A-4f"
            );
        }
    }

    /// A revision that is not four digits is not the year ISO 19005-4 section 6.7.3 asks for.
    #[test]
    fn a_revision_year_is_four_digits_and_nothing_else() {
        let file = document(&packet(
            "http://www.aiim.org/pdfa/ns/id/",
            "<pdfaid:part>4</pdfaid:part>\n<pdfaid:rev>20</pdfaid:rev>",
        ));
        assert_eq!(found(identification_revision_year, &file), 1);
    }

    /// ISO 19005-4 section 6.7.3 as erratum #253 rewords it: the year of the revision, not any
    /// year.
    ///
    /// Part 4 has one revision and it was published in 2020, so a four-digit year that is not
    /// that one names no edition of the part that exists — which is why 2018 is refused here and
    /// was accepted before the erratum was read.
    #[test]
    fn a_revision_year_names_the_revision_the_part_actually_has() {
        let year = |stated: &str| {
            document(&packet(
                "http://www.aiim.org/pdfa/ns/id/",
                &format!("<pdfaid:part>4</pdfaid:part>\n<pdfaid:rev>{stated}</pdfaid:rev>"),
            ))
        };
        assert_eq!(found(identification_revision_year, &year("2020")), 0);
        assert_eq!(
            found(identification_revision_year, &year("2018")),
            1,
            "no revision of ISO 19005-4 is dated 2018"
        );
    }

    /// ISO 19005-2 section 6.6.4 and ISO 19005-4 section 6.7.3: the one prefix both parts make
    /// binding.
    ///
    /// The failing spelling is part 4's own Table 2, which erratum #123 records as an error: the
    /// table gives the conformance property a `pdfa` prefix in a schema whose required prefix the
    /// same table gives as `pdfaid`.
    #[test]
    fn the_identification_schema_is_spelled_with_the_prefix_its_subclause_requires() {
        let correct = document(&packet(
            "http://www.aiim.org/pdfa/ns/id/",
            "<pdfaid:part>4</pdfaid:part>\n<pdfaid:rev>2020</pdfaid:rev>",
        ));
        assert_eq!(found(identification_schema_prefix, &correct), 0);

        let wrong = document(
            "<?xpacket begin=\"\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
             <x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
             <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
             <rdf:Description rdf:about=\"\" \
             xmlns:pdfa=\"http://www.aiim.org/pdfa/ns/id/\" \
             pdfa:part=\"4\" pdfa:rev=\"2020\"/>\n\
             </rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>",
        );
        assert_eq!(
            found(identification_schema_prefix, &wrong),
            2,
            "both properties are in the identification namespace under the wrong prefix"
        );
    }

    /// The target an embedded file's own packet claims, which is how `document_level.rs` knows
    /// which of the six to hold it to.
    #[test]
    fn a_file_names_the_target_it_asks_to_be_judged_against() {
        let claiming =
            |properties: &str| document(&packet("http://www.aiim.org/pdfa/ns/id/", properties));
        assert_eq!(
            declared_target(&claiming("<pdfaid:part>4</pdfaid:part>")),
            Some(Target::Four(Flavour::Plain)),
            "section 6.7.3 reserves the conformance property for the two annexes, so stating none \
            is \
             the plain profile exactly"
        );
        assert_eq!(
            declared_target(&claiming(
                "<pdfaid:part>4</pdfaid:part>\n<pdfaid:conformance>F</pdfaid:conformance>"
            )),
            Some(Target::Four(Flavour::F))
        );
        assert_eq!(
            declared_target(&claiming(
                "<pdfaid:part>2</pdfaid:part>\n<pdfaid:conformance>A</pdfaid:conformance>"
            )),
            Some(Target::Two(Level::A))
        );
        assert_eq!(
            declared_target(&claiming("<pdfaid:part>2</pdfaid:part>")),
            Some(Target::Two(Level::B)),
            "an unqualified part 2 claim is read at the weakest level it could mean"
        );
        assert_eq!(
            declared_target(&claiming("<pdfaid:part>1</pdfaid:part>")),
            None,
            "part 1 is not a target, so a file claiming it is not judged here"
        );
        assert_eq!(declared_target(&document("")), None);
    }

    /// A file with no metadata stream fails the stream row and every claim that would rest on it.
    #[test]
    fn a_file_with_no_metadata_stream_makes_no_claim_at_all() {
        let file = document("");
        assert_eq!(found(catalog_metadata_stream, &file), 1);
        assert_eq!(found(identification_part_two, &file), 1);
        assert_eq!(found(identification_conformance_level, &file), 1);
        assert_eq!(
            found(xmp_packets_well_formed, &file),
            0,
            "there is no metadata stream to be malformed"
        );
        assert_eq!(
            found(identification_states_no_flavour, &file),
            0,
            "and a file claiming nothing has not claimed a flavour"
        );
    }

    /// A packet whose XML does not close is not well-formed, and the row that says so is the one
    /// about packets rather than the one about the catalog's entry.
    #[test]
    fn a_malformed_packet_is_caught_by_the_well_formedness_row() {
        let file = document("<?xpacket begin=\"\"?>\n<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">");
        assert_eq!(found(catalog_metadata_stream, &file), 0);
        assert_eq!(found(xmp_packets_well_formed, &file), 1);
    }

    /// The two deprecated header attributes, in each of the encodings ISO 16684-1 permits.
    #[test]
    fn the_deprecated_header_attributes_are_found_whatever_the_packet_is_encoded_in() {
        let clean = b"<?xpacket begin=\"\" id=\"W5M0Mp\"?><x:xmpmeta/>";
        let header = packet_header(clean).unwrap_or_default();
        assert!(!states_attribute(&header, b"bytes"));
        assert!(!states_attribute(&header, b"encoding"));

        let stated = b"<?xpacket begin=\"\" id=\"W5M0Mp\" bytes=\"120\" encoding=\"UTF-8\"?>";
        let header = packet_header(stated).unwrap_or_default();
        assert!(states_attribute(&header, b"bytes"));
        assert!(states_attribute(&header, b"encoding"));

        // The same header as UTF-16LE. Dropping the NUL padding is what makes one scan serve all
        // three of the encodings the XMP standard permits.
        let wide: Vec<u8> = stated.iter().flat_map(|byte| [*byte, 0]).collect();
        let header = packet_header(&wide).unwrap_or_default();
        assert!(states_attribute(&header, b"bytes"));

        // A value that merely contains the word is not the attribute.
        let innocent = b"<?xpacket begin=\"\" id=\"bytes and encoding\"?>";
        let header = packet_header(innocent).unwrap_or_default();
        assert!(!states_attribute(&header, b"bytes"));
        assert!(!states_attribute(&header, b"encoding"));
    }

    /// And the row wired to that scan reports both attributes of one packet separately.
    #[test]
    fn a_header_stating_both_attributes_is_reported_twice() {
        let file = document(
            "<?xpacket begin=\"\" bytes=\"7\" encoding=\"UTF-8\"?>\n\
             <x:xmpmeta xmlns:x=\"adobe:ns:meta/\"></x:xmpmeta>\n<?xpacket end=\"w\"?>",
        );
        assert_eq!(found(xmp_packet_header_attributes, &file), 2);
    }

    /// A packet whose catalog metadata states one `xmpMM:History` entry with these fields.
    ///
    /// The shape is the one every producer writes and the one the corpus's own provenance
    /// witnesses use: a `rdf:Seq` of `rdf:parseType="Resource"` items whose fields are in the
    /// XMP Specification's `ResourceEvent` namespace.
    fn history(fields: &str) -> Document {
        document(&format!(
            "<?xpacket begin=\"\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
             <x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
             <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
             <rdf:Description rdf:about=\"\" \
             xmlns:xmpMM=\"http://ns.adobe.com/xap/1.0/mm/\" \
             xmlns:stEvt=\"http://ns.adobe.com/xap/1.0/sType/ResourceEvent#\">\n\
             <xmpMM:History><rdf:Seq><rdf:li rdf:parseType=\"Resource\">\n{fields}\n\
             </rdf:li></rdf:Seq></xmpMM:History>\n\
             </rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>"
        ))
    }

    /// ISO 19005-2 section 6.6.2.3.1 holds a `ResourceEvent` to the five fields the September
    /// 2005 edition's table defines (`doc/adr/2295`): `changed`, a later edition's field and the
    /// one Adobe's applications write into every event, makes the item no value of that type,
    /// and the five alone are one.
    #[test]
    fn a_resource_event_is_held_to_the_fields_of_the_2005_edition() {
        let five = history(
            "<stEvt:action>saved</stEvt:action>\n\
             <stEvt:instanceID>xmp.iid:1</stEvt:instanceID>\n\
             <stEvt:parameters>by hand</stEvt:parameters>\n\
             <stEvt:softwareAgent>Adobe Illustrator CS5.1</stEvt:softwareAgent>\n\
             <stEvt:when>2012-01-03T09:44:09-06:00</stEvt:when>",
        );
        assert_eq!(found(properties_use_known_schemas, &five), 0);
        let changed = history(
            "<stEvt:action>saved</stEvt:action>\n\
             <stEvt:when>2012-01-03T09:44:09-06:00</stEvt:when>\n\
             <stEvt:changed>/</stEvt:changed>",
        );
        assert_eq!(found(properties_use_known_schemas, &changed), 1);
        let misplaced = history(
            "<stRef:instanceID xmlns:stRef=\"http://ns.adobe.com/xap/1.0/sType/ResourceRef#\">x</stRef:instanceID>",
        );
        assert_eq!(
            found(properties_use_known_schemas, &misplaced),
            1,
            "a field is the type's only in the type's own namespace"
        );
    }

    /// One structured value of a predefined property, in a packet of its own: the property under
    /// `prefix`, and `fields` in an item of the array `array` names or, with none, in the property
    /// itself, under a field namespace bound to `field_prefix`.
    fn structured(
        (prefix, namespace, property): (&str, &str, &str),
        array: Option<&str>,
        (field_prefix, field_namespace): (&str, &str),
        fields: &str,
    ) -> Document {
        let binding = format!("xmlns:{field_prefix}=\"{field_namespace}\"");
        let value = match array {
            Some(kind) => format!(
                "<{prefix}:{property}><rdf:{kind}><rdf:li rdf:parseType=\"Resource\" {binding}>\
                 {fields}</rdf:li></rdf:{kind}></{prefix}:{property}>"
            ),
            None => format!(
                "<{prefix}:{property} rdf:parseType=\"Resource\" {binding}>{fields}\
                 </{prefix}:{property}>"
            ),
        };
        document(&schema_packet(prefix, namespace, &value))
    }

    /// One property the September 2005 edition gives a structured type, stated with fields its
    /// type's table defines.
    struct StructuredCase {
        /// The schema's prefix, namespace, and the property.
        property: (&'static str, &'static str, &'static str),
        /// The array the property is, or `None` for a structure on its own.
        array: Option<&'static str>,
        /// The field namespace's prefix and URI.
        field_namespace: (&'static str, &'static str),
        /// The fields, as the packet states them.
        fields: &'static str,
    }

    /// Every property of the edition whose value is a structure or an array of one, each with
    /// its type's fields (`doc/adr/2318`).
    const STRUCTURED_CASES: &[StructuredCase] = &[
        StructuredCase {
            property: ("xmp", "http://ns.adobe.com/xap/1.0/", "Thumbnails"),
            array: Some("Alt"),
            field_namespace: ("xmpGImg", "http://ns.adobe.com/xap/1.0/g/img/"),
            fields: "<xmpGImg:format>JPEG</xmpGImg:format><xmpGImg:width>256</xmpGImg:width>\
                 <xmpGImg:height>256</xmpGImg:height><xmpGImg:image>/9j/</xmpGImg:image>",
        },
        StructuredCase {
            property: ("xmpBJ", "http://ns.adobe.com/xap/1.0/bj/", "JobRef"),
            array: Some("Bag"),
            field_namespace: ("stJob", "http://ns.adobe.com/xap/1.0/sType/Job#"),
            fields: "<stJob:name>Proof</stJob:name><stJob:id>7</stJob:id>\
                 <stJob:url>file:///jobs/7</stJob:url>",
        },
        StructuredCase {
            property: ("xmpTPg", "http://ns.adobe.com/xap/1.0/t/pg/", "MaxPageSize"),
            array: None,
            field_namespace: ("stDim", "http://ns.adobe.com/xap/1.0/sType/Dimensions#"),
            fields: "<stDim:w>8.5</stDim:w><stDim:h>11</stDim:h><stDim:unit>inch</stDim:unit>",
        },
        StructuredCase {
            property: ("xmpTPg", "http://ns.adobe.com/xap/1.0/t/pg/", "Fonts"),
            array: Some("Bag"),
            field_namespace: ("stFnt", "http://ns.adobe.com/xap/1.0/sType/Font#"),
            fields: "<stFnt:fontName>Minion-Regular</stFnt:fontName>\
                 <stFnt:fontFamily>Minion</stFnt:fontFamily>\
                 <stFnt:fontFace>Regular</stFnt:fontFace><stFnt:fontType>Type 1</stFnt:fontType>\
                 <stFnt:versionString>1</stFnt:versionString>\
                 <stFnt:composite>False</stFnt:composite>\
                 <stFnt:fontFileName>Minion.pfb</stFnt:fontFileName><stFnt:childFontFiles>\
                 <rdf:Seq><rdf:li>a</rdf:li></rdf:Seq></stFnt:childFontFiles>",
        },
        StructuredCase {
            property: ("xmpTPg", "http://ns.adobe.com/xap/1.0/t/pg/", "Colorants"),
            array: Some("Seq"),
            field_namespace: ("xmpG", "http://ns.adobe.com/xap/1.0/g/"),
            fields: "<xmpG:swatchName>Black</xmpG:swatchName><xmpG:mode>CMYK</xmpG:mode>\
                 <xmpG:type>PROCESS</xmpG:type><xmpG:cyan>0</xmpG:cyan>\
                 <xmpG:magenta>0</xmpG:magenta><xmpG:yellow>0</xmpG:yellow>\
                 <xmpG:black>100</xmpG:black>",
        },
        StructuredCase {
            property: (
                "xmpDM",
                "http://ns.adobe.com/xmp/1.0/DynamicMedia/",
                "videoFrameSize",
            ),
            array: None,
            field_namespace: ("stDim", "http://ns.adobe.com/xap/1.0/sType/Dimensions#"),
            fields: "<stDim:w>8.5</stDim:w><stDim:h>11</stDim:h><stDim:unit>inch</stDim:unit>",
        },
        StructuredCase {
            property: (
                "xmpDM",
                "http://ns.adobe.com/xmp/1.0/DynamicMedia/",
                "videoAlphaPremultipleColor",
            ),
            array: None,
            field_namespace: ("xmpG", "http://ns.adobe.com/xap/1.0/g/"),
            fields: "<xmpG:mode>RGB</xmpG:mode><xmpG:red>0</xmpG:red><xmpG:green>0</xmpG:green>\
                 <xmpG:blue>0</xmpG:blue><xmpG:L>0</xmpG:L><xmpG:A>0</xmpG:A><xmpG:B>0</xmpG:B>",
        },
        StructuredCase {
            property: (
                "xmpDM",
                "http://ns.adobe.com/xmp/1.0/DynamicMedia/",
                "projectRef",
            ),
            array: None,
            field_namespace: ("xmpDM", "http://ns.adobe.com/xmp/1.0/DynamicMedia/"),
            fields: "<xmpDM:type>movie</xmpDM:type><xmpDM:path>file:///p</xmpDM:path>",
        },
        StructuredCase {
            property: (
                "xmpDM",
                "http://ns.adobe.com/xmp/1.0/DynamicMedia/",
                "startTimecode",
            ),
            array: None,
            field_namespace: ("xmpDM", "http://ns.adobe.com/xmp/1.0/DynamicMedia/"),
            fields: "<xmpDM:timeFormat>25Timecode</xmpDM:timeFormat>\
                 <xmpDM:timeValue>00:00:00:00</xmpDM:timeValue>",
        },
        StructuredCase {
            property: (
                "xmpDM",
                "http://ns.adobe.com/xmp/1.0/DynamicMedia/",
                "altTimecode",
            ),
            array: None,
            field_namespace: ("xmpDM", "http://ns.adobe.com/xmp/1.0/DynamicMedia/"),
            fields: "<xmpDM:timeFormat>25Timecode</xmpDM:timeFormat>",
        },
        StructuredCase {
            property: (
                "xmpDM",
                "http://ns.adobe.com/xmp/1.0/DynamicMedia/",
                "duration",
            ),
            array: None,
            field_namespace: ("xmpDM", "http://ns.adobe.com/xmp/1.0/DynamicMedia/"),
            fields: "<xmpDM:value>50</xmpDM:value><xmpDM:scale>1/25</xmpDM:scale>",
        },
        StructuredCase {
            property: (
                "xmpDM",
                "http://ns.adobe.com/xmp/1.0/DynamicMedia/",
                "introTime",
            ),
            array: None,
            field_namespace: ("xmpDM", "http://ns.adobe.com/xmp/1.0/DynamicMedia/"),
            fields: "<xmpDM:value>50</xmpDM:value><xmpDM:scale>1/25</xmpDM:scale>",
        },
        StructuredCase {
            property: (
                "xmpDM",
                "http://ns.adobe.com/xmp/1.0/DynamicMedia/",
                "outCue",
            ),
            array: None,
            field_namespace: ("xmpDM", "http://ns.adobe.com/xmp/1.0/DynamicMedia/"),
            fields: "<xmpDM:value>50</xmpDM:value><xmpDM:scale>1/25</xmpDM:scale>",
        },
        StructuredCase {
            property: (
                "xmpDM",
                "http://ns.adobe.com/xmp/1.0/DynamicMedia/",
                "relativeTimestamp",
            ),
            array: None,
            field_namespace: ("xmpDM", "http://ns.adobe.com/xmp/1.0/DynamicMedia/"),
            fields: "<xmpDM:value>50</xmpDM:value><xmpDM:scale>1/25</xmpDM:scale>",
        },
        StructuredCase {
            property: (
                "xmpDM",
                "http://ns.adobe.com/xmp/1.0/DynamicMedia/",
                "markers",
            ),
            array: Some("Seq"),
            field_namespace: ("xmpDM", "http://ns.adobe.com/xmp/1.0/DynamicMedia/"),
            fields: "<xmpDM:startTime rdf:parseType=\"Resource\"><xmpDM:value>50</xmpDM:value>\
                 <xmpDM:scale>1/25</xmpDM:scale></xmpDM:startTime>\
                 <xmpDM:duration rdf:parseType=\"Resource\"><xmpDM:value>50</xmpDM:value>\
                 <xmpDM:scale>1/25</xmpDM:scale></xmpDM:duration><xmpDM:comment>c</xmpDM:comment>\
                 <xmpDM:name>One</xmpDM:name><xmpDM:location>file:///m</xmpDM:location>\
                 <xmpDM:target>Start</xmpDM:target><xmpDM:type>Chapter</xmpDM:type>",
        },
        StructuredCase {
            property: (
                "xmpDM",
                "http://ns.adobe.com/xmp/1.0/DynamicMedia/",
                "contributedMedia",
            ),
            array: Some("Bag"),
            field_namespace: ("xmpDM", "http://ns.adobe.com/xmp/1.0/DynamicMedia/"),
            fields: "<xmpDM:startTime rdf:parseType=\"Resource\"><xmpDM:value>50</xmpDM:value>\
                 <xmpDM:scale>1/25</xmpDM:scale></xmpDM:startTime>\
                 <xmpDM:duration rdf:parseType=\"Resource\"><xmpDM:value>50</xmpDM:value>\
                 <xmpDM:scale>1/25</xmpDM:scale></xmpDM:duration>\
                 <xmpDM:path>file:///a</xmpDM:path><xmpDM:track>1</xmpDM:track>\
                 <xmpDM:managed>False</xmpDM:managed>\
                 <xmpDM:webStatement>http://example.test/</xmpDM:webStatement>",
        },
        StructuredCase {
            property: (
                "xmpDM",
                "http://ns.adobe.com/xmp/1.0/DynamicMedia/",
                "timeScaleParams",
            ),
            array: None,
            field_namespace: ("xmpDM", "http://ns.adobe.com/xmp/1.0/DynamicMedia/"),
            fields: "<xmpDM:quality>High</xmpDM:quality><xmpDM:frameSize>1</xmpDM:frameSize>\
                 <xmpDM:frameOverlappingPercentage>2</xmpDM:frameOverlappingPercentage>",
        },
        StructuredCase {
            property: (
                "xmpDM",
                "http://ns.adobe.com/xmp/1.0/DynamicMedia/",
                "resampleParams",
            ),
            array: None,
            field_namespace: ("xmpDM", "http://ns.adobe.com/xmp/1.0/DynamicMedia/"),
            fields: "<xmpDM:quality>Low</xmpDM:quality>",
        },
        StructuredCase {
            property: (
                "xmpDM",
                "http://ns.adobe.com/xmp/1.0/DynamicMedia/",
                "beatSpliceParams",
            ),
            array: None,
            field_namespace: ("xmpDM", "http://ns.adobe.com/xmp/1.0/DynamicMedia/"),
            fields: "<xmpDM:useFileBeatsMarker>True</xmpDM:useFileBeatsMarker>\
                 <xmpDM:riseInDecibel>3</xmpDM:riseInDecibel>\
                 <xmpDM:riseInTimeDuration rdf:parseType=\"Resource\">\
                 <xmpDM:value>50</xmpDM:value><xmpDM:scale>1/25</xmpDM:scale>\
                 </xmpDM:riseInTimeDuration>",
        },
        StructuredCase {
            property: ("exif", "http://ns.adobe.com/exif/1.0/", "Flash"),
            array: None,
            field_namespace: ("exif", "http://ns.adobe.com/exif/1.0/"),
            fields: "<exif:Fired>False</exif:Fired><exif:Return>0</exif:Return>\
                 <exif:Mode>2</exif:Mode><exif:Function>False</exif:Function>\
                 <exif:RedEyeMode>False</exif:RedEyeMode>",
        },
        StructuredCase {
            property: ("exif", "http://ns.adobe.com/exif/1.0/", "OECF"),
            array: None,
            field_namespace: ("exif", "http://ns.adobe.com/exif/1.0/"),
            fields: "<exif:Columns>1</exif:Columns><exif:Rows>1</exif:Rows><exif:Names><rdf:Seq>\
                 <rdf:li>n</rdf:li></rdf:Seq></exif:Names><exif:Values><rdf:Seq>\
                 <rdf:li>1/2</rdf:li></rdf:Seq></exif:Values>",
        },
        StructuredCase {
            property: (
                "exif",
                "http://ns.adobe.com/exif/1.0/",
                "SpatialFrequencyResponse",
            ),
            array: None,
            field_namespace: ("exif", "http://ns.adobe.com/exif/1.0/"),
            fields: "<exif:Columns>1</exif:Columns><exif:Rows>1</exif:Rows><exif:Names><rdf:Seq>\
                 <rdf:li>n</rdf:li></rdf:Seq></exif:Names><exif:Values><rdf:Seq>\
                 <rdf:li>1/2</rdf:li></rdf:Seq></exif:Values>",
        },
        StructuredCase {
            property: ("exif", "http://ns.adobe.com/exif/1.0/", "CFAPattern"),
            array: None,
            field_namespace: ("exif", "http://ns.adobe.com/exif/1.0/"),
            fields: "<exif:Columns>1</exif:Columns><exif:Rows>1</exif:Rows><exif:Values><rdf:Seq>\
                 <rdf:li>0</rdf:li></rdf:Seq></exif:Values>",
        },
        StructuredCase {
            property: (
                "exif",
                "http://ns.adobe.com/exif/1.0/",
                "DeviceSettingDescription",
            ),
            array: None,
            field_namespace: ("exif", "http://ns.adobe.com/exif/1.0/"),
            fields: "<exif:Columns>1</exif:Columns><exif:Rows>1</exif:Rows><exif:Settings><rdf:Seq>\
                 <rdf:li>s</rdf:li></rdf:Seq></exif:Settings>",
        },
    ];

    /// ISO 19005-2 section 6.6.2.3.1 holds the September 2005 edition's other structured types to
    /// their fields as it holds Media Management's (`doc/adr/2318`).
    ///
    /// Each case is stated with the fields its type's table defines and then with one field more
    /// that it does not: the first is clean and the second is one finding, so a type missing from
    /// the table, or a property pointing at the wrong one, shows as a count that is not the
    /// expected one.
    #[test]
    fn every_structured_type_of_the_2005_edition_is_held_to_its_fields() {
        for case in STRUCTURED_CASES {
            let clean = structured(case.property, case.array, case.field_namespace, case.fields);
            assert_eq!(
                found(properties_use_known_schemas, &clean),
                0,
                "{}: the fields its type defines",
                case.property.2
            );
            let prefix = case.field_namespace.0;
            let stray = format!(
                "{}<{prefix}:undefinedHere>x</{prefix}:undefinedHere>",
                case.fields
            );
            let strayed = structured(case.property, case.array, case.field_namespace, &stray);
            assert_eq!(
                found(properties_use_known_schemas, &strayed),
                1,
                "{}: a field its type does not define",
                case.property.2
            );
        }
    }

    /// The later editions' fields a producer writes are not the 2005 edition's (`doc/adr/2318`):
    /// a colorant's `tint`, and a marker's `startTime` written as the frame count those editions
    /// make it rather than the `Time` this one does.
    #[test]
    fn a_later_editions_field_is_not_a_field_of_the_2005_type() {
        const PG: &str = "http://ns.adobe.com/xap/1.0/t/pg/";
        const DM: &str = "http://ns.adobe.com/xmp/1.0/DynamicMedia/";
        let tinted = structured(
            ("xmpTPg", PG, "Colorants"),
            Some("Seq"),
            ("xmpG", "http://ns.adobe.com/xap/1.0/g/"),
            "<xmpG:swatchName>PANTONE 185 C</xmpG:swatchName><xmpG:type>SPOT</xmpG:type>\
             <xmpG:tint>100.000000</xmpG:tint>",
        );
        assert_eq!(found(properties_use_known_schemas, &tinted), 1);
        let counted = structured(
            ("xmpDM", DM, "markers"),
            Some("Seq"),
            ("xmpDM", DM),
            "<xmpDM:startTime>120</xmpDM:startTime><xmpDM:name>One</xmpDM:name>",
        );
        assert_eq!(found(properties_use_known_schemas, &counted), 1);
    }

    /// A `Font` structure is a value of its type under the field namespace the 2005 edition
    /// prints and under the one its own list of changes shows that misprint corrects to
    /// (`doc/adr/2318`), and under no third.
    #[test]
    fn a_font_is_read_under_the_printed_namespace_and_the_corrected_one() {
        const PG: &str = "http://ns.adobe.com/xap/1.0/t/pg/";
        for (namespace, expected) in [
            ("http://ns.adobe.com/xap/1.0/sType/Font#", 0),
            ("http:ns.adobe.com/xap/1.0/sType/Font#", 0),
            ("http://ns.adobe.com/xap/1.0/sType/Fonts#", 1),
        ] {
            let font = structured(
                ("xmpTPg", PG, "Fonts"),
                Some("Bag"),
                ("stFnt", namespace),
                "<stFnt:fontName>Minion-Regular</stFnt:fontName>",
            );
            assert_eq!(
                found(properties_use_known_schemas, &font),
                expected,
                "{namespace}"
            );
        }
    }

    /// [`VALUE_STRUCTURES`] holds exactly the types [`STRUCTURE_TYPES`] names, so the type a
    /// converter is told a structure is can only be one this crate admits by name.
    #[test]
    fn every_structure_type_named_is_one_whose_fields_are_listed() {
        let mut listed: Vec<&str> = VALUE_STRUCTURES
            .iter()
            .map(|structure| structure.name)
            .collect();
        let mut named = STRUCTURE_TYPES.to_vec();
        listed.sort_unstable();
        named.sort_unstable();
        assert_eq!(listed, named);
        let (name, fields) =
            predefined_structure_type("http://ns.adobe.com/xap/1.0/sType/ResourceRef#")
                .expect("the 2005 edition defines ResourceRef");
        assert_eq!(name, "ResourceRef");
        assert!(fields.contains(&"documentID") && !fields.contains(&"filePath"));
    }

    /// Every property [`STRUCTURED`] names is one [`PREDEFINED`] defines, with a shape that can
    /// carry a structure — the structure itself or an array of them — so the list can name no
    /// property the edition does not give a structured type (trap 25).
    #[test]
    fn the_structured_properties_are_the_tables_own() {
        for (namespace, local, structure) in super::STRUCTURED {
            let schema = super::predefined(namespace)
                .unwrap_or_else(|| panic!("{namespace} is a predefined schema"));
            let (shape, _) = schema
                .property(local)
                .unwrap_or_else(|| panic!("{local} is a property of {namespace}"));
            assert!(
                matches!(
                    shape,
                    super::Shape::Structure
                        | super::Shape::Alternative
                        | super::Shape::Ordered
                        | super::Shape::Unordered
                ),
                "{local} holds a {}",
                structure.name
            );
            assert!(!structure.fields.is_empty() && !structure.uris.is_empty());
        }
    }

    /// ISO 19005-4 section 6.7.5's two fields, over three shapes of recorded action.
    ///
    /// **The middle case used to be the whole difference between the parts** — an entry stating
    /// `action` and `when` and no `parameters` met part 4's list and missed one of part 2's — and
    /// there is no part 2 half to this test any more, because `TechNote 0010`'s A021 puts section
    /// 6.6.6 outside validation altogether. `a_clarified_row_reports_nothing_and_says_why` below
    /// is what replaced it.
    #[test]
    fn a_recorded_action_is_held_to_the_fields_part_four_requires() {
        let whole = history(
            "<stEvt:action>created</stEvt:action>\n\
             <stEvt:parameters>by hand</stEvt:parameters>\n\
             <stEvt:when>2016-04-05T13:19:21+01:00</stEvt:when>",
        );
        assert_eq!(found(provenance_recorded_action_fields_four, &whole), 0);

        let no_parameters = history(
            "<stEvt:action>created</stEvt:action>\n\
             <stEvt:when>2016-04-05T13:19:21+01:00</stEvt:when>",
        );
        assert_eq!(
            found(provenance_recorded_action_fields_four, &no_parameters),
            0,
            "part 4 only recommends it"
        );

        let neither = history("<stEvt:parameters>by hand</stEvt:parameters>");
        assert_eq!(
            found(provenance_recorded_action_fields_four, &neither),
            2,
            "action and when, reported separately"
        );
    }

    /// The row ISO 19005-2 section 6.6.6 states is carried, binds part 2, and reports nothing.
    ///
    /// All three halves matter and the test asserts each: a row that had been deleted would take
    /// the clause out of the verdict, a row that still checked would fail the files A021 says are
    /// not a validator's business, and a row whose reason did not name the record would leave a
    /// reader unable to tell a reading from a defect.
    #[test]
    fn a_clarified_row_reports_nothing_and_says_why() {
        let file = history("<stEvt:parameters>by hand</stEvt:parameters>");
        let report = crate::check(&file, Target::Two(Level::B));
        let judged = report
            .judgements
            .iter()
            .find(|judgement| judgement.id == "metadata/provenance-recorded-action-fields")
            .expect("part 2 states section 6.6.6, so the row is in every part 2 report");
        assert!(matches!(
            judged.outcome,
            crate::Outcome::OutsideValidation(_)
        ));
        assert_eq!(
            judged.clarified_by.map(|record| record.item),
            Some("A021"),
            "the verdict has to name the record that put the clause outside validation"
        );
        assert!(
            report.render().contains("outside validation"),
            "and the rendered report has to show it to a person"
        );
    }

    /// XML names are case-sensitive, and the `ResourceEvent` value type spells its fields in
    /// lower case — so a capital `When` states a field that value type does not define.
    ///
    /// The corpus witness `6-7-5-t01-pass-b.pdf` is exactly this construction.
    #[test]
    fn a_field_spelled_with_the_wrong_case_is_not_the_field_the_subclause_names() {
        let file = history(
            "<stEvt:action>created</stEvt:action>\n\
             <stEvt:When>2016-04-05T13:19:21+01:00</stEvt:When>",
        );
        assert_eq!(found(provenance_recorded_action_fields_four, &file), 1);
    }

    /// A file with no history at all has recorded no action, so the rule reaches nothing.
    #[test]
    fn a_file_that_records_no_action_meets_the_provenance_row_vacuously() {
        let file = document(&packet(
            "http://www.aiim.org/pdfa/ns/id/",
            "<pdfaid:part>4</pdfaid:part>",
        ));
        assert_eq!(found(provenance_recorded_action_fields_four, &file), 0);
    }

    /// ISO 19005-2 section 6.6.4 gives an amendment or corrigendum identifier's form for a file
    /// that conforms to a version of the part an amendment or a corrigendum defines, and its last
    /// paragraph says the identification values do not by themselves determine conformance. So a
    /// stated identifier does not bring the file under the sentence, and the row judges the value
    /// of none, of the form or not (ADR 6534).
    #[test]
    fn a_stated_amendment_identifier_is_not_judged_by_its_form() {
        for properties in [
            "<pdfaid:amd>2016</pdfaid:amd>",
            "<pdfaid:amd>1:2016</pdfaid:amd>\n<pdfaid:corr>later</pdfaid:corr>",
        ] {
            let file = document(&packet("http://www.aiim.org/pdfa/ns/id/", properties));
            let report = crate::check(&file, Target::Two(Level::B));
            let judged = report
                .judgements
                .iter()
                .find(|judgement| judgement.id == "metadata/identification-amendment-form")
                .expect("part 2 states section 6.6.4, so the row is in every part 2 report");
            assert!(
                matches!(judged.outcome, crate::Outcome::Unchecked(_)),
                "{properties}: {:?}",
                judged.outcome
            );
        }
    }

    /// ISO 19005-2 section 6.6.2.3.1 through a description: `xmpMM:Ingredients`, which the 2005
    /// edition's Media Management schema does not define, written as attribute-form `ResourceRef`
    /// structures, fails a description typing it `Bag Text` and passes one typing it
    /// `Bag ResourceRef` — in the packet's own stream and inherited from the catalog's alike.
    #[test]
    fn a_property_is_held_to_the_form_its_description_gives_it() {
        let description = |value_type: &str| {
            format!(
                "<pdfaExtension:schemas><rdf:Bag><rdf:li rdf:parseType=\"Resource\">\
                 <pdfaSchema:schema>Media Management</pdfaSchema:schema>\
                 <pdfaSchema:namespaceURI>http://ns.adobe.com/xap/1.0/mm/</pdfaSchema:namespaceURI>\
                 <pdfaSchema:prefix>xmpMM</pdfaSchema:prefix>\
                 <pdfaSchema:property><rdf:Seq><rdf:li rdf:parseType=\"Resource\">\
                 <pdfaProperty:name>Ingredients</pdfaProperty:name>\
                 <pdfaProperty:valueType>{value_type}</pdfaProperty:valueType>\
                 <pdfaProperty:category>internal</pdfaProperty:category>\
                 <pdfaProperty:description>ingredients</pdfaProperty:description>\
                 </rdf:li></rdf:Seq></pdfaSchema:property>\
                 </rdf:li></rdf:Bag></pdfaExtension:schemas>"
            )
        };
        let ingredients = "<xmpMM:Ingredients \
             xmlns:stRef=\"http://ns.adobe.com/xap/1.0/sType/ResourceRef#\"><rdf:Bag>\
             <rdf:li stRef:filePath=\"x\"/></rdf:Bag></xmpMM:Ingredients>";
        let mm = "http://ns.adobe.com/xap/1.0/mm/";
        let stated =
            |value_type: &str| schema_packet("xmpMM", mm, &(description(value_type) + ingredients));

        let misused = properties_outside_their_description(stated("Bag Text").as_bytes(), None);
        let [property] = misused.as_slice() else {
            panic!("one property breaks its description: {misused:?}");
        };
        assert_eq!(property.spelled, "xmpMM:Ingredients");
        assert!(
            property.because.contains("Bag Text") && property.because.contains("a structure"),
            "{}",
            property.because
        );
        // The plant: the same packet, its description naming the structure the items are.
        assert_eq!(
            properties_outside_their_description(stated("Bag ResourceRef").as_bytes(), None),
            [] as [crate::table::metadata::MisusedProperty; 0]
        );

        // A description the catalog's packet carries types a property every stream states.
        let alone = schema_packet("xmpMM", mm, ingredients);
        let catalog = |value_type: &str| schema_packet("xmpMM", mm, &description(value_type));
        assert_eq!(
            properties_outside_their_description(
                alone.as_bytes(),
                Some(catalog("Bag Text").as_bytes())
            )
            .len(),
            1
        );
        assert_eq!(
            properties_outside_their_description(
                alone.as_bytes(),
                Some(catalog("Bag ResourceRef").as_bytes())
            ),
            [] as [crate::table::metadata::MisusedProperty; 0]
        );
        // A type neither the edition nor a description defines is another row's question.
        assert_eq!(
            properties_outside_their_description(stated("Bag Machine").as_bytes(), None),
            [] as [crate::table::metadata::MisusedProperty; 0]
        );
    }

    /// A custom value type: its name, its fields' namespace, and each field's name and type.
    type Kind<'a> = (&'a str, &'a str, &'a [(&'a str, &'a str)]);

    /// One schema description of `http://example.test/ex/`'s property `p`, typed `value_type`, with
    /// `types` as its `pdfaSchema:valueType` items.
    fn describing(value_type: &str, types: &[Kind<'_>]) -> String {
        let mut kinds = String::new();
        for (name, uri, fields) in types {
            let mut items = String::new();
            for (field, kind) in *fields {
                let _ = write!(
                    items,
                    "<rdf:li rdf:parseType=\"Resource\"><pdfaField:name>{field}</pdfaField:name>\
                     <pdfaField:valueType>{kind}</pdfaField:valueType>\
                     <pdfaField:description>f</pdfaField:description></rdf:li>"
                );
            }
            let _ = write!(
                kinds,
                "<rdf:li rdf:parseType=\"Resource\"><pdfaType:type>{name}</pdfaType:type>\
                 <pdfaType:namespaceURI>{uri}</pdfaType:namespaceURI>\
                 <pdfaType:prefix>t</pdfaType:prefix><pdfaType:description>t</pdfaType:description>\
                 <pdfaType:field><rdf:Seq>{items}</rdf:Seq></pdfaType:field></rdf:li>"
            );
        }
        let kinds = if kinds.is_empty() {
            kinds
        } else {
            format!("<pdfaSchema:valueType><rdf:Seq>{kinds}</rdf:Seq></pdfaSchema:valueType>")
        };
        format!(
            "<rdf:li rdf:parseType=\"Resource\"><pdfaSchema:schema>Ex</pdfaSchema:schema>\
             <pdfaSchema:namespaceURI>http://example.test/ex/</pdfaSchema:namespaceURI>\
             <pdfaSchema:prefix>ex</pdfaSchema:prefix>\
             <pdfaSchema:property><rdf:Seq><rdf:li rdf:parseType=\"Resource\">\
             <pdfaProperty:name>p</pdfaProperty:name>\
             <pdfaProperty:valueType>{value_type}</pdfaProperty:valueType>\
             <pdfaProperty:category>external</pdfaProperty:category>\
             <pdfaProperty:description>p</pdfaProperty:description>\
             </rdf:li></rdf:Seq></pdfaSchema:property>{kinds}</rdf:li>"
        )
    }

    /// A packet whose container holds `descriptions` and which states `properties`.
    fn described_packet(descriptions: &str, properties: &str) -> String {
        let container = if descriptions.is_empty() {
            String::new()
        } else {
            format!(
                "<pdfaExtension:schemas><rdf:Bag>{descriptions}</rdf:Bag></pdfaExtension:schemas>"
            )
        };
        schema_packet(
            "ex",
            "http://example.test/ex/",
            &format!("{container}{properties}"),
        )
    }

    /// Why each property of `packet` breaks its description, under `catalog`'s packet.
    fn breaks(packet: &str, catalog: Option<&str>) -> Vec<String> {
        properties_outside_their_description(packet.as_bytes(), catalog.map(str::as_bytes))
            .into_iter()
            .map(|misused| misused.because)
            .collect()
    }

    /// ISO 19005-2 section 6.6.2.3.2: a stream's own description of a schema replaces what it
    /// inherits of it from the catalog, at the property's type and at a value type's fields alike.
    #[test]
    fn a_streams_own_description_replaces_the_one_it_inherits() {
        let stated = "<ex:p>one</ex:p>";
        let bag = described_packet(&describing("Bag Text", &[]), "");
        assert_eq!(breaks(&described_packet("", stated), Some(&bag)).len(), 1);
        let own = described_packet(&describing("Text", &[]), stated);
        assert_eq!(breaks(&own, Some(&bag)), [] as [String; 0]);
        // And the other way: what the catalog says is no defence once the stream says otherwise.
        let text = described_packet(&describing("Text", &[]), "");
        let own = described_packet(&describing("Bag Text", &[]), stated);
        assert_eq!(breaks(&own, Some(&text)).len(), 1);

        let uri = "http://example.test/t/";
        let kind = |field: &'static str| describing("Part", &[("Part", uri, &[(field, "Text")])]);
        let stated = "<ex:p rdf:parseType=\"Resource\"><t:two \
                      xmlns:t=\"http://example.test/t/\">x</t:two></ex:p>";
        let inherited = described_packet(&kind("one"), "");
        let own = described_packet(&kind("two"), stated);
        assert_eq!(
            undescribed_fields(own.as_bytes(), Some(inherited.as_bytes())),
            []
        );
        let alone = described_packet("", stated);
        assert_eq!(
            undescribed_fields(alone.as_bytes(), Some(inherited.as_bytes())).len(),
            1
        );
    }

    /// ISO 19005-2 section 6.6.2.3.3's Table 4 takes a property's custom type from the schema that
    /// describes the property, whatever another schema of the packet calls by the same name.
    #[test]
    fn a_custom_type_is_the_one_of_the_schema_describing_the_property() {
        let other = |fields: &'static [(&'static str, &'static str)]| {
            describing("Text", &[("Part", "http://example.test/other/", fields)])
                .replace("http://example.test/ex/", "http://example.test/elsewhere/")
        };
        let own = describing(
            "Part",
            &[
                (
                    "Part",
                    "http://example.test/t/",
                    &[("one", "Text"), ("in", "Inner")],
                ),
                ("Inner", "http://example.test/t/", &[("deep", "Text")]),
            ],
        );
        let stated = "<ex:p rdf:parseType=\"Resource\" xmlns:t=\"http://example.test/t/\">\
                      <t:one>x</t:one><t:in rdf:parseType=\"Resource\"><t:deep>y</t:deep></t:in>\
                      </ex:p>";
        // `Part` of the first schema names other fields, in another namespace.
        let packet = described_packet(&(other(&[("else", "Text")]) + &own), stated);
        assert_eq!(undescribed_fields(packet.as_bytes(), None), []);
        assert_eq!(breaks(&packet, None), [] as [String; 0]);
        // `Part` of the first schema describes no field and so fixes no form; this schema's does.
        let packet = described_packet(&(other(&[]) + &own), "<ex:p>text</ex:p>");
        assert_eq!(breaks(&packet, None).len(), 1);
    }

    /// ISO 19005-2 section 6.6.2.3.1 through a description that types the value: the form the type
    /// is written in, and the qualifier a language alternative's items carry, as a predefined
    /// schema's property is held to them.
    #[test]
    fn a_described_property_is_held_to_its_types_lexical_form() {
        let bag = |item: &str| format!("<ex:p><rdf:Bag><rdf:li>{item}</rdf:li></rdf:Bag></ex:p>");
        let one = |text: &str| format!("<ex:p>{text}</ex:p>");
        let alt = |attribute: &str| {
            format!("<ex:p><rdf:Alt><rdf:li{attribute}>a</rdf:li></rdf:Alt></ex:p>")
        };
        for (value_type, stated, wrong) in [
            ("Integer", one("12"), false),
            ("Integer", one("twelve"), true),
            ("Boolean", one("True"), false),
            ("Boolean", one("yes"), true),
            ("Real", one("1.5"), false),
            ("Real", one("1,5"), true),
            ("Date", one("2026-12-22"), false),
            ("Date", one("yesterday"), true),
            ("GPSCoordinate", one("10,20,30N"), false),
            ("GPSCoordinate", one("north"), true),
            // `TechNote 0010` A020 admits any string of these.
            ("Rational", one("half"), false),
            ("URI", one("anything"), false),
            ("Bag Integer", bag("12"), false),
            ("Bag Integer", bag("twelve"), true),
            ("Lang Alt", alt(" xml:lang=\"x-default\""), false),
            ("Lang Alt", alt(""), true),
            ("Open Choice of Integer", one("12"), false),
            ("Closed Choice of Integer", one("twelve"), true),
            ("Closed Choice of Text", bag("a"), true),
            ("Open Choice", one("a"), false),
            ("Closed Choice", bag("a"), true),
            ("Bag Open Choice of Date", bag("yesterday"), true),
        ] {
            let packet = described_packet(&describing(value_type, &[]), &stated);
            assert_eq!(
                breaks(&packet, None).len(),
                usize::from(wrong),
                "{value_type}: {stated}"
            );
        }
    }

    /// ISO 19005-2 section 6.6.2.3.3's Tables 3 and 5 give a schema's properties, its value types
    /// and a value type's fields each an ordered array: another form describes none of them.
    #[test]
    fn a_descriptions_list_is_an_ordered_array() {
        let whole = described_packet(
            &describing(
                "Part",
                &[("Part", "http://example.test/t/", &[("one", "Text")])],
            ),
            "",
        );
        assert_eq!(extension_container_fields(whole.as_bytes()), []);
        for list in [
            "pdfaSchema:property",
            "pdfaSchema:valueType",
            "pdfaType:field",
        ] {
            let open = format!("<{list}><rdf:Seq>");
            let at = whole.find(&open).expect("the list is stated");
            let close = format!("</rdf:Seq></{list}>");
            let end = whole.rfind(&close).expect("the list ends");
            let (before, rest) = whole.split_at(at);
            let inside = &rest[open.len()..end - at];
            let after = &rest[end - at + close.len()..];
            let bag = format!("{before}<{list}><rdf:Bag>{inside}</rdf:Bag></{list}>{after}");
            let text = format!("{before}<{list}>none</{list}>{after}");
            for stated in [bag, text] {
                let faults = extension_container_fields(stated.as_bytes());
                assert!(
                    faults.iter().any(|fault| fault.named == list),
                    "{list}: {faults:?}"
                );
                assert_eq!(
                    incomplete_schema_descriptions(stated.as_bytes()),
                    Some(vec![0]),
                    "{list}"
                );
            }
        }
    }

    /// A custom value type describing no field fixes no form, so a value stated as text breaks
    /// nothing; one describing a field is a structure, and text breaks it.
    ///
    /// ISO 19005-2 section 6.6.2.3.3's Table 5 gives a custom type its structure through
    /// `pdfaType:field` and nothing else, and `TechNote 0010`'s A029 lets that field be absent,
    /// read as an empty array. The TWG's `A029-pdfa2-pass-d` is this packet: its `customType`
    /// states no field and its one property is text.
    #[test]
    fn a_custom_type_describing_no_field_fixes_no_form() {
        let packet = |fields: &str| {
            schema_packet(
                "ex",
                "http://example.test/custom/",
                &format!(
                    "<pdfaExtension:schemas><rdf:Bag><rdf:li rdf:parseType=\"Resource\">\
                     <pdfaSchema:schema>Custom</pdfaSchema:schema>\
                     <pdfaSchema:namespaceURI>http://example.test/custom/</pdfaSchema:namespaceURI>\
                     <pdfaSchema:prefix>ex</pdfaSchema:prefix>\
                     <pdfaSchema:property><rdf:Seq><rdf:li rdf:parseType=\"Resource\">\
                     <pdfaProperty:name>custom</pdfaProperty:name>\
                     <pdfaProperty:valueType>customType</pdfaProperty:valueType>\
                     <pdfaProperty:category>internal</pdfaProperty:category>\
                     <pdfaProperty:description>a custom property</pdfaProperty:description>\
                     </rdf:li></rdf:Seq></pdfaSchema:property>\
                     <pdfaSchema:valueType><rdf:Seq><rdf:li rdf:parseType=\"Resource\">\
                     <pdfaType:type>customType</pdfaType:type>\
                     <pdfaType:namespaceURI>http://example.test/custom/type/</pdfaType:namespaceURI>\
                     <pdfaType:prefix>ct</pdfaType:prefix>\
                     <pdfaType:description>a custom type</pdfaType:description>{fields}\
                     </rdf:li></rdf:Seq></pdfaSchema:valueType>\
                     </rdf:li></rdf:Bag></pdfaExtension:schemas>\
                     <ex:custom>some text</ex:custom>"
                ),
            )
        };
        assert_eq!(
            properties_outside_their_description(packet("").as_bytes(), None),
            [] as [crate::table::metadata::MisusedProperty; 0]
        );
        let field = "<pdfaType:field><rdf:Seq><rdf:li rdf:parseType=\"Resource\">\
             <pdfaField:name>model</pdfaField:name>\
             <pdfaField:valueType>Text</pdfaField:valueType>\
             <pdfaField:description>the model</pdfaField:description>\
             </rdf:li></rdf:Seq></pdfaType:field>";
        let misused = properties_outside_their_description(packet(field).as_bytes(), None);
        let [property] = misused.as_slice() else {
            panic!("text breaks a structured custom type: {misused:?}");
        };
        assert!(
            property.because.contains("customType") && property.because.contains("a simple value"),
            "{}",
            property.because
        );
    }
}
