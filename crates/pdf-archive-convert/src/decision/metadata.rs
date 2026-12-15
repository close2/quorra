//! The metadata family of the decision table: the rows whose requirement identifier begins
//! `metadata/`, the sentences those rows quote, and the extension-schema container a metadata
//! row's answer reads.
//!
//! Whichever of [`super::REMEDIES`], [`super::CONDITIONAL`], [`super::SHAPES`] and
//! [`super::refused_by_name_rows`] this family has rows for reads them beside every other family's, and
//! the dispatch in [`super`] reads only those four tables, so where a row is written decides
//! nothing about its answer (`doc/adr/2634`).

use super::super::prepare::Prepared;
use super::super::rewrite::Rewrite;
use super::{Answer, Because, Conditional, Loss, Losses, Remedy};

/// This family's rows of [`super::REMEDIES`].
pub(super) const REMEDIES: &[Remedy] = &[
    // ISO 19005-2 section 6.6.2.1 and ISO 19005-4 section 6.7.2.1: the catalog states a metadata
    // stream. Answered by the same rewrite as the schema itself, because a document with no packet
    // gets one that states the schema and a document with one keeps every other property in it.
    Remedy {
        requirement: "metadata/catalog-metadata-stream",
        answer: Answer::Mechanical(Rewrite::IdentificationSchema),
    },
    // ISO 19005-2 section 6.6.2.1 and ISO 19005-4 section 6.7.2.1 by way of ISO 32000-2 §14.3.2's
    // Table 347: a metadata stream known by the entry naming it states the `/Type` the table
    // requires, and nothing else of it changes (ADR 3835).
    Remedy {
        requirement: "metadata/metadata-streams-state-their-type",
        answer: Answer::Mechanical(Rewrite::MetadataStreamType),
    },
    // ISO 19005-2 section 6.6.4 and ISO 19005-4 section 6.7.3: the identification schema, which
    // is the file's own claim to be PDF/A. `doc/pdf-a-conversion-limits.md` section 4.2 calls it
    // **Mechanical**, "and the one place the converter states a claim about its own output" — the
    // claim being safe because `doc/adr/0947`'s third stage holds the output to the target again
    // before the file is written.
    Remedy {
        requirement: "metadata/identification-schema-prefix",
        answer: Answer::Mechanical(Rewrite::IdentificationSchema),
    },
    Remedy {
        requirement: "metadata/identification-part-number",
        answer: Answer::Mechanical(Rewrite::IdentificationSchema),
    },
    Remedy {
        requirement: "metadata/identification-conformance-level",
        answer: Answer::Mechanical(Rewrite::IdentificationSchema),
    },
    Remedy {
        requirement: "metadata/identification-declares-level-a",
        answer: Answer::Mechanical(Rewrite::IdentificationSchema),
    },
    Remedy {
        requirement: "metadata/identification-part-number-four",
        answer: Answer::Mechanical(Rewrite::IdentificationSchema),
    },
    Remedy {
        requirement: "metadata/identification-revision-year",
        answer: Answer::Mechanical(Rewrite::IdentificationSchema),
    },
    Remedy {
        requirement: "metadata/identification-states-no-flavour",
        answer: Answer::Mechanical(Rewrite::IdentificationSchema),
    },
    Remedy {
        requirement: "metadata/identification-declares-flavour-e",
        answer: Answer::Mechanical(Rewrite::IdentificationSchema),
    },
    Remedy {
        requirement: "metadata/identification-declares-flavour-f",
        answer: Answer::Mechanical(Rewrite::IdentificationSchema),
    },
    // ISO 19005-2 section 6.6.2.3.1, and the only route of the three
    // `doc/pdf-a-conversion-limits.md` section 3.9 leaves open — which is why it is a loss rather
    // than a default.
    Remedy {
        requirement: "metadata/properties-use-known-schemas",
        answer: Answer::Loses(Loss::MetadataProperty, Rewrite::PropertyOutsideItsSchema),
    },
    // ISO 19005-2 section 6.6.2.1 and ISO 19005-4 section 6.7.2.1, and the third route
    // `doc/pdf-a-mitigations.md` section 9 found: write a fresh conforming packet. It is a loss
    // rather than a mechanical rewrite because a packet this tree cannot read is a packet whose
    // spans cannot be edited, so what the producer recorded in it does not cross — and
    // `doc/questions/A48` closes the other route, which would be deciding what a malformed
    // packet meant. `remedy = "preserve"` with `original = "page"` keeps the producer's own
    // bytes on an appended page (`doc/adr/1245`); authorising the loss alone does not.
    // Where the one fault of every packet the rows failed at is a NUL as its header's `begin`
    // value, the packet is carried with U+FEFF there instead, `packet-header-begin-respelled`,
    // which loses nothing (`super::answer_of`, ADR 6429).
    //
    // The data-model row is part 2's alone, which is the requirement's own `Applies` rather than
    // anything here: part 4 asks a packet to be well-formed and part 2 asks it to conform.
    Remedy {
        requirement: "metadata/xmp-packets-well-formed",
        answer: Answer::Loses(Loss::MetadataPacket, Rewrite::FreshMetadataPacket),
    },
    Remedy {
        requirement: "metadata/xmp-packets-state-one-rdf-element",
        answer: Answer::Loses(Loss::MetadataPacket, Rewrite::FreshMetadataPacket),
    },
    Remedy {
        requirement: "metadata/xmp-packets-meet-the-xmp-data-model",
        answer: Answer::Loses(Loss::MetadataPacket, Rewrite::FreshMetadataPacket),
    },
    // ISO 19005-2 section 6.6.4, whose amendment and corrigendum identifiers are optional and
    // whose form is the number and the year separated by a colon. Removal is the one remedy the
    // subclause leaves — neither half of a malformed value is recoverable — and it is a loss
    // rather than a mechanical rewrite because the producer's claim goes with it (`doc/adr/1246`).
    // ISO 19005-2 section 6.6.2.3.2, which requires every extension schema a stream uses to be
    // described in that stream or in the catalog's, with section 6.6.2.3.3's container schema.
    // `doc/pdf-a-conversion-limits.md` section 4.2 makes describing them the default and calls it
    // authoring in a small way; the alternative is deleting the producer's properties, which is
    // worse. **`Stated` rather than `Mechanical`** because three of the container's required
    // fields are nowhere in any file, so what goes in them is this converter's sentence rather
    // than the producer's — and an operator has to be told that (`doc/adr/1245`).
    Remedy {
        requirement: "metadata/extension-schemas-embedded",
        answer: Answer::Stated(
            None,
            Rewrite::ExtensionSchemaDescribed,
            CONTAINER_DESCRIBES_SHAPE,
        ),
    },
    // ISO 19005-2 section 6.6.2.3.1, the half that reaches inside a structure: a field the
    // packet states and its own value type leaves out is described in that type. **`Stated` for
    // the container's reason, one level down** — the description Table 6 requires is nowhere in
    // the file, so what goes in it is this converter's sentence (`doc/adr/2050`).
    Remedy {
        requirement: "metadata/extension-schema-structure-fields-are-described",
        answer: Answer::Stated(
            None,
            Rewrite::ExtensionFieldDescribed,
            TYPE_DESCRIBES_FIELD_SHAPE,
        ),
    },
    // ISO 19005-2 section 6.6.2.3.3's four tables, each naming the prefix its fields are to be
    // spelled with — and section 6.6.2.2 is why that is a requirement rather than a convention: a
    // prefix means nothing *except* where one is identified as required, and these four identify
    // one. **Mechanical because the only thing that moves is a prefix token.** A field stated in
    // the field namespace its table gives it, with its local name and its value the producer's,
    // and spelled with another prefix, is a file that already says what the clause asks for; the
    // packet is respelled in place and means afterwards exactly what it meant before.
    //
    // Table 4's closed choice is the same fault in a value: a category stating `Internal` names
    // `internal` in other letter case, and is restated as it (ADR 4813).
    //
    // A field the packet does not state at all is *not* this rewrite, and `super::super::prepare` refuses
    // the document by name rather than half-correcting it: a schema's name, a property's
    // description and a value's category are nowhere in the file, so writing one would be this
    // converter inventing metadata about metadata. `doc/pdf-a-mitigations.md`'s entry leaves that
    // half to an operator's own `supply` or to a `discard` that loses the container.
    Remedy {
        requirement: "metadata/extension-schema-container-fields",
        answer: Answer::Mechanical(Rewrite::ExtensionSchemaSpellings),
    },
    // ISO 19005-2 section 6.6.2.3.3's sentence below Table 4, and Table 6's `pdfaField:valueType`:
    // a value type neither the XMP Specification nor the same schema defines is a description
    // stating a type the file does not carry, so it is the container's cut, under the loss the
    // container row's discard takes; the one reading `pdf_archive::extension_container_fields`
    // returns both rows' faults, and the cut answers both (ADR 4918).
    Remedy {
        requirement: "metadata/extension-property-value-types-are-defined",
        answer: Answer::Mechanical(Rewrite::ExtensionSchemaSpellings),
    },
    // ISO 19005-2 section 6.6.2.1, ISO 19005-4 section 6.7.2.1.
    Remedy {
        requirement: "metadata/xmp-packet-header-attributes",
        answer: Answer::Mechanical(Rewrite::PacketHeaderAttributes),
    },
    // ISO 19005-4 section 6.7.2.1, by way of ISO 32000-2 §14.3.2 as Issue #296 corrects it: a
    // packet in UTF-16 or UTF-32 is the same text in UTF-8, since ISO 16684-1 section 7.1 makes
    // the three spellings of one text, so restating it loses nothing (`doc/adr/6373`). Bytes no
    // mark names, or that do not decode as their mark says, are not restated:
    // `super::super::prepare` refuses them by name, and the fresh packet
    // `metadata/xmp-packets-well-formed` offers is what answers a packet nobody can read.
    Remedy {
        requirement: "metadata/xmp-packets-encoded-as-utf-8",
        answer: Answer::Mechanical(Rewrite::PacketRestatedInUtf8),
    },
    // ISO 19005-2 section 6.6.2.1, ISO 19005-4 section 6.7.2.1, through ISO 16684-1 section
    // 7.2: character data outside every simple value is no value of the data model, so cutting
    // it leaves every property as it was. Stated rather than mechanical because the text is the
    // producer's even where it means nothing, and the report says it went (`doc/adr/3913`);
    // `super::super::prepare` refuses a packet the cut would change the properties of.
    Remedy {
        requirement: "metadata/xmp-character-data-only-in-simple-values",
        answer: Answer::Stated(
            None,
            Rewrite::StrayCharacterDataRemoved,
            STRAY_CHARACTER_DATA_REINTERPRETS,
        ),
    },
];

/// This family's rows of [`super::CONDITIONAL`].
pub(super) const CONDITIONAL: &[(&str, Conditional)] = &[
    (
        "metadata/extension-schema-container-fields",
        Conditional::PerDocument(Losses::one(Loss::MetadataProperty)),
    ),
    (
        "metadata/extension-property-value-types-are-defined",
        Conditional::PerDocument(Losses::one(Loss::MetadataProperty)),
    ),
];

/// This family's rows of [`super::WRITER_EMITS`]: requirements the whole-file rewrite meets by
/// construction, with nothing decided about the document.
pub(super) const WRITER_EMITS: &[&str] = &[
    // ISO 19005-2 section 6.6.5 and ISO 19005-4 section 6.7.4: where an `xmpMM:History` entry is
    // added to a conforming file, the changing identifier — the second string of the trailer's
    // `ID` — is modified. The validator reads the sentence across consecutive revisions
    // (`doc/adr/5581`); this conversion's output is one revision, written whole by
    // `pdf_syntax::serialize`, so it has no earlier revision for the row to compare. The sentence
    // binds the conversion's own entry too, read across the source and the output: the output
    // keeps the source's permanent identifier and states as the changing one a digest of the
    // bytes written, which hold the added entry the source's bytes do not, so the two changing
    // identifiers differ (`doc/adr/5621`). A source that fails the row on an update of its own
    // is answered by the same rewrite, which leaves that update's revision behind.
    "metadata/file-identifier-changes-with-history",
];

/// This family's rows of [`super::refused_by_name_rows`].
pub(super) const REFUSED_BY_NAME: &[(&str, Because)] = &[
    // ISO 19005-4 section 6.7.5's history entries. Completing an entry would be
    // writing a provenance nobody has, but removing it invents nothing, and that removal under
    // `metadata-property` is the remedy owed (ADR 7471).
    (
        "metadata/provenance-recorded-action-fields-four",
        Because::NotBuiltYet(HISTORY_ENTRY_NOT_CUT_YET),
    ),
];

/// What an operator is told when this conversion describes a field its producer's value type left
/// out.
const TYPE_DESCRIBES_FIELD_SHAPE: &str = "a structure field this file states and its \
     own extension schema value type leaves out is described in that value type by this \
     conversion. The field's namespace and name are the packet's own and its value type is the \
     form the packet's own serialisation shows - but ISO 19005-2 section 6.6.2.3.3's Table 6 \
     requires a description no file states for a field its producer did not describe, and what \
     this conversion put in it is one fixed sentence saying so. The report names every field \
     described";

/// What an operator is told when this conversion describes a schema its producer did not.
const CONTAINER_DESCRIBES_SHAPE: &str = "an extension schema this file uses and \
     describes nowhere is described by a container this conversion wrote. The namespace, the \
     prefix and each property's name are the packet's own, and each value type is the form the \
     packet's own serialisation shows - but ISO 19005-2 section 6.6.2.3.3 requires three fields \
     no file states, the schema's name and every property's category and description, and what \
     this conversion put in them is one fixed sentence saying so. The archive therefore carries \
     a description of the shape of the producer's metadata and no statement of what it means; \
     the report names every schema described";

/// Why a producer's incomplete XMP history entry is refused today, and what is owed instead.
const HISTORY_ENTRY_NOT_CUT_YET: &str = "ISO 19005-4 section 6.7.5 requires every action \
     recorded in the XMP history to state what was done and when. An entry missing either is \
     never completed here: that would be writing down a provenance nobody has \
     (doc/questions/A48). Removing the incomplete entry, named in the report and in this \
     conversion's own history entry under the loss metadata-property, invents nothing and is \
     the remedy owed (doc/adr/7471); this converter's packet editors do not cut a history entry \
     yet";

/// What cutting character data outside every simple value asserts (`doc/adr/3913`).
const STRAY_CHARACTER_DATA_REINTERPRETS: &str = "an XMP packet in this file held character \
     data outside every simple value, where the XMP standard's serialisation admits only white \
     space, and that text is cut out. It expressed no property, so the packet states the same \
     properties with the same values afterwards; what goes is text the producer wrote that no \
     reader of the metadata could read as anything";

/// What a container missing a field the file states nowhere costs: section 3.9's loss.
pub(super) const CONTAINER_DISCARDED: Answer =
    Answer::Loses(Loss::MetadataProperty, Rewrite::ExtensionContainerDiscarded);

/// Whether the preparation discarded an extension schema container rather than respelling one.
pub(super) fn discards_a_container(prepared: &Prepared) -> bool {
    prepared
        .respelled
        .as_ref()
        .is_ok_and(|respelled| respelled.discarded > 0)
}
