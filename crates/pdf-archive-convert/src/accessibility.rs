//! Which of the conversion's rewrites keep a PDF/UA document's claim, in one place (ADR 4369).
//!
//! ISO 14289-1 and ISO 14289-2 each identify a conforming file by the `pdfuaid` properties of its
//! catalog's packet (clause 5 of each), and part 2's clause 5 says the values do not by themselves
//! determine conformity. So the identification is a claim, and a conversion that writes it into its
//! output is answerable for it (`pdf_model::pdfua`, ADR 4346). The archive keeps it where every
//! rewrite it made is **neutral** to the part — changes nothing the part reads — and the document
//! met the part as `pdf_model::pdfua::check` reads it; otherwise the identification is cut from
//! the packet and each rewrite that could not be shown neutral is named.
//!
//! # What the part reads
//!
//! Both parts read the structure tree and the tagging of each page's content (part 1 section 7.1,
//! part 2 section 8.2.2), the text a reader derives from each font and from replacement text
//! (part 1 sections 7.2 and 7.21, part 2 sections 8.4.3 and 8.4.5), the declared natural language
//! (part 1 section 7.2, part 2 section 8.4.4), the annotations a reader shows and their place in
//! the tree (part 1 section 7.18, part 2 section 8.9), embedded files (part 1 section 7.11), and in
//! the packet `dc:title` and the identification itself (part 1 section 7.1, part 2 section 8.11.1).
//!
//! # What each rewrite is
//!
//! [`bearing`] is one exhaustive match, so a rewrite added to [`Rewrite`] does not compile until it
//! is classified here. A rewrite is neutral when it changes only the file's syntax, a stream's
//! encoding, the colour a device is told a mark means, an entry the base standard defines and the
//! part does not read, or a statement the packet makes beside the identification. A rewrite that
//! *brings the file towards the part* — an `/MarkInfo` stated, an optional content configuration
//! named, a font's widths made to agree with its program — is neutral as well, because it changes
//! nothing a conforming input already stated. Every other rewrite is named with what it changes.
//! Where the answer depends on the document — whether a page was photographed — the fact is
//! passed in rather than guessed; where it depends on whether the document met its part, it is
//! read from that reading (`unshown`).

use std::collections::BTreeSet;

use pdf_archive::{Part, Target};
use pdf_model::pdfua::{self, Claim, Unshown};
use pdf_syntax::Document;

use super::Rewrite;

/// A page's content, which the structure tree tags.
const CONTENT: &str = "a page's content, which the structure tree tags (ISO 14289-1 7.1, ISO \
     14289-2 8.2.2)";
/// A font's encoding, from which a reader may derive the text's Unicode values.
const ENCODING: &str = "a font's encoding, from which a reader may derive the text's Unicode \
     values (ISO 14289-1 7.21.6 and 7.21.7, ISO 14289-2 8.4.5.7 and 8.4.5.8)";
/// The font a page's text is drawn in.
const FONT: &str = "the font a page's text is drawn in, which the part requires embedded (ISO \
     14289-1 7.21.4, ISO 14289-2 8.4.5.5)";
/// Replacement text.
const REPLACEMENT_TEXT: &str = "the replacement text content states (ISO 14289-1 7.2, ISO \
     14289-2 8.4.3)";
/// The declared natural language.
const LANGUAGE: &str = "the natural language the document declares (ISO 14289-1 7.2, ISO \
     14289-2 8.4.4)";
/// Which annotations a reader shows, and so which the tree must hold.
const ANNOTATIONS_SHOWN: &str = "which annotations a reader shows, and so which the structure \
     tree must hold (ISO 14289-1 7.18.1, ISO 14289-2 8.9.1)";
/// The packet's other properties.
const PACKET: &str = "the producer's metadata packet, whose dc:title the part requires (ISO \
     14289-1 7.1, ISO 14289-2 8.11.1)";
/// The files the document embeds.
const FILES: &str = "the files the document embeds, which a structure element may name as \
     associated files (ISO 14289-1 7.11, ISO 32000-2 14.13)";
/// The file's version, past the range part 1 states.
const VERSION: &str = "the file's version, which ISO 14289-1 6.1 says may be any value from 1.0 \
     to 1.7";
/// The file's version, which part 2 has stated as PDF 2.0.
const VERSION_TWO: &str = "the file's version, which ISO/TS 32005 5.1 has a conforming file state \
     as PDF 2.0 in its header or its catalog, and ISO 14289-2 6.2 requires ISO/TS 32005";
/// The standard structure type an element is read as.
const ROLES: &str = "the standard structure type an element is read as, now the operator's \
     choice rather than the producer's (ISO 14289-1 7.1, ISO 14289-2 8.2.4)";

/// What one rewrite may change of what the part reads: `None` where it is neutral.
///
/// `photographed` says whether [`Rewrite::SubstituteFontProgram`] replaced any page's content with
/// a photograph of it, which that rewrite carries beside the faces it embeds.
#[expect(
    clippy::too_many_lines,
    clippy::match_same_arms,
    reason = "one arm per group of rewrites and every rewrite named, so that a new rewrite fails \
              to compile until somebody has decided which group it is in; the neutral groups \
              answer alike and stay apart because each is argued apart"
)]
#[must_use]
pub(super) fn bearing(rewrite: Rewrite, photographed: bool) -> Option<Unshown> {
    let reads = match rewrite {
        // The producer's own namespace mapping, restated in `/RoleMap`: an element stating its
        // namespace is read through `/RoleMapNS` as before, and the entry gives a PDF 1.7
        // reader the type its producer mapped it to (ADR 4814).
        Rewrite::RoleMapFromNamespaces => None,
        // The pages' own output intents, stated by the catalog instead: every page is read under
        // the intents it was read under before (ADR 6869).
        Rewrite::OutputIntentsFromPages => None,
        // `/BM /Normal` taken off an annotation, which is painted in `Normal` without it (ADR
        // 6870).
        Rewrite::NormalBlendModeRemoved | Rewrite::BlendModeIntoAppearance => None,
        // A go-to action's `/SD` beside a `/D` naming the same page and view, a graphics state's
        // `/UseBlackPtComp /Default` and an intent's profile reference beside its embedded profile:
        // each taken off where a reader does without it what it did with it (ADRs 6893, 6894,
        // 6896).
        Rewrite::StructureDestinationRemoved
        | Rewrite::StructureDestinationAsPage
        | Rewrite::DefaultCompensationRemoved
        | Rewrite::ProfileReferenceBesideEmbeddedRemoved => None,
        // The file's syntax and its streams' encodings: every object and every decoded byte a
        // reader reads is what it was.
        Rewrite::FileHeader
        | Rewrite::CatalogVersion
        | Rewrite::WholeFileRewritten
        | Rewrite::FlateInsteadOfLzw
        | Rewrite::InlineFlateInsteadOfLzw
        | Rewrite::AsciiDataAsDecoded
        | Rewrite::FilterNamesSpelledOut
        | Rewrite::ExternalDataEmbedded
        | Rewrite::IntegerWrittenAsReal
        // One name has one new spelling, a string is cut and the losses say so, and a number is no text.
        | Rewrite::WithinTheLimits
        | Rewrite::InkRenamed
        | Rewrite::HexadecimalDigitCompleted
        | Rewrite::RunWrittenAsDrawn
        | Rewrite::PageCountRestated
        | Rewrite::PageTreeRestated
        | Rewrite::PageTypeStated
        | Rewrite::PageResources
        | Rewrite::UnreferencedResourceRemoved
        | Rewrite::Jpeg2000ColourSpecifications
        | Rewrite::Jpeg2000TranscodedToFlate
        | Rewrite::EncryptionRemoved
        | Rewrite::ForeignPermissionHandlers => None,
        // What a device is told a colour means, how an image is sampled and how a press would
        // screen it. The part reads no colour value: where part 1 section 7.1 speaks of colour it
        // is of what the producer drew to convey, which none of these moves.
        Rewrite::InterpolationOff
        | Rewrite::InlineInterpolationOff
        | Rewrite::ImageAlternatesAndOpi
        | Rewrite::FormOpi
        | Rewrite::FormPostScript
        | Rewrite::PostScriptXObject
        | Rewrite::DestinationProfileReplaced
        | Rewrite::DestinationProfileRestated
        | Rewrite::DestinationProfileSupplied
        | Rewrite::DestinationProfileReferenceRemoved
        | Rewrite::SharedDestinationProfile
        | Rewrite::PageSharedDestinationProfile
        | Rewrite::OutputIntent
        | Rewrite::DefaultCmyk
        | Rewrite::DefaultRgb
        | Rewrite::DefaultGray
        | Rewrite::SuppliedDefaultCmyk
        | Rewrite::SpotColorantEntry
        | Rewrite::SeparationAgreed
        | Rewrite::ProfileTextSupplied
        | Rewrite::ProfileAlternateWritten
        | Rewrite::IccComponentCountRestated
        | Rewrite::DuplicateProfileWrittenDeviceCmyk
        | Rewrite::RenderingIntent
        | Rewrite::BlendModeNormal
        | Rewrite::OverprintModeRestated
        | Rewrite::OverprintModeZeroed
        | Rewrite::IdentityTransferFunctionRemoved
        | Rewrite::TransferFunctionRemoved
        | Rewrite::HalftoneNameRemoved
        | Rewrite::HalftoneWrittenDefault
        | Rewrite::HalftonePhaseRemoved
        | Rewrite::HalftoneOriginRemoved => None,
        // Entries the base standard defines and the part does not read: presentation steps,
        // alternate presentations, requirements, a reference `XObject`'s target (part 1 section
        // 7.20 forbids reference `XObject`s, so the proxy is what a conforming file draws
        // anyway), page boundaries that are not the crop box's size, actions (part 1 section
        // 7.19 permits them and asks nothing of their kind), a signature's value, `NeedsRendering`
        // and `NeedAppearances`.
        Rewrite::RequirementsDictionary
        | Rewrite::AlternatePresentations
        | Rewrite::PresentationSteps
        | Rewrite::ReferenceXObjectProxied
        | Rewrite::PageBoundaryRemoved
        | Rewrite::ForbiddenActionRemoved
        | Rewrite::AdditionalActionsRemoved
        | Rewrite::WidgetActionEntryRemoved
        | Rewrite::SignatureValueRemoved
        | Rewrite::NeedsRendering
        | Rewrite::NeedAppearancesCleared => None,
        // The packet's statements beside the identification. The identification of the target
        // and the extension schemas describing what the packet already uses are additions; the
        // information dictionary's entries are supplements, which write only into a silence;
        // an amendment identifier is `pdfaid`'s; a header attribute and stray character data
        // express no property; an array of one item restated as ordered or as unordered states
        // the same value (ADRs 4610, 6029), as does a date, an integer or a truth value restated
        // in its type's spelling (ADRs 4717, 6077), and an array of one simple item restated as
        // that item where the schema defines a simple value (ADR 6197).
        Rewrite::IdentificationSchema
        | Rewrite::OneItemArrayOrdered
        | Rewrite::OneItemArrayUnordered
        | Rewrite::DateZoneInOneFormat
        | Rewrite::DateFromThePdfGrammar
        | Rewrite::ValueInItsTypesSpelling
        | Rewrite::OneItemArrayAsItsItem
        | Rewrite::MetadataStreamType
        | Rewrite::ExtensionSchemaSpellings
        | Rewrite::ExtensionSchemaDescribed
        | Rewrite::ExtensionFieldDescribed
        | Rewrite::InformationMovedIntoThePacket
        | Rewrite::PacketHeaderAttributes
        | Rewrite::StrayCharacterDataRemoved
        | Rewrite::PacketRestatedInUtf8
        | Rewrite::PacketHeaderBeginRespelled => None,
        // Towards the part: each states what a conforming input already states, so it changes
        // nothing of one. `/MarkInfo` (part 1 section 7.1), the parent tree read from the tree
        // that is the authority (ISO 32000-2 §14.7.5.4), a file specification's `/F` and `/UF`
        // (part 1 section 7.11), an optional content configuration's `/Name` and the `/AS` it
        // must not hold (part 1 section 7.10), a font's metrics made to agree with its program
        // (part 1 section 7.21.5), an embedded CMap's writing mode stated alike in its dictionary
        // and its program (part 1 section 7.21.3.3), and a `ToUnicode` derived by the glyph-name
        // route a reader takes without one (ISO 32000-2 §9.10.2).
        Rewrite::MarkInfo
        | Rewrite::ParentTreeRebuilt
        | Rewrite::AssociatedFileNames
        | Rewrite::AssociatedFileRelationship
        | Rewrite::AssociatedFileMediaType
        | Rewrite::SuppliedMediaType
        | Rewrite::ConfigurationNamed
        | Rewrite::AutomaticStatesRemoved
        | Rewrite::OptionalContentOrder
        | Rewrite::ToUnicode
        | Rewrite::RestateFontMetrics
        | Rewrite::FontRedrawn
        | Rewrite::RestateVerticalFontMetrics
        | Rewrite::FontWidthArrayRestated
        | Rewrite::FontWidthsStated
        | Rewrite::Type3WidthRestated
        | Rewrite::WriteModeAgreed
        | Rewrite::DescriptorSetRemoved
        | Rewrite::UnshownProgramRemoved => None,
        // A font's dictionary or program restated as what its bytes are, every code reaching the
        // glyph it reached and every name, map and encoding a reader derives text from kept.
        Rewrite::FontTypeStated
        | Rewrite::FontSubtypeStated
        | Rewrite::BaseFontNamed
        | Rewrite::CidToGidIdentity
        | Rewrite::CidToGidMapRemoved
        | Rewrite::CompactFontRealsRestated
        | Rewrite::CompactFontLayoutFollowed
        | Rewrite::Type1FontFormatFollowed
        | Rewrite::SfntFontFormatFollowed
        | Rewrite::CidKeyedProgramWritten
        | Rewrite::EncodingCmapRestated
        | Rewrite::FontMapsAsRead
        | Rewrite::FontProgramAsRead
        | Rewrite::FontProgramRefiled
        | Rewrite::CollectionRestated
        | Rewrite::ShippedCMapEmbedded
        | Rewrite::Type3GlyphDescribed
        | Rewrite::Type3NotdefRenamed => None,
        // An annotation's appearance: the annotation is where it was in the tree, with its
        // `/Contents`, and only what it draws is built or reduced to its normal state.
        Rewrite::AnnotationFlags
        | Rewrite::ExtraAppearanceStatesRemoved
        | Rewrite::AppearanceDictionary
        | Rewrite::NormalAppearanceFromState
        | Rewrite::WidgetAppearance => None,
        // An annotation taken off its page with its object reference, the element that held
        // nothing else and its parent-tree entry (`super::removed_structure`): the tree describes
        // what the page shows, and part 1 section 7.18.1 reads nothing of an annotation that
        // is not there.
        Rewrite::ForbiddenAnnotationRemoved | Rewrite::HiddenAnnotationRemoved => None,
        // XFA's template goes and the AcroForm stays; part 1 section 7.15 already forbids the
        // dynamic forms that are the template's alone.
        Rewrite::XfaRemoved => None,
        // A photograph, a face the file did not embed, or a font defined for text that named
        // none.
        Rewrite::SubstituteFontProgram if photographed => return Some(Unshown::PagePhotographed),
        Rewrite::SubstituteFontProgram | Rewrite::EmptyResourceDefined => Some(FONT),
        // A symbolic font's `/Encoding` removal is named here for a document that does not meet
        // its part; `unshown` lifts it for one that does (ADR 8966).
        Rewrite::SymbolicTrueTypeEncodingRemoved
        | Rewrite::StandardTrueTypeEncoding
        | Rewrite::StandardRouteNames
        | Rewrite::TrueTypeCmapRestated
        | Rewrite::NotdefGlyphGiven => Some(ENCODING),
        // Content written as the reader drew it, removed, appended or placed onto a page,
        // none of which the structure tree tags.
        Rewrite::DamagedDataAsDecoded
        | Rewrite::UndecodableStreamRemoved
        | Rewrite::PreservedAsPage
        | Rewrite::RelocatedOnPage
        | Rewrite::PreservedAsAttachment => Some(CONTENT),
        Rewrite::ActualTextRemoved => Some(REPLACEMENT_TEXT),
        Rewrite::CatalogLanguageRestated | Rewrite::MarkedLanguagesRestated => Some(LANGUAGE),
        Rewrite::HiddenAnnotationShown | Rewrite::AnnotationFlagsByShape => Some(ANNOTATIONS_SHOWN),
        Rewrite::PropertyOutsideItsSchema
        | Rewrite::FreshMetadataPacket
        | Rewrite::ExtensionContainerDiscarded
        | Rewrite::HistoryEntryRemoved => Some(PACKET),
        Rewrite::EmbeddedFileRemoved
        | Rewrite::AttachedPdfConverted
        | Rewrite::DerivedEmbeddedFile => Some(FILES),
        Rewrite::RoleMapSupplied => Some(ROLES),
    };
    reads.map(|reads| Unshown::ArchivalRewrite {
        rewrite: rewrite.word(),
        reads,
    })
}

/// Why `document`'s claim cannot cross a conversion to `target` making `rewrites`, or nothing
/// where it can.
///
/// Empty where the document claims no part, or claims one it meets and every rewrite is neutral.
/// One rewrite's bearing depends on the claim rather than on the rewrite: ISO 14289-1 section 6.1
/// says a part 1 file's version "may be any value from 1.0 to 1.7", and ISO 19005-4 asks for PDF
/// 2.0, so a part 1 claim does not cross a header rewritten for that part. The same section says
/// the value "shall not be used in determining whether a file is in conformance"; the claim is
/// cut all the same, because a file outside the range the part states is not one this conversion
/// can show the part was written for. Part 2 is the mirror: ISO/TS 32005 5.1, which part 2's
/// section 6.2 requires, has a conforming file versioned as PDF 2.0, so a part 2 claim does not
/// cross a source stating 2.0 written at PDF/A-2 as 1.7.
#[must_use]
pub(super) fn unshown(
    document: &Document,
    rewrites: &BTreeSet<Rewrite>,
    photographed: bool,
    target: Target,
) -> Vec<Unshown> {
    let Some(claim) = Claim::of(document) else {
        return Vec::new();
    };
    let mut because = Vec::new();
    let shortfall = pdfua::Shortfall::of(document, &claim);
    let met = shortfall.is_none();
    if let Some(shortfall) = shortfall {
        because.push(Unshown::PartNotMet(shortfall));
    }
    if claim.part_number() == Some(1)
        && target.part() == Part::Four
        && rewrites.contains(&Rewrite::FileHeader)
    {
        because.push(Unshown::ArchivalRewrite {
            rewrite: Rewrite::FileHeader.word(),
            reads: VERSION,
        });
    }
    // The mirror at part 2: a part 2 claim over a source stating PDF 2.0 does not cross a header
    // and a catalog lowered to 1.7, since ISO/TS 32005, which part 2 requires, asks the file to be
    // versioned as PDF 2.0 (`doc/adr/4774`).
    if claim.part_number() == Some(2)
        && target.part() == Part::Two
        && document.version().is_some_and(|stated| stated.major == 2)
        && (rewrites.contains(&Rewrite::FileHeader) || rewrites.contains(&Rewrite::CatalogVersion))
    {
        because.push(Unshown::ArchivalRewrite {
            rewrite: Rewrite::FileHeader.word(),
            reads: VERSION_TWO,
        });
    }
    for rewrite in rewrites {
        if met && *rewrite == Rewrite::SymbolicTrueTypeEncodingRemoved {
            // ISO 14289-1 section 7.21.6 and ISO 14289-2 section 8.4.5.7 each require it: "Symbolic
            // TrueType fonts shall not contain an Encoding entry in the font dictionary", and
            // `pdfua::check` reads that sentence over every font a resource dictionary beneath a
            // page names. A document meeting its part therefore has no such font there, so the
            // removal reaches only fonts no page names — a form's `/DR` face — and no operator
            // shows a code in them. ISO 32000-2 §9.10.2's methods each map a character code, and
            // with no code shown the removal changes no text's Unicode value (ADR 8966).
            continue;
        }
        if let Some(reason) = bearing(*rewrite, photographed)
            && !because.contains(&reason)
        {
            because.push(reason);
        }
    }
    because
}
