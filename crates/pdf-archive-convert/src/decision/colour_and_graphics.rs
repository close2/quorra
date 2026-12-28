//! The colour and graphics family of the decision table: the rows whose requirement identifier
//! begins `graphics/`, the sentences those rows quote, and the answers for device colour that
//! read what the preparation found. `doc/pdfa-blocking-issues.md` section 4 is the same family.
//!
//! Whichever of [`super::REMEDIES`], [`super::CONDITIONAL`], [`super::SHAPES`] and
//! [`super::refused_by_name_rows`] this family has rows for reads them beside every other family's, and
//! the dispatch in [`super`] reads only those four tables, so where a row is written decides
//! nothing about its answer (`doc/adr/2634`).

use pdf_archive::survey::DeviceFamily;

use super::super::prepare::{Intent, Prepared, ProfileSource};
use super::super::rewrite::Rewrite;
use super::{
    Answer, Authorisations, Because, Conditional, Decision, Loss, Losses, Remedy, Shape, answer_of,
    losing,
};

/// What adding an output intent asserts, which is `doc/questions/A18`'s condition on allowing it.
///
/// The answer attaches this to the permission rather than to the code: the difference has to be
/// **visible in the report, not only in the bytes**. `doc/adr/0927` has the argument — an output
/// intent is what a conforming reader colour-manages device colours *through*, so writing one
/// down records the interpretation this renderer was applying anyway (§10.4.2) and at the same
/// time changes what a *different* reader is told those colours mean.
pub(super) const OUTPUT_INTENT_REINTERPRETS: &str = "a PDF/A output intent is what a conforming reader \
     colour-manages device colours through, so every DeviceGray, DeviceRGB and DeviceCMYK value \
     in this file now means what the destination \
     profile says it means, and the same profile becomes the default blending space for \
     transparency. This renderer already showed those colours that way; another reader may not \
     have, and for content separated for a particular press the difference is real rather than \
     imperceptible — supply that press's profile with --output-intent-profile instead";

/// What adding an output intent asserts where its destination profile is the CMYK press this
/// program ships, which the file did not already state (`doc/adr/2691`).
///
/// [`OUTPUT_INTENT_REINTERPRETS`]'s second sentence is true of an RGB or a grey profile, which
/// draw a device colour where this renderer drew it to within a level of 255, and false of a
/// CMYK one: ISO 32000-2 §8.6.4.1 has device colours "map directly (or by simple conversions)"
/// to a device's colourants, and with no profile in the file this renderer drew `DeviceCMYK`
/// through its own assumed process inks (`pdf_colour::assumed_press`, ADR 0263), which no ICC
/// profile states. So the output draws those colours through a different press than the source
/// did, and the sentence that is the condition of the rewrite (`doc/adr/0927`) says so.
const OUTPUT_INTENT_STATES_THE_SHIPPED_PRESS: &str = "a PDF/A output intent is what a \
     conforming reader colour-manages device colours through, so every DeviceGray, DeviceRGB and \
     DeviceCMYK value in this file now means what the destination profile says it means, and the \
     same profile becomes the default blending space for transparency. That profile is the CMYK \
     press this program ships, and this file named no press: this renderer drew its DeviceCMYK \
     colours through its own assumed process inks, which no ICC profile states, so they now draw \
     differently here as well as in other readers, most where the press's inks lie outside what \
     a screen shows. For content separated for a particular press, supply that press's profile \
     with --output-intent-profile instead";

/// [`OUTPUT_INTENT_STATES_THE_SHIPPED_PRESS`] where the CMYK press is the one the operator's
/// configuration names (`doc/adr/2705`): the same move of the drawing, and the press is theirs,
/// named once for every document whose press nobody stated rather than for this one.
const OUTPUT_INTENT_STATES_THE_CONFIGURED_PRESS: &str = "a PDF/A output intent is what a \
     conforming reader colour-manages device colours through, so every DeviceGray, DeviceRGB and \
     DeviceCMYK value in this file now means what the destination profile says it means, and the \
     same profile becomes the default blending space for transparency. That profile is the CMYK \
     press your configuration names, and this file named no press: this renderer drew its \
     DeviceCMYK colours through its own assumed process inks, which no ICC profile states, so \
     they now draw differently here as well as in other readers, most where the press's inks lie \
     outside what a screen shows. For content separated for another press, supply that press's \
     profile with --output-intent-profile instead";

/// [`OUTPUT_INTENT_STATES_THE_SHIPPED_PRESS`] where the CMYK profile is the operator's
/// (`doc/adr/2691`): the same move of the drawing, and the press is a statement the operator made.
const OUTPUT_INTENT_STATES_THE_SUPPLIED_PRESS: &str = "a PDF/A output intent is what a \
     conforming reader colour-manages device colours through, so every DeviceGray, DeviceRGB and \
     DeviceCMYK value in this file now means what the destination profile says it means, and the \
     same profile becomes the default blending space for transparency. That profile is the CMYK \
     one you supplied with --output-intent-profile, your statement of the press this document \
     was made for; this file named none, and this renderer drew its DeviceCMYK colours through \
     its own assumed process inks, which no ICC profile states, so they now draw differently \
     here as well as in other readers";

/// What adding an output intent asserts where its destination profile is the one this program
/// writes of its own assumed process inks (`doc/adr/2700`, the owner's answer A780).
///
/// [`OUTPUT_INTENT_REINTERPRETS`]'s claim that this renderer already showed the colours that way
/// is true here: the profile is a sampling of the ink cube the source's `DeviceCMYK` was drawn
/// through, fine enough that the tests of `pdf-colour`'s `inks_profile` hold every fill and every
/// press sample within one level of 255.
///
/// What the claim does not cover is a grey inside a soft mask (`doc/adr/2708`). A `/Luminosity`
/// group stating `/CS /DeviceCMYK` composites in the profile's four components once the profile
/// is the intent, and a `DeviceGray` colour painted into it is separated into them by the
/// profile's own `B2A` (ADR 0796) where the source took ISO 32000-2 §10.4.2.3's black alone; the
/// other direction, an isolated `/DeviceCMYK` group drawn into a `/DeviceGray` mask group, leaves
/// the profile colorimetrically where the source took §10.4.2.3's grey. §11.5.3's device branch, which this reader takes in every space (ADR 2552), weighs the two
/// separations differently, and in the six documents measured the masks moved by up to 25
/// levels while the pages' own blending moved by at most one. ISO 19005-2 and ISO 19005-4
/// section 6.2.4.3 have a conforming reader convert a grey under a CMYK intent by the classic
/// method, which would draw those masks as the source did; whether this reader does is `Q788`. The sentence
/// also says what the profile is not, because its description does: a characterisation of a
/// renderer, not of a press.
const OUTPUT_INTENT_STATES_THE_ASSUMED_INKS: &str = "a PDF/A output intent is what a conforming \
     reader colour-manages device colours through, so every DeviceGray, DeviceRGB and DeviceCMYK \
     value in this file now means what the destination profile says it means, and the same \
     profile becomes the default blending space for transparency. This file named no press, and \
     that profile states the process inks this renderer assumed for its DeviceCMYK colours, so \
     this renderer already showed those colours that way, and another reader following the \
     profile shows them the same way. Its DeviceGray colours a conforming reader draws as the \
     profile's black ink alone unless a DefaultGray reads them first, and this conversion writes \
     one stating the neutral grey this renderer showed wherever the file paints grey, except in \
     a file compositing grey in four components, as a soft mask built of grey does: there the \
     black ink alone is what the source drew too, so the mask masks as it did, and the file's \
     DeviceGray row in this report says which was done. The profile characterises this \
     renderer and not a physical press, so for content separated for a particular press, \
     supply that press's profile with --output-intent-profile instead";

/// [`OUTPUT_INTENT_REINTERPRETS`] where the destination profile is an RGB one the operator
/// supplied with `--output-intent-profile` (`doc/adr/4067`).
///
/// The row's own claim that this renderer already showed the colours that way is true of the
/// shipped sRGB profile only: the source's `DeviceRGB` was drawn as sRGB (ADR 0009), and the
/// output's is drawn through the intent of the same component count, so a profile with other
/// primaries or other curves moves every `DeviceRGB` colour, here as in other readers, and every
/// transparent page's blending with it (ISO 19005-2 section 6.2.10).
const OUTPUT_INTENT_STATES_THE_SUPPLIED_RGB: &str = "a PDF/A output intent is what a conforming \
     reader colour-manages device colours through, so every DeviceRGB value in this file now means \
     what the destination profile says it means, and the same profile becomes the default \
     blending space for transparency. That profile is the RGB one you supplied with \
     --output-intent-profile, your statement of what those values mean; this file named none, and \
     this renderer drew its DeviceRGB colours as sRGB, so wherever your profile differs from sRGB \
     they now draw differently here as well as in other readers";

/// [`OUTPUT_INTENT_REINTERPRETS`] where the destination profile is a grey one the operator
/// supplied (`doc/adr/4067`): the source's `DeviceGray` was drawn as a neutral grey of equal sRGB
/// components (§10.4.2.2), and the output's is drawn through the profile's own curve.
const OUTPUT_INTENT_STATES_THE_SUPPLIED_GREY: &str = "a PDF/A output intent is what a conforming \
     reader colour-manages device colours through, so every DeviceGray value in this file now \
     means what the destination profile says it means, and the same profile becomes the default \
     blending space for transparency. That profile is the grey one you supplied with \
     --output-intent-profile, your statement of what those values mean; this file named none, and \
     this renderer drew its DeviceGray colours as sRGB greys of the same value, so wherever your \
     profile's tone curve differs from sRGB's they now draw differently here as well as in other \
     readers";

/// The sentence a stated output intent carries: `row`'s own, unless the intent is a profile this
/// conversion adds that this renderer did not draw the source through. A CMYK press moves the
/// drawing where it is a real one (`doc/adr/2691`) and not where it is the assumed inks
/// (`doc/adr/2700`); an RGB or grey profile the operator supplied moves it as far as it differs
/// from what this renderer drew those device colours as (`doc/adr/4067`). The shipped sRGB
/// profile draws `DeviceRGB` within a level, so it keeps the row's sentence, and no grey profile
/// is shipped as an intent nor configured.
///
/// A profile the file already held is the one this renderer drew the source through, so the row's
/// sentence stays true of it whatever its family.
pub(super) fn output_intent_sentence(intent: &Intent, row: &'static str) -> &'static str {
    if row != OUTPUT_INTENT_REINTERPRETS {
        return row;
    }
    match (intent.family, intent.reported.source) {
        (DeviceFamily::Cmyk, ProfileSource::Shipped) if intent.assumed_inks => {
            OUTPUT_INTENT_STATES_THE_ASSUMED_INKS
        }
        (DeviceFamily::Cmyk, ProfileSource::Shipped) => OUTPUT_INTENT_STATES_THE_SHIPPED_PRESS,
        (DeviceFamily::Cmyk, ProfileSource::Supplied) => OUTPUT_INTENT_STATES_THE_SUPPLIED_PRESS,
        (DeviceFamily::Cmyk, ProfileSource::Configured) => {
            OUTPUT_INTENT_STATES_THE_CONFIGURED_PRESS
        }
        (DeviceFamily::Rgb, ProfileSource::Supplied) => OUTPUT_INTENT_STATES_THE_SUPPLIED_RGB,
        (DeviceFamily::Gray, ProfileSource::Supplied) => OUTPUT_INTENT_STATES_THE_SUPPLIED_GREY,
        (_, ProfileSource::AlreadyInTheFile)
        | (
            DeviceFamily::Rgb | DeviceFamily::Gray,
            ProfileSource::Shipped | ProfileSource::Configured,
        ) => row,
    }
}

/// What restating a rendering intent asserts, which is `doc/adr/0948`'s condition on it.
///
/// Nothing is lost and something is all the same different: the file used to state a name whose
/// meaning §8.6.5.8 settles for a *processor*, and now states the name itself. A reader that had
/// recognised the producer's private intent — the one case the standard does not govern — sees
/// the substitute instead.
const RENDERING_INTENT_REINTERPRETS: &str = "a rendering intent this file states is not one of \
     the four the base standard defines, and the entry now names RelativeColorimetric — which is \
     the intent that subclause has every conforming processor use for a name it does not \
     recognise. The requirement binds a PDF/A-2 target alone, so the base standard it has to \
     hold under is ISO 32000-1:2008, whose 8.6.5.8 states the same rule of a conforming reader \
     as ISO 32000-2's does of a processor. \
     No colour value changes and no mark moves; what changes is that a reader which happened to \
     know the producer's own name for an intent is no longer told it. The report names every \
     entry restated";

/// What removing an identity transfer function asserts (`doc/adr/1952` section 3).
const IDENTITY_TRANSFER_REINTERPRETS: &str = "a graphics state in this file states TR \
     Identity, which ISO 19005 forbids, and no graphics state in it states any other transfer \
     function, so the entry is removed. ISO 32000-2 8.4.1's Table 52 leaves the initial transfer \
     function device dependent; on this reader's device it is the identity, so every colour is \
     drawn where it was. On a device whose own default is not the identity, the producer's \
     reset to the identity no longer happens. The report names every graphics state rewritten";

/// What restating a blend mode array asserts, which is `doc/adr/0948`'s condition on it.
const BLEND_MODE_REINTERPRETS: &str = "a BM entry in this file is an array naming no blend mode \
     ISO 32000-2 defines, and it now names Normal — which is what §8.4.1's Table 57 has every \
     reader take from such an array. Nothing composites differently for any conforming reader; \
     what changes is that a reader which recognised one of the producer's own names would have \
     used it, and now uses Normal like everybody else";

/// The one requirement identifier that will not fit beside its key inside 100 columns.
const CMYK_UNDER_PART_FOUR: &str =
    "graphics/device-cmyk-needs-a-default-a-blending-space-or-a-cmyk-output-intent";

/// This family's rows of [`super::REMEDIES`].
pub(super) const REMEDIES: &[Remedy] = &[
    // ISO 19005-2 section 6.2.8.1, ISO 19005-4 section 6.2.7.1 — the one row of section 4.7's table
    // marked *not quite mechanical*, and therefore the one that has to be authorised.
    Remedy {
        requirement: "graphics/image-interpolation-is-off",
        answer: Answer::Loses(Loss::ImageSmoothing, Rewrite::InterpolationOff),
    },
    // The same entry abbreviated `/I` inside an inline image's `BI` dictionary, at the same loss:
    // the owner's `A978` makes it the second closed content-stream exception beside `A50`, the
    // value written false and no other byte of the producer's stream moved
    // (`super::super::inline_smoothing`, `doc/adr/3373`).
    Remedy {
        requirement: "graphics/inline-image-interpolation-is-off",
        answer: Answer::Loses(Loss::ImageSmoothing, Rewrite::InlineInterpolationOff),
    },
    // ISO 19005-2 section 6.2.8.3, ISO 19005-4 section 6.2.7.3. The two colour-box rows, answered
    // by removing specifications rather than by writing one: the sentence after the method's says
    // a conforming processor shall use only the selected colour space and shall ignore all the
    // others, so what goes is what the part itself directs a processor to ignore. `super::super::jpeg2000`
    // has the whole reading, including which box the standards' own sentences select and which
    // shapes stay refused because nothing selects one.
    Remedy {
        requirement: "graphics/jpeg2000-one-best-colour-space-specification",
        answer: Answer::Loses(
            Loss::Jpeg2000ColourFallback,
            Rewrite::Jpeg2000ColourSpecifications,
        ),
    },
    Remedy {
        requirement: "graphics/jpeg2000-colour-specification-method",
        answer: Answer::Loses(
            Loss::Jpeg2000ColourFallback,
            Rewrite::Jpeg2000ColourSpecifications,
        ),
    },
    Remedy {
        requirement: "graphics/no-image-alternates-or-opi",
        answer: Answer::Mechanical(Rewrite::ImageAlternatesAndOpi),
    },
    // ISO 19005-2 section 6.2.9.1, ISO 19005-4 section 6.2.8.1. This row and the two after it take
    // what the file states for a printer and no window shows: every page keeps its picture, and
    // what a PostScript printer or a prepress server would have drawn is the loss (ADR 9858).
    Remedy {
        requirement: "graphics/no-form-xobject-opi",
        answer: Answer::Loses(Loss::PostscriptForPrint, Rewrite::FormOpi),
    },
    // ISO 19005-2 section 6.2.9.1's other two keys, which part 4 does not state because PDF 2.0
    // defines neither.
    Remedy {
        requirement: "graphics/no-postscript-passthrough-in-a-form-xobject",
        answer: Answer::Loses(Loss::PostscriptForPrint, Rewrite::FormPostScript),
    },
    // ISO 19005-2 section 6.2.9.3.
    Remedy {
        requirement: "graphics/no-postscript-xobjects",
        answer: Answer::Loses(Loss::PostscriptForPrint, Rewrite::PostScriptXObject),
    },
    // ISO 19005-2 section 6.2.3, ISO 19005-4 section 6.2.3: the entries of one `OutputIntents`
    // array name one profile object. Mechanical because the preparation performs it only where
    // the objects carry the same profile bytes under the same stream dictionary — an array whose
    // entries name genuinely different destinations keeps its refusal, in `super::super::sites`.
    Remedy {
        requirement: "graphics/one-destination-profile-per-output-intents-array",
        answer: Answer::Mechanical(Rewrite::SharedDestinationProfile),
    },
    // ISO 19005-4 section 6.2.3: a page's own `OutputIntents` array, held to the catalog's
    // rules. Mechanical on the same proof — an entry is pointed at another's object only where the
    // two carry the same profile (`doc/adr/5573`) — and where a profile's header is restated as what
    // its bytes are; a profile that is not one the clause admits is replaced, as `CONDITIONAL` says
    // (ADR 10510).
    Remedy {
        requirement: "graphics/page-output-intents-have-the-same-shape",
        answer: Answer::Mechanical(Rewrite::PageSharedDestinationProfile),
    },
    // ISO 19005-2 section 6.2.4.4, ISO 19005-4 section 6.2.4.4: a spot colourant's own entry in
    // the `/Colorants` dictionary. Mechanical because the entry written is either the
    // `Separation` array this file already states for that colourant, which the same subclause
    // requires every Separation of the name to agree with, or the `DeviceN` space's own
    // transform restricted exactly to that colourant alone (`super::super::spot_separation`,
    // `doc/adr/2690`); a transform that could only be resampled is refused there by name.
    Remedy {
        requirement: "graphics/spot-colourants-appear-in-the-colorants-dictionary",
        answer: Answer::Mechanical(Rewrite::SpotColorantEntry),
    },
    // ISO 19005-2 section 6.2.4.3, ISO 19005-4 section 6.2.4.3, and the two transparency
    // subclauses that turn on the same sentence — ISO 19005-2 section 6.2.10 and ISO 19005-4
    // section 6.2.9. Every one of them licenses a device colour space through a PDF/A output
    // intent, so one intent answers all of them at once; which of them it actually answers turns
    // on the destination profile's own colour family, which is what `Answer::Stated` carries.
    // `DeviceRGB`'s rows admit a device independent `/DefaultRGB` as well, which is the licence
    // left where the profile in hand is of another family (`doc/adr/2114`). Part 4's row reaches a
    // 3D stream's `DeviceRGB` too, and both licences answer it: the intent is the page's, and ISO
    // 32000-2's erratum #18 has the page's `/DefaultRGB` stand in for the name (ADR 6486).
    Remedy {
        requirement: "graphics/device-rgb-needs-a-default-or-an-rgb-output-intent",
        answer: Answer::RgbUnderPartTwoOrFour(Some(DeviceFamily::Rgb)),
    },
    Remedy {
        requirement: "graphics/device-rgb-needs-a-default-a-blending-space-or-an-rgb-output-intent",
        answer: Answer::RgbUnderPartTwoOrFour(Some(DeviceFamily::Rgb)),
    },
    // The one sentence of ISO 19005-2 section 6.2.4.3 that offers two licences rather than one,
    // and the reason `Answer::CmykUnderPartTwo` exists: which of them this verb takes is decided
    // per document, on the colour family of the profile in hand.
    Remedy {
        requirement: "graphics/device-cmyk-needs-a-default-or-a-cmyk-output-intent",
        answer: Answer::CmykUnderPartTwo,
    },
    Remedy {
        requirement: CMYK_UNDER_PART_FOUR,
        answer: Answer::CmykUnderPartFour,
    },
    // Both parts license `DeviceGray` through a PDF/A output intent of *any* family, and neither
    // page-level rule below asks anything of the profile either. Beside a CMYK intent this
    // conversion adds, which would draw the grey as the press's black ink, the `/DefaultGray` the
    // same sentence admits keeps the grey the window drew (`doc/adr/4066`).
    Remedy {
        requirement: "graphics/device-gray-needs-a-default-or-an-output-intent",
        answer: Answer::GreyUnderAnyIntent,
    },
    Remedy {
        requirement: "graphics/device-gray-needs-a-default-or-a-current-output-intent",
        answer: Answer::GreyUnderAnyIntent,
    },
    // ISO 19005-4 section 6.2.3's page-level rule binds only where the *document* states no
    // PDF/A output intent, so a document-level one answers it outright. Page-level intents are
    // therefore a facility this converter declines rather than one it has no occasion for, and
    // `doc/adr/1153` section 4 is the argument: taking them means writing no document-level
    // intent at all, an `OutputIntents` array on *every* device-dependent page, and a refusal
    // still left for any single page that draws in both RGB and CMYK.
    Remedy {
        requirement: "graphics/a-device-dependent-page-carries-an-output-intent",
        answer: Answer::Stated(None, Rewrite::OutputIntent, OUTPUT_INTENT_REINTERPRETS),
    },
    Remedy {
        requirement: "graphics/a-transparent-page-has-a-blending-space",
        answer: Answer::Stated(None, Rewrite::OutputIntent, OUTPUT_INTENT_REINTERPRETS),
    },
    Remedy {
        requirement: "graphics/a-transparent-page-has-a-blending-space-or-an-output-intent",
        answer: Answer::Stated(None, Rewrite::OutputIntent, OUTPUT_INTENT_REINTERPRETS),
    },
    // ISO 19005-2 section 6.2.10 and ISO 19005-4 section 6.2.9 make a transparency group's `CS`
    // subject to the colour subclauses, and ISO 19005-2 section 6.2.4.5 and ISO 19005-4 section
    // 6.2.4.5 do the same for what underlies an `Indexed` or a `Pattern`, section 6.2.4.4 for a
    // `Separation` or `DeviceN` alternate. Which family each of those turns out to need is a fact
    // about the document rather than about the requirement, so these rows state no family and the
    // output's own verdict is what decides whether the intent answered them — which is exactly the
    // case `doc/adr/0947`'s fourth decision built the net for. Each sends a space to section
    // 6.2.4.3, so each takes the `/DefaultRGB` where the document draws in `DeviceRGB` beside a
    // profile of another family: §11.6.6's Table 145 remaps a group's device space through the
    // defaults of the current resource dictionary (`doc/adr/2114`).
    Remedy {
        requirement: "graphics/transparency-group-colour-spaces-obey-the-colour-rules",
        answer: Answer::RgbUnderPartTwoOrFour(None),
    },
    Remedy {
        requirement: "graphics/transparency-group-colour-spaces-obey-the-colour-rules-of-part-four",
        answer: Answer::RgbUnderPartTwoOrFour(None),
    },
    Remedy {
        requirement: "graphics/indexed-and-pattern-base-spaces-obey-the-colour-rules",
        answer: Answer::RgbUnderPartTwoOrFour(None),
    },
    Remedy {
        requirement: "graphics/indexed-and-pattern-base-spaces-obey-the-colour-rules-of-part-four",
        answer: Answer::RgbUnderPartTwoOrFour(None),
    },
    Remedy {
        requirement: "graphics/separation-alternate-spaces-obey-the-colour-rules",
        answer: Answer::RgbUnderPartTwoOrFour(None),
    },
    Remedy {
        requirement: "graphics/separation-alternate-spaces-obey-the-colour-rules-of-part-four",
        answer: Answer::RgbUnderPartTwoOrFour(None),
    },
    // -----------------------------------------------------------------------------------------
    // `doc/pdf-a-mitigations.md` section 13.3, *owed, not optional*: the refusals whose right
    // answer loses nothing and which were waiting on code rather than on a decision. Each row's
    // clause is beside it; `super::super::sites` is where each works out which objects it reaches, and
    // is also what refuses a document failing in the shape the standard leaves unanswered.
    // -----------------------------------------------------------------------------------------

    // ISO 19005-2 section 6.2.3, ISO 19005-4 section 6.2.3: a destination profile of a class or a
    // colour space neither part admits. Where this reader does not draw through it and the slot is
    // RGB the replacement states what it drew (`doc/adr/2007`); where it does, `answer_of` moves the
    // profile to the default colour space or takes a loss, as `CONDITIONAL` says (ADR 9816).
    Remedy {
        requirement: "graphics/destination-profile-class-and-colour-space",
        answer: Answer::Stated(
            None,
            Rewrite::DestinationProfileReplaced,
            DESTINATION_REPLACED_REINTERPRETS,
        ),
    },
    // ISO 19005-2 section 6.2.3, ISO 19005-4 section 6.2.3: the tag and identifier rows, where
    // the destination profile's header alone fails them — a version 5 header on a profile written
    // in ICC.1:1998-09's tags and types, or a stale Profile ID. One rewrite answers both rows, and
    // `super::super::destination` names each other case's refusal (`doc/adr/2021`).
    // The same subclauses' first sentence, where a PDF/A entry identified as `Custom` states no
    // profile at all: it is given the one this conversion's own entry would name
    // (`super::super::prepare::SuppliedDestination`, `doc/adr/2035`).
    Remedy {
        requirement: "graphics/pdfa-output-intent-states-a-destination-profile",
        answer: Answer::Stated(
            None,
            Rewrite::DestinationProfileSupplied,
            DESTINATION_SUPPLIED_REINTERPRETS,
        ),
    },
    Remedy {
        requirement: "graphics/destination-profile-carries-the-tags-its-class-requires",
        answer: Answer::Stated(
            None,
            Rewrite::DestinationProfileRestated,
            DESTINATION_RESTATED_REINTERPRETS,
        ),
    },
    Remedy {
        requirement: "graphics/destination-profile-states-a-correct-profile-id",
        answer: Answer::Stated(
            None,
            Rewrite::DestinationProfileRestated,
            DESTINATION_RESTATED_REINTERPRETS,
        ),
    },
    // ISO 19005-2 section 6.2.5, ISO 19005-4 section 6.2.5. Stated where every `/TR` is the
    // identity (`doc/adr/1952` section 3), and a loss where one is not (`doc/adr/1964`):
    // `answer_of` routes on what `super::super::transfer` found, as `CONDITIONAL` says.
    Remedy {
        requirement: "graphics/no-transfer-function-in-a-graphics-state",
        answer: Answer::Stated(
            None,
            Rewrite::IdentityTransferFunctionRemoved,
            IDENTITY_TRANSFER_REINTERPRETS,
        ),
    },
    // The `/TR2` row beside it, the same removal's two answers over Table 57's `Default`
    // (`doc/adr/1978` section 6).
    Remedy {
        requirement: "graphics/second-transfer-function-is-default",
        answer: Answer::Stated(
            None,
            Rewrite::IdentityTransferFunctionRemoved,
            SECOND_IDENTITY_REINTERPRETS,
        ),
    },
    // A halftone's `TransferFunction` where §10.6.5.6 requires none: the same removal's two
    // answers, its `Identity` free wherever it stands (`doc/adr/2007`).
    Remedy {
        requirement: "graphics/halftone-transfer-function-only-where-required",
        answer: Answer::Stated(
            None,
            Rewrite::IdentityTransferFunctionRemoved,
            HALFTONE_IDENTITY_REINTERPRETS,
        ),
    },
    // ISO 19005-4 section 6.2.3 in every output intent, ISO 19005-2 section 6.2.3 in a PDF/X one:
    // `DestOutputProfileRef` goes where the same intent embeds its profile, and
    // `super::super::sites::profile_references` names each other shape's refusal (`doc/adr/2083`).
    Remedy {
        requirement: "graphics/no-destination-profile-reference",
        answer: Answer::Stated(
            None,
            Rewrite::DestinationProfileReferenceRemoved,
            PROFILE_REFERENCE_REINTERPRETS,
        ),
    },
    Remedy {
        requirement: "graphics/no-destination-profile-reference-in-a-pdfx-output-intent",
        answer: Answer::Stated(
            None,
            Rewrite::DestinationProfileReferenceRemoved,
            PROFILE_REFERENCE_REINTERPRETS,
        ),
    },
    // ISO 19005-2 section 6.2.6, which part 4 does not state.
    Remedy {
        requirement: "graphics/rendering-intent-entries-name-one-of-four",
        answer: Answer::Stated(
            None,
            Rewrite::RenderingIntent,
            RENDERING_INTENT_REINTERPRETS,
        ),
    },
    // ISO 19005-2 section 6.2.10, ISO 19005-4 section 6.2.9: the array half of each as stated,
    // and the bare-name half at the loss `content-as-drawn` (`super::super::decide`).
    Remedy {
        requirement: "graphics/graphics-state-blend-modes-are-defined",
        answer: Answer::Stated(None, Rewrite::BlendModeNormal, BLEND_MODE_REINTERPRETS),
    },
    Remedy {
        requirement: "graphics/annotation-blend-modes-are-defined",
        answer: Answer::Stated(None, Rewrite::BlendModeNormal, BLEND_MODE_REINTERPRETS),
    },
    // ISO 19005-2 section 6.2.5, ISO 19005-4 section 6.2.5: a halftone's device pointer, whose
    // removal moves nothing on a screen and changes what a press does (`doc/adr/1965`).
    Remedy {
        requirement: "graphics/no-halftone-name",
        answer: Answer::Loses(Loss::HalftoneName, Rewrite::HalftoneNameRemoved),
    },
    // The same subclauses' halftone type and part 4's origin: a press's screen, replaced by its
    // own or placed at its own origin, and nothing on a screen moved (`doc/adr/2034`).
    Remedy {
        requirement: "graphics/halftone-type-is-one-or-five",
        answer: Answer::Loses(Loss::Halftone, Rewrite::HalftoneWrittenDefault),
    },
    Remedy {
        requirement: "graphics/no-halftone-origin-in-a-graphics-state",
        answer: Answer::Loses(Loss::Halftone, Rewrite::HalftoneOriginRemoved),
    },
    // Part 2's halftone phase, an entry neither ISO 32000-1 nor ISO 32000-2 defines, so that no
    // processor of the base standard reads it (`doc/adr/2035`).
    Remedy {
        requirement: "graphics/no-halftone-phase-in-a-graphics-state",
        answer: Answer::Stated(
            None,
            Rewrite::HalftonePhaseRemoved,
            HALFTONE_PHASE_REINTERPRETS,
        ),
    },
    // ISO 19005-2 section 6.2.4.2, ISO 19005-4 section 6.2.4.2. Stated where the states setting
    // the mode govern no `DeviceCMYK` mark, and a loss where one does (`doc/adr/1978`):
    // `answer_of` routes on what `super::super::overprint` found, as `CONDITIONAL` says.
    Remedy {
        requirement: "graphics/no-overprint-mode-one-under-icc-cmyk",
        answer: Answer::Stated(
            None,
            Rewrite::OverprintModeRestated,
            OVERPRINT_MODE_REINTERPRETS,
        ),
    },
    // ISO 19005-2 section 6.2.4.2's tag row, where every short profile is one this reader does
    // not draw through: §8.6.5.5's Table 65 alternate is what the page showed. A profile it does
    // draw through and that lacks only a text tag is the operator's `supply`, and one lacking a
    // transform tag is refused; `super::super::icc` says which (`doc/adr/1979`, `doc/adr/1990`).
    Remedy {
        requirement: "graphics/icc-profiles-carry-the-tags-a-permitted-edition-requires",
        answer: Answer::Stated(
            None,
            Rewrite::ProfileAlternateWritten,
            PROFILE_ALTERNATE_REINTERPRETS,
        ),
    },
    // ISO 19005-2 section 6.2.4.2's first sentence, read for the specification a profile's header
    // claims: a profile claiming iccMAX that this reader does not draw through is written as its
    // Table 65 alternate, which is what the page showed, and one it draws through is refused in
    // `super::super::icc` (`doc/adr/3914`).
    Remedy {
        requirement: "graphics/icc-profiles-claim-a-permitted-edition",
        answer: Answer::Stated(
            None,
            Rewrite::ProfileAlternateWritten,
            EDITION_ALTERNATE_REINTERPRETS,
        ),
    },
    // ISO 19005-4 section 6.2.4.2's tag row, which holds a profile to the edition its own header
    // names: the same three answers, read by the part's own text (`doc/adr/2006`).
    Remedy {
        requirement: "graphics/icc-profiles-carry-the-tags-their-version-requires",
        answer: Answer::Stated(
            None,
            Rewrite::ProfileAlternateWritten,
            PROFILE_ALTERNATE_REINTERPRETS,
        ),
    },
    // ISO 19005-4 section 6.2.4.2's first sentence through ISO 32000-2 §8.6.5.5's Table 66: an
    // `N` that is missing or is not the profile's own count states the profile's, which this
    // reader drew with; `super::super::component_counts` refuses a profile it does not draw through or
    // whose header the clause does not admit (`doc/adr/2099`).
    Remedy {
        requirement: "graphics/icc-profiles-conform-to-the-base-standard",
        answer: Answer::Stated(
            None,
            Rewrite::IccComponentCountRestated,
            COMPONENT_COUNT_REINTERPRETS,
        ),
    },
    // ISO 19005-4 section 6.2.4.2's last requirement, and section 6.2.4.4 sending it to an
    // alternate space: an `ICCBased` array whose profile is the one in force at every use is
    // written `DeviceCMYK`, and `super::super::duplicate_profiles` names each refusal (`doc/adr/2098`).
    // A 3D stream's `ColorSpace` is one of those uses (ADR 6525), and the same substitution answers
    // it: ISO 32000-2 Table 311 admits neither a CMYK profile there nor `DeviceCMYK`, so the file
    // breaks that table before and after alike, and the artwork is not drawn here, its appearance is.
    Remedy {
        requirement: "graphics/no-icc-space-duplicating-the-output-intent-profile",
        answer: Answer::Stated(
            None,
            Rewrite::DuplicateProfileWrittenDeviceCmyk,
            DUPLICATE_PROFILE_REINTERPRETS,
        ),
    },
    Remedy {
        requirement: "graphics/separation-alternate-space-does-not-duplicate-a-current-profile",
        answer: Answer::Stated(
            None,
            Rewrite::DuplicateProfileWrittenDeviceCmyk,
            DUPLICATE_PROFILE_REINTERPRETS,
        ),
    },
    // ISO 19005-2 section 6.2.2, ISO 19005-4 section 6.2.2 — the page half of A003's reading.
    Remedy {
        requirement: "graphics/content-streams-have-an-explicit-resources-dictionary",
        answer: Answer::Mechanical(Rewrite::PageResources),
    },
    // ISO 19005-2 section 6.2.2, ISO 19005-4 section 6.2.2 — the second sentence, which
    // `TechNote 0010` A002 reads into part 2 (`doc/adr/2500`).
    Remedy {
        requirement: "graphics/named-resources-are-defined",
        answer: Answer::Mechanical(Rewrite::EmptyResourceDefined),
    },
];

/// This family's rows of [`super::CONDITIONAL`].
pub(super) const CONDITIONAL: &[(&str, Conditional)] = &[
    // A destination profile this reader draws through is the page's default colour space where it
    // can be one, and every colour is drawn as before; replaced where it cannot, or where it drew
    // what no default reaches, the loss is `destination-profile-replaced` (ADR 9816).
    (
        super::super::rejected_destination::SITE,
        Conditional::PerDocument(Losses::one(Loss::DestinationProfileReplaced)),
    ),
    // A page's own destination profile is restated where its header alone is wrong, and otherwise
    // that page's default colour space or replaced, on the same terms (ADR 10510, ADR 10695).
    (
        "graphics/page-output-intents-have-the-same-shape",
        Conditional::PerDocument(Losses::one(Loss::DestinationProfileReplaced)),
    ),
    // A bare blend mode name the standard does not define is restated as the `Normal` this
    // reader draws it as, at the loss `content-as-drawn`; an array is the standard's own answer
    // and loses nothing (`doc/adr/3643`).
    (
        "graphics/graphics-state-blend-modes-are-defined",
        Conditional::PerDocument(Losses::one(Loss::ContentAsDrawn)),
    ),
    (
        "graphics/annotation-blend-modes-are-defined",
        Conditional::PerDocument(Losses::one(Loss::ContentAsDrawn)),
    ),
    // A colour space name nothing defines is defined as the `DeviceGray` this reader draws it in,
    // and a pattern or shading name as one that paints the nothing this reader paints, at the loss
    // `content-as-drawn`; every other category's empty value loses nothing (ADR 8733, ADR 8773).
    (
        "graphics/named-resources-are-defined",
        Conditional::PerDocument(Losses::one(Loss::ContentAsDrawn)),
    ),
    (
        "graphics/no-transfer-function-in-a-graphics-state",
        Conditional::PerDocument(Losses::one(Loss::TransferFunction)),
    ),
    (
        "graphics/second-transfer-function-is-default",
        Conditional::PerDocument(Losses::one(Loss::TransferFunction)),
    ),
    (
        "graphics/halftone-transfer-function-only-where-required",
        Conditional::PerDocument(Losses::one(Loss::TransferFunction)),
    ),
    (
        "graphics/no-overprint-mode-one-under-icc-cmyk",
        Conditional::PerDocument(Losses::one(Loss::OverprintMode)),
    ),
    // ISO 19005-4 section 6.2.4.3's `DeviceCMYK` row: a conversion states the press the operator
    // supplied at no cost, and the one this program ships as the loss `press-assumed`. The
    // `overprint-mode` this row can carry beside it is not listed: a `discard` here would then
    // authorise it, and the loss is the overprint row's to authorise (`doc/adr/2749`).
    (
        CMYK_UNDER_PART_FOUR,
        Conditional::PerDocument(Losses::one(Loss::PressAssumed)),
    ),
    // ISO 19005-2 section 6.2.4.3's `DeviceCMYK` row: the inks' `ICCBased` default is a
    // statement, and the `DeviceN` default written where it cannot be is `cmyk-by-formula`. The
    // press this program ships is `press-assumed`, which the part 4 row authorises at every target
    // (`config::ASKED_AT_EVERY_TARGET`), and `overprint-mode` is the overprint row's, so neither is
    // listed here (`doc/adr/4065`).
    (
        "graphics/device-cmyk-needs-a-default-or-a-cmyk-output-intent",
        Conditional::PerDocument(Losses::one(Loss::CmykByFormula)),
    ),
    // ISO 19005 section 6.2.4.3's `DeviceGray` rows: the `/DefaultGray` of the window's grey is a
    // statement, and the intent alone, where that default is withheld beside a CMYK intent this
    // conversion adds, is `grey-as-the-press-black` (`doc/adr/4146`).
    (
        "graphics/device-gray-needs-a-default-or-an-output-intent",
        Conditional::PerDocument(Losses::one(Loss::GreyAsThePressBlack)),
    ),
    (
        "graphics/device-gray-needs-a-default-or-a-current-output-intent",
        Conditional::PerDocument(Losses::one(Loss::GreyAsThePressBlack)),
    ),
    // ISO 19005-2 section 6.2.8.1, ISO 19005-4 section 6.2.7.1: removing `/Alternates` is
    // mechanical, or states the alternate the window drew in the base's place, and where paper
    // drew another image it is `printed-rendition` (`doc/adr/4187`). An `/OPI` that goes with it is
    // `postscript-for-print` (ADR 9858).
    (
        "graphics/no-image-alternates-or-opi",
        Conditional::PerDocument(
            Losses::one(Loss::PrintedRendition).with(Loss::PostscriptForPrint),
        ),
    ),
];

/// This family's rows of [`super::SHAPES`].
pub(super) const SHAPES: &[(&str, &[Shape])] = &[
    // ISO 19005-2 section 6.2.10, ISO 19005-4 section 6.2.9. §11.6.3 has a reader take the
    // first mode of an array that it recognises, or `Normal` if it recognises none — so an array
    // reduces to a name every reader already used, and loses nothing. A bare name the standard
    // does not define states a compositing function nothing defines; this reader draws it as
    // `Normal`, and writing that down is the loss `content-as-drawn` (`doc/adr/3643`).
    (
        "graphics/graphics-state-blend-modes-are-defined",
        &[
            Shape {
                name: "array",
                answered: true,
            },
            Shape {
                name: "name",
                answered: true,
            },
        ],
    ),
    (
        "graphics/annotation-blend-modes-are-defined",
        &[
            Shape {
                name: "array",
                answered: true,
            },
            Shape {
                name: "name",
                answered: true,
            },
        ],
    ),
    // ISO 19005-2 section 6.2.2, ISO 19005-4 section 6.2.2.
    (
        "graphics/content-streams-have-an-explicit-resources-dictionary",
        &[
            Shape {
                name: "page",
                answered: true,
            },
            Shape {
                name: "form-xobject",
                answered: true,
            },
        ],
    ),
    // ISO 19005-2 section 6.2.2, ISO 19005-4 section 6.2.2. The two halves fail for different
    // reasons: §7.8.2's `BX`/`EX` pair brackets "a compatibility section, a portion of a content
    // stream within which unrecognised operators shall be ignored without error", so an operator
    // inside one is already ignored by every reader; outside one, §7.8.2 has an error occur.
    (
        "graphics/only-operators-the-base-standard-defines",
        &[
            Shape {
                name: "compatibility-section",
                answered: false,
            },
            Shape {
                name: "plain",
                answered: false,
            },
        ],
    ),
    // ISO 19005-2 section 6.2.8.3, ISO 19005-4 section 6.2.7.3. §7.4.9 has a stated `/ColorSpace`
    // decide what a JPEG 2000 image's samples mean, so a Flate copy in that space keeps them;
    // where the dictionary states none, the data's specification is what they mean and a copy
    // would need a space this converter chose (ADR 1400).
    (
        "graphics/jpeg2000-uses-the-baseline-feature-set",
        &[
            Shape {
                name: "stated-colour-space",
                answered: true,
            },
            Shape {
                name: "data-colour-space",
                answered: false,
            },
        ],
    ),
    // The same subclauses' channel count, bit depth and CIEJab rows: the same transcode answers
    // the same half of each, because their subject is JPEG 2000 data too (ADR 1412).
    (
        "graphics/jpeg2000-bit-depth",
        &[
            Shape {
                name: "stated-colour-space",
                answered: true,
            },
            Shape {
                name: "data-colour-space",
                answered: false,
            },
        ],
    ),
    (
        "graphics/jpeg2000-channel-count",
        &[
            Shape {
                name: "stated-colour-space",
                answered: true,
            },
            Shape {
                name: "data-colour-space",
                answered: false,
            },
        ],
    ),
    (
        "graphics/jpeg2000-no-ciejab-colour-space",
        &[
            Shape {
                name: "stated-colour-space",
                answered: true,
            },
            Shape {
                name: "data-colour-space",
                answered: false,
            },
        ],
    ),
];

/// This family's rows of [`super::refused_by_name_rows`].
pub(super) const REFUSED_BY_NAME: &[(&str, Because)] = &[
    // ISO 19005-2 section 6.4.2, ISO 19005-4 section 6.4.2.
    // ISO 19005-2 section 6.2.8.3, ISO 19005-4 section 6.2.7.3: section 4.10's table. The two
    // rows whose field is in the JP2 wrapper are `REMEDIES`' now — a colour specification box can
    // be removed where it cannot be written — and what stays here is the three whose subject is
    // the codestream's own samples.
    (
        "graphics/jpeg2000-bit-depth",
        Because::NotBuiltYet(JPEG2000_SAMPLES_NOT_RE_ENCODED),
    ),
    (
        "graphics/jpeg2000-channel-count",
        Because::NotBuiltYet(JPEG2000_SAMPLES_NOT_RE_ENCODED),
    ),
    (
        "graphics/jpeg2000-no-ciejab-colour-space",
        Because::NotBuiltYet(JPEG2000_SAMPLES_NOT_RE_ENCODED),
    ),
    (
        "graphics/jpeg2000-uses-the-baseline-feature-set",
        Because::NotBuiltYet(JPEG2000_BASELINE_NOT_REACHED),
    ),
    // ISO 19005-2 section 6.2.4.4, ISO 19005-4 section 6.2.4.4: section 4.5's two rows.
    (
        "graphics/separations-of-one-name-agree",
        Because::NotBuiltYet(SEPARATIONS_NOT_RECONCILED),
    ),
    // ISO 19005-2 section 6.2.9.2, ISO 19005-4 section 6.2.8.2: section 2.3's one workaround.
    (
        "graphics/no-reference-xobjects",
        Because::NotBuiltYet(REFERENCE_XOBJECT_NOT_PROXIED),
    ),
];

/// What removing an output intent's profile reference asserts (`doc/adr/2083`).
const PROFILE_REFERENCE_REINTERPRETS: &str = "an output intent in this file embeds its \
     DestOutputProfile and also states a DestOutputProfileRef naming profiles outside the file, \
     which ISO 19005 forbids, so the reference is removed. ISO 32000-2 14.11.5 makes an output \
     intent's data informational, Table 401 asks nothing of a processor about the reference, and \
     the profile the intent's colours are referred to is the embedded one, which stays; this \
     reader reads no reference, so every page is drawn where it was. What goes is the producer's \
     description of where further copies of a profile could be found";

/// What writing a `/TR2 /Identity` as `Default` asserts (`doc/adr/1978` section 6).
const SECOND_IDENTITY_REINTERPRETS: &str = "a graphics state in this file states TR2 Identity, \
     which ISO 19005 forbids, and no graphics state in it states any other transfer function, so \
     the entry is written Default, ISO 32000-2 8.4.5's Table 57 name for the transfer function in \
     effect at the start of the page. Table 52 leaves that initial function device dependent; on \
     this reader's device it is the identity, so every colour is drawn where it was. On a device \
     whose own default is not the identity, the producer's reset to the identity no longer \
     happens. The report names every graphics state rewritten";

/// What giving a PDF/A output intent stating no profile its profile asserts (`doc/adr/2035`).
const DESTINATION_SUPPLIED_REINTERPRETS: &str = "a PDF/A output intent in this file \
     identifies its output condition as Custom and states no destination profile, so this reader \
     drew the page as though no intent were stated. The entry is given the profile this \
     conversion's own PDF/A output intent would name - one another entry already names, or else \
     the profile a file stating no intent is given - which is the entry this conversion writes, \
     Custom included, with the producer's own Info kept. The report names the profile written";

/// What removing `HTP` asserts (`doc/adr/2035`).
const HALFTONE_PHASE_REINTERPRETS: &str = "a graphics state in this file states HTP, a halftone \
     phase that ISO 19005-2 section 6.2.5 forbids and that neither ISO 32000-1 nor ISO 32000-2 \
     defines: PDF 1.3 removed it. ISO 32000-2 Annex I.3 makes an entry the specification does not \
     describe change nothing a processor does, so the entry is removed and no processor of the \
     base standard, press or screen, behaves otherwise";

/// What writing a profile over an unreadable destination profile asserts (`doc/adr/2007`).
const DESTINATION_REPLACED_REINTERPRETS: &str = "the destination profile this file's own output \
     intent names is not an output or a monitor profile over grey, RGB or CMYK, and this reader \
     cannot draw through it, so it drew the page as though no intent were stated - which ISO \
     32000-2 14.11.5 permits, the intent being for informational purposes only. The profile a \
     file stating no intent would be given is written at the object every entry names, so the \
     device colours are stated as this reader showed them. What changes is for a processor that \
     could read the producer's profile, and the producer's own identification of the output \
     condition is kept beside a profile it did not choose. The report names the profile written";

/// What restating a destination profile's header asserts (`doc/adr/2021`).
const DESTINATION_RESTATED_REINTERPRETS: &str = "the destination profile this file's own output \
     intent names says in its header something its own bytes contradict: an ICC edition whose \
     tags it does not carry, where every tag it does carry is written as ICC.1:1998-09 defines \
     it, or a Profile ID that is not the digest of the profile. The header is restated as what \
     the bytes are - version 2.2.0, the reserved field that edition has where later ones put the \
     identifier cleared, or the digest written - and no tag changes, so this reader draws every \
     colour through the profile exactly as before. What changes is for a processor that read the \
     producer's header as the producer wrote it";

/// What removing a halftone's `TransferFunction /Identity` asserts (`doc/adr/2007`).
const HALFTONE_IDENTITY_REINTERPRETS: &str = "a halftone in this file states TransferFunction \
     Identity where ISO 32000-2 10.6.5.6 requires none, which ISO 19005 forbids, and no graphics \
     state or halftone in it states any other transfer function, so the entry is removed. By \
     ISO 32000-2 10.5 it overrode the graphics state's transfer function with the identity, and \
     this conversion leaves no transfer function in any graphics state, so on this reader's \
     device every colour is drawn where it was. On a device whose own default is not the \
     identity, the producer's reset to the identity for that colourant no longer happens. The \
     report names every halftone rewritten";

/// Why JPEG 2000 samples are not re-encoded.
const JPEG2000_SAMPLES_NOT_RE_ENCODED: &str = "doc/pdf-a-conversion-limits.md section 4.10: the \
     bit depth and the channel count are stated in the codestream's own SIZ marker, and the \
     enumerated CIEJab colour space is what the samples mean — so meeting these means decoding \
     the image, or relabelling what its numbers are. Where the image dictionary states a \
     ColorSpace the samples are already in its domain, and `remedy = \"preserve\"` at this site \
     transcodes them to FlateDecode in that space (doc/adr/1400, doc/adr/1412) — at a cost in \
     size, and with this program's decoder's output kept as the picture, which is why it is the \
     operator's answer rather than the default. Where it states none, what the data says is what \
     the samples mean, and a copy would need a ColorSpace this converter chose. One channel-count \
     case is cheaper and is unbuilt: a cdef box declaring the second channel as opacity leaves \
     one colour channel without a sample being touched";

/// Why JPEG 2000 data outside the JPX baseline is not brought into it without a configuration.
///
/// ADR 1383 reads each shape against ITU-T T.801 M.9.2 and ADR 1371's rule that a codec's output
/// is the image's samples. Where the dictionary states a `ColorSpace`, the data's colour
/// specifications are ones §7.4.9 has a reader ignore, and the samples are already in the
/// dictionary's domain: `preserve` gives a bare codestream the JP2 file structure, its bytes kept
/// (ADR 2695), and transcodes any other shape to `FlateDecode` (ADR 1400); a profile that answers
/// nothing, `refuse-any-loss` among them, reaches this sentence (ADR 2694). Where it states none, a
/// specification off M.9.2.4's list is what the samples mean, and any baseline space written in
/// its place relabels them.
const JPEG2000_BASELINE_NOT_REACHED: &str = "ITU-T T.801 M.9.2 defines the JPX baseline and \
     each way out of it is the samples' own. Where the image dictionary states a ColorSpace the \
     samples are already in its domain, and `remedy = \"preserve\"` at this site, which the \
     at-least-a-scan, as-shown, keep-everything, only-metadata-loss, no-data-loss and \
     state-every-loss profiles give, keeps them: a bare codestream is given the JP2 file \
     structure with its bytes kept \
     (doc/adr/2695), and any other shape is transcoded to FlateDecode in that space at a cost in \
     size, with this program's decoder's output kept as the picture (doc/adr/1400, \
     doc/adr/2694). Where the dictionary states none, a colour specification off M.9.2.4's list is \
     what the samples mean, so writing a baseline one in its place, or a ColorSpace beside a Flate \
     copy, relabels the picture";

/// What restating an `ICCBased` profile stream's `N` asserts (`doc/adr/2099`).
const COMPONENT_COUNT_REINTERPRETS: &str = "an ICCBased colour space in this file states an N \
     that is missing or is not the number of components its profile has, which ISO 32000-2 \
     8.6.5.5's Table 66 requires it to match, so N is written as the count the profile's own \
     header gives. This reader draws such a space through its profile and reads no N there, so \
     every page is drawn where it was; a processor that took the stated N over the profile no \
     longer has a stated N to take. The report counts every profile restated";

/// What naming `DeviceCMYK` for a duplicated profile asserts (`doc/adr/2098`).
const DUPLICATE_PROFILE_REINTERPRETS: &str = "an ICCBased CMYK space in this file, or the \
     alternate of a Separation or DeviceN space, carries the profile of the PDF/A output intent or \
     of the transparency blending space in force wherever it is used, which ISO 19005-4 section \
     6.2.4.2 forbids, so every ICCBased array naming that profile is written DeviceCMYK. ISO \
     19005-4 section 6.2.4.3 renders DeviceCMYK through the output intent's profile, and ISO \
     32000-2 11.7.2 composites it as the blending space's, so each colour is the same colour \
     through the same profile; and no graphics state in the file turns overprinting on, so \
     8.6.7's overprint mode, the semantics DeviceCMYK keeps, acts on no mark. What changes is that \
     the space no longer depends on whether a processor makes 8.6.5.7's implicit conversion. The \
     report counts every array rewritten";

/// What setting an `ICCBased` mark's overprint mode to 0 asserts (`doc/adr/1978`).
const OVERPRINT_MODE_REINTERPRETS: &str = "a graphics state in this file sets overprint mode 1 \
     where an ICCBased CMYK space is painted with overprinting on, which ISO 19005 forbids, and \
     none of those states governs a DeviceCMYK mark, so each one's mode is set to 0. ISO 32000-2 \
     8.6.7 applies a non-zero mode only to DeviceCMYK marks, and 8.6.5.7 extends it to an \
     ICCBased one only where a processor treats that space as its output device's own; this \
     reader draws these pages in the screen's components and applies the mode to no ICCBased \
     mark, so every mark is drawn where it was. A processor that treated the space as its press's \
     and overprinted no longer leaves the colour under the marks' zero components, which is the \
     dependence on the processor the requirement removes. The report names every graphics state \
     rewritten";

/// What writing an iccMAX profile's alternate asserts (`doc/adr/3914`).
const EDITION_ALTERNATE_REINTERPRETS: &str = "an ICCBased colour space in this file carries a \
     profile whose header claims ICC.2's iccMAX, which is none of the four ICC editions ISO \
     19005-2 section 6.2.4.2 admits, and this reader cannot draw through it, so it drew the \
     space in ISO 32000-2 8.6.5.5's Table 65 alternate - the Alternate entry, or the device \
     space of N - which that table makes the space used where the profile is not supported. \
     That alternate is written where the ICCBased array was, so every colour is stated as this \
     reader showed it. What changes is for a processor that could read the profile: its colours \
     there were managed, and now they are the alternate's. The report counts every array \
     rewritten";

/// What writing an unreadable profile's alternate asserts (`doc/adr/1990`).
const PROFILE_ALTERNATE_REINTERPRETS: &str = "an ICCBased colour space in this file carries a \
     profile short of the tags the ICC edition section 6.2.4.2 holds it to requires, and this reader \
     cannot draw through it, so it drew the space in ISO 32000-2 8.6.5.5's Table 65 alternate - \
     the Alternate entry, or the device space of N - which that table makes the space used where \
     the profile is not supported. That alternate is written where the ICCBased array was, so \
     every colour is stated as this reader showed it. What changes is for a processor that could \
     read the profile: its colours there were managed, and now they are the alternate's. The \
     report counts every array rewritten";

/// Why two `Separation` arrays of one name are not reconciled by default.
const SEPARATIONS_NOT_RECONCILED: &str = "two Separation arrays here name the same colourant and \
     define it differently. doc/pdf-a-conversion-limits.md section 4.5: making them agree means \
     choosing one definition and rewriting the others, and the two may genuinely render \
     differently, so nothing in the file says which one its producer meant. A configuration that \
     answers this site with remedy = \"supply\" and winner = \"first\" or \"most-used\" names \
     which of the file's own definitions the archive means, and every other array naming the \
     colourant is restated to it; a document assembled from several producers routinely lands \
     here";

/// Why a reference `XObject`'s `/Ref` is not dropped in favour of its proxy.
const REFERENCE_XOBJECT_NOT_PROXIED: &str = "doc/pdf-a-conversion-limits.md section 2.3's one \
     case with a real workaround: §8.10.4 makes a reference XObject's containing form serve as a \
     proxy — what a processor draws when the referenced content is not available, and what one \
     that does not implement Ref draws unconditionally. An archived file is exactly the case \
     where the target will not be available, so dropping the Ref entry and keeping the proxy \
     writes down what the file was going to show. It is asked for rather than made by default, \
     because a reader that could have reached the imported content now sees the placeholder \
     instead: a configuration answering this site with remedy = \"preserve\", as the \
     keep-everything, no-data-loss, state-every-loss, as-shown and at-least-a-scan profiles do, \
     drops the Ref entry and keeps the proxy, and the report names every file and page that was \
     named (doc/adr/1285, doc/adr/8903)";

/// ISO 19005 section 6.2.4.3's `DeviceRGB` sentence: the `/DefaultRGB` where the preparation could
/// build one, which it does only where the profile in hand cannot answer the clause and something
/// is drawn in `DeviceRGB`, and the intent's answer otherwise (`doc/adr/2114`).
pub(super) fn rgb_answer(
    family: Option<DeviceFamily>,
    authorised: Authorisations,
    prepared: &Prepared,
) -> Decision {
    match (&prepared.default_rgb, &prepared.supplied_cmyk) {
        (Ok(_), _) => Decision::Stated {
            rewrite: Rewrite::DefaultRgb,
            reinterprets: super::super::default_rgb::REINTERPRETS,
        },
        // A row whose family is the document's, where what it draws in is `DeviceCMYK` beside a
        // profile of another family and the operator supplied the press (`doc/adr/2130`).
        (Err(_), Ok(supplied))
            if family.is_none()
                && supplied.press == super::super::supplied_cmyk::Press::Supplied =>
        {
            Decision::Stated {
                rewrite: Rewrite::SuppliedDefaultCmyk,
                reinterprets: super::super::supplied_cmyk::REINTERPRETS,
            }
        }
        // The same, where something stood in for a supply: the press is the part 4 `DeviceCMYK`
        // row's, a statement or a named loss as that row's own decision is, and the preparation
        // built it only where the document draws in `DeviceCMYK` (`doc/adr/2795`, `doc/adr/4065`). Without either the row takes the intent's answer and the
        // output's own verdict settles it: a sentence about `DeviceCMYK` would be wrong for a row
        // an RGB alternate failed.
        (Err(_), Ok(_)) if family.is_none() => cmyk_answer_under_part_four(prepared, authorised),
        _ => answer_of(
            Answer::Stated(family, Rewrite::OutputIntent, OUTPUT_INTENT_REINTERPRETS),
            authorised,
            prepared,
        ),
    }
}

/// ISO 19005-2 section 6.2.4.3's `DeviceCMYK` sentence, whose licences `Prepared` has already
/// chosen between: a CMYK destination profile answers it outright; where the profile in hand is of
/// another family, the press profile the operator supplied is the default (`doc/adr/2130`), and
/// without one the press part 4 stands in for a supply, decided as part 4 decides it — the inks
/// this reader drew the source through as a statement, the shipped or configured press as the loss
/// `press-assumed` (`doc/adr/2747`, `doc/adr/4065`). One `/DefaultCMYK` then answers the marks and
/// any group blending in `DeviceCMYK` together (`doc/adr/2795`).
///
/// The `DeviceN` default NOTE 2 leaves answers only where that `ICCBased` one could not be
/// written, and draws every mark through §10.4.2.5's formula, so it is the loss `cmyk-by-formula`
/// and not a statement (`doc/adr/4065`), and `overprint-mode` beside it where a mark it answers is
/// painted under mode 1 (ADR 6798).
pub(super) fn cmyk_answer_under_part_two(
    prepared: &Prepared,
    authorised: Authorisations,
) -> Decision {
    match (&prepared.intent, &prepared.default_cmyk) {
        (Ok(intent), _) if intent.family == DeviceFamily::Cmyk => Decision::Stated {
            rewrite: Rewrite::OutputIntent,
            reinterprets: output_intent_sentence(intent, OUTPUT_INTENT_REINTERPRETS),
        },
        // A supplied press and a stand-in alike, with the overprint mode the default costs
        // (`doc/adr/2749`).
        _ if prepared.supplied_cmyk.is_ok() => cmyk_answer_under_part_four(prepared, authorised),
        // The `DeviceN` default, where no `ICCBased` one could be written: §8.6.5.6 has it "shall
        // be used", so every mark draws through §10.4.2.5's formula and not through the inks the
        // source was drawn with, which is the loss `cmyk-by-formula` (`doc/adr/4065`).
        // Where a mark is painted under overprint mode 1 the `DeviceN` space is what it is painted
        // in, which §8.6.7 does not apply the mode to, so the decision names that loss as well:
        // one decision is authorised whole or not at all (ADR 6798).
        (_, Ok(default)) => losing(
            if default.modes_lost {
                Losses::one(Loss::CmykByFormula).with(Loss::OverprintMode)
            } else {
                Losses::one(Loss::CmykByFormula)
            },
            Rewrite::DefaultCmyk,
            authorised,
        ),
        (_, Err(because)) => Decision::Refused(because.clone()),
    }
}

/// The losses of the default with the photographs of the pages a mark is blended in four
/// components on beside them (`doc/adr/3358`), where the default was prepared leaving any.
///
/// The default answers the marks on every other page only because those pages are photographed,
/// so a photograph that was not taken refuses the row with the reason it was not.
fn photographs_beside(
    supplied: &super::super::supplied_cmyk::SuppliedCmyk,
    prepared: &Prepared,
    losses: Losses,
) -> Result<Losses, Because> {
    if supplied.photographed.is_empty() {
        return Ok(losses);
    }
    let substitutes = prepared.substitutes.as_ref().map_err(Clone::clone)?;
    if !super::super::fenced::BLENDED
        .iter()
        .any(|row| substitutes.fenced.contains(row))
    {
        return Err(Because::NotBuiltYet(BLENDED_NOT_PHOTOGRAPHED));
    }
    Ok(losses.and(substitutes.losses_of_pictures(&super::super::fenced::BLENDED)))
}

/// Why a default written beside photographs that were not taken is refused.
const BLENDED_NOT_PHOTOGRAPHED: &str = "this file paints in DeviceCMYK with overprinting on and \
     overprint mode 1 inside a page or group blending in four components, where this reader \
     composites by the mode, so the default that makes those marks ICCBased is written only beside \
     a photograph of each such page; the pages were not photographed";

/// ISO 19005-4 section 6.2.4.3's, which has no `DeviceN` half: the intent where it is a CMYK one,
/// the operator's press profile as the default otherwise, and the reason that could not be built —
/// which says what the operator can do — where neither is in hand (`doc/adr/2130`).
///
/// **The press this program ships is a loss and not a statement** (`doc/adr/2518`): where the
/// operator supplied none and the caller authorised [`Loss::PressAssumed`], the default over the
/// shipped profile is an authorised loss. Without that authorisation the default is the profile
/// of this renderer's own assumed inks, which states what the window drew and is a statement
/// (`doc/adr/2747`).
///
/// **Overprint mode 1 written 0 beside the default is [`Loss::OverprintMode`]** whichever press
/// it is (`doc/adr/2749`): the mode is the producer's instruction to a CMYK device (ISO 32000-2
/// §8.6.7), so the decision carries that loss beside the press's own, the inks' restatement
/// becoming a decision that loses it.
pub(super) fn cmyk_answer_under_part_four(
    prepared: &Prepared,
    authorised: Authorisations,
) -> Decision {
    match (&prepared.intent, &prepared.supplied_cmyk) {
        (Ok(intent), _) if intent.family == DeviceFamily::Cmyk => Decision::Stated {
            rewrite: Rewrite::OutputIntent,
            reinterprets: output_intent_sentence(intent, OUTPUT_INTENT_REINTERPRETS),
        },
        (Ok(_), Ok(supplied)) if supplied.press.is_assumed() || !supplied.modes.costs_nothing() => {
            let assumed = if supplied.press.is_assumed() {
                Losses::one(Loss::PressAssumed)
            } else {
                Losses::default()
            };
            let losses = if supplied.modes.costs_nothing() {
                assumed
            } else {
                assumed.with(Loss::OverprintMode)
            };
            match photographs_beside(supplied, prepared, losses) {
                Ok(losses) => losing(losses, Rewrite::SuppliedDefaultCmyk, authorised),
                Err(because) => Decision::Refused(because),
            }
        }
        (Ok(_), Ok(supplied)) if !supplied.photographed.is_empty() => {
            match photographs_beside(supplied, prepared, Losses::default()) {
                Ok(losses) => losing(losses, Rewrite::SuppliedDefaultCmyk, authorised),
                Err(because) => Decision::Refused(because),
            }
        }
        (Ok(_), Ok(supplied)) => Decision::Stated {
            rewrite: Rewrite::SuppliedDefaultCmyk,
            reinterprets: match supplied.press {
                super::super::supplied_cmyk::Press::Inks => {
                    super::super::supplied_cmyk::INKS_REINTERPRETS
                }
                _ => super::super::supplied_cmyk::REINTERPRETS,
            },
        },
        // Every graphics state the default needs at mode 0 can be written so, and only the loss
        // `overprint-mode` stands in the way: the row is that loss unauthorised, beside the
        // press's own, so the report names the flag that writes the file (`doc/adr/6774`).
        (Ok(_), Err(_)) if prepared.cmyk_modes_unauthorised.is_some() => {
            let assumed = prepared
                .cmyk_modes_unauthorised
                .is_some_and(super::super::supplied_cmyk::Press::is_assumed);
            let losses = Losses::one(Loss::OverprintMode);
            losing(
                if assumed {
                    losses.with(Loss::PressAssumed)
                } else {
                    losses
                },
                Rewrite::SuppliedDefaultCmyk,
                authorised,
            )
        }
        (Err(because), _) | (Ok(_), Err(because)) => Decision::Refused(because.clone()),
    }
}
