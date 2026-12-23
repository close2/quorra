//! A `/DefaultCMYK` naming the press profile the operator supplied, where the file's own output
//! intent is of another family (`doc/adr/2130`).
//!
//! # The licence
//!
//! ISO 19005-2 section 6.2.4.3 and ISO 19005-4 section 6.2.4.3 admit `DeviceCMYK` through a
//! PDF/A output intent holding a CMYK destination profile, or through a device-independent
//! `DefaultCMYK` set where the space is used; part 2 alone adds the `DeviceN`-based default its
//! NOTE 2 makes device independent. Section 6.2.3 of each lets a file state one destination
//! profile, so a file whose own intent is an RGB profile cannot license its `DeviceCMYK` through
//! the intent at all, and §11.6.6's Table 145 excludes a `DeviceN` space as a group's colour space
//! — so for a group blending in `DeviceCMYK` at part 2, and for every `DeviceCMYK` use at part 4,
//! the licence left is an `ICCBased` CMYK default.
//!
//! # Why the profile is the operator's
//!
//! An ICC CMYK profile states a press, and nothing in the file says which press its `DeviceCMYK`
//! was separated for; ISO 32000-2 §8.6.4.1 gives the device spaces no colorimetric meaning. This
//! reader drew those colours through its assumed inks (`pdf_colour::assumed_press`), which no ICC
//! profile states, so writing the shipped press profile would be a statement this reader's own
//! page contradicts (ADR 2114 section 4). The operator who supplies `--output-intent-profile`
//! with a CMYK profile has made the statement instead: that profile is the press the document
//! was made for. Where the file names no output intent the same profile becomes the intent; where
//! the file's own intent is of another family it becomes this default, and nothing else in the
//! file changes. So the decision is `Decision::Stated` and carries [`REINTERPRETS`], the report
//! names the profile as the operator's, and the file's own `xmpMM:History` records it.
//!
//! # And where the operator names none
//!
//! Under a profile that authorises [`Loss::PressAssumed`](super::decision::Loss::PressAssumed) —
//! an operator's own, for no shipped one does (`doc/adr/9846`) — a part 4 file with `DeviceCMYK` beside an RGB intent takes the CMYK
//! profile this program ships as the press instead of being refused. The profile is still a
//! statement the file's own bytes do not make, so it is a named loss rather than a
//! `Decision::Stated`, reported with the profile's own description and recorded in the file's
//! `xmpMM:History`. Part 2 is offered it only for a transparency group blending in `DeviceCMYK`:
//! its other licence, the `DeviceN` default, states no press at all (`doc/adr/2518`), and ISO
//! 32000-2 §11.6.6's Table 145 forbids that default as a group's colour space (`doc/adr/2795`).
//!
//! # And where nobody accepts an assumed press
//!
//! Every other profile at part 4, each shipped one among them, and a run with none takes the profile of this renderer's own assumed inks (`doc/adr/2700`) as the default.
//! With no CMYK intent this reader draws an uncharacterised `DeviceCMYK` value through those inks,
//! and the profile's `A2B` is that drawing sampled, so the default states what the window already
//! showed rather than a press the file never named: a `Decision::Stated` carrying
//! [`INKS_REINTERPRETS`], as the same profile is when it is the file's CMYK intent
//! (`doc/adr/2701`). It revisits `doc/adr/2114` section 4, whose refusal rested on no ICC profile
//! stating those inks (`doc/adr/2747`).
//!
//! # Where it goes
//!
//! Wherever the other two defaults go: every resource dictionary explicitly associated with a
//! content stream, through `super::rewrite`'s `DefaultSites`, and never over an entry the
//! producer wrote.

use std::collections::BTreeSet;

use super::prepare::{DestinationProfile, ProfileSource};
use pdf_archive::survey::{DeviceFamily, ProcessCmykOverprint, SpaceKind, Survey};
use pdf_model::icc::Identification;
use pdf_syntax::Document;
use pdf_syntax::object::{Name, Object, ObjectId};

use super::decision::Because;
use super::prepare::{Intent, Spare};

/// What a `/DefaultCMYK` is prepared to answer: every `DeviceCMYK` use, at either part
/// (`doc/adr/4065`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Reach {
    /// Whether the caller authorised [`Loss::OverprintMode`](super::decision::Loss::OverprintMode),
    /// so that a mark's overprint mode 1 may be written 0 beside the default.
    pub(super) zero_modes: bool,
    /// Whether the pages a mark is blended in four components on are photographed
    /// (`super::overprint::blended_pages`, `doc/adr/3358`), so that the default answers the
    /// marks on every other page. Part 2's level B and part 4 photograph them, wherever the
    /// profile grants the photograph (A694 item 1, ADR 6821).
    pub(super) photographed: bool,
}

/// Whose statement of the press a `/DefaultCMYK` is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Press {
    /// The profile the operator supplied with `--output-intent-profile`.
    Supplied,
    /// The CMYK profile this program ships, taken where the operator named none and the caller
    /// authorised [`Loss::PressAssumed`](super::decision::Loss::PressAssumed).
    Assumed,
    /// The press the operator's configuration names once, taken where [`Self::Assumed`] would be
    /// and costing the same loss: nothing in this file names its press, and this renderer drew
    /// its colours through its own inks, so they move whoever chose the press (`doc/adr/2705`).
    Configured,
    /// The profile of this renderer's own assumed inks (`doc/adr/2700`), taken at part 4 where
    /// nothing was supplied and the caller did not authorise
    /// [`Loss::PressAssumed`](super::decision::Loss::PressAssumed): it states the colours this
    /// reader drew, so it is a statement and no loss (`doc/adr/2747`).
    Inks,
}

impl Press {
    /// Whether the press is assumed for this file rather than stated for it, which is
    /// [`Loss::PressAssumed`](super::decision::Loss::PressAssumed)'s condition.
    pub(super) const fn is_assumed(self) -> bool {
        matches!(self, Self::Assumed | Self::Configured)
    }
}

/// The `/DefaultCMYK` a conversion is in a position to write over the operator's profile.
#[derive(Debug)]
pub(super) struct SuppliedCmyk {
    /// Whose press it states.
    pub(super) press: Press,
    /// The colour space array, in the *source's* numbering.
    pub(super) space: ObjectId,
    /// The two objects this conversion adds for it: the profile stream and the array naming it.
    pub(super) written: [(ObjectId, Object); 2],
    /// The graphics states whose overprint mode 1 is written 0 beside the default, because the
    /// `DeviceCMYK` marks they govern become `ICCBased` ones under it: empty unless the caller
    /// authorised [`Loss::OverprintMode`](super::decision::Loss::OverprintMode) (`doc/adr/2749`).
    pub(super) modes: super::overprint::OverprintModes,
    /// The pages (zero-based) photographed rather than given the default, because a mark on each
    /// is blended in four components under a non-zero mode (`doc/adr/3358`); empty where none is.
    pub(super) photographed: BTreeSet<usize>,
}

/// What writing the `/DefaultCMYK` asserts, which `doc/adr/0927` makes travel with the decision.
pub(super) const REINTERPRETS: &str = "every DeviceCMYK value in this file, and every \
     transparency group blending in DeviceCMYK, is now read through the CMYK profile you \
     supplied with --output-intent-profile, because this file's own destination profile is of \
     another colour family and ISO 19005 section 6.2.4.3's other licence for DeviceCMYK is a \
     device independent DefaultCMYK. That profile is your statement of the press this document \
     was made for: this renderer drew those colours through its own assumed inks, which no ICC \
     profile states, so they now look as that press prints them, on this reader and every other";

/// The `parameters` field of the action this conversion records in `xmpMM:History` when it
/// writes this default, saying whose statement the profile is.
///
/// The action is [`super::prepare::DEFAULT_CMYK_ACTION`]'s, for its reason: ISO 19005-2 section
/// 6.6.6 asks a recorded action for what was done, with what, and when.
pub(super) const PARAMETERS: &str = "an ICCBased DefaultCMYK was added naming the CMYK profile \
     the operator of this conversion supplied as the press this file's DeviceCMYK was made for; \
     the file's own output intent is of another colour family and was left as it was";

/// The `parameters` field of the action recorded when the press is the one this program ships,
/// naming it by the description its own `desc` tag states.
pub(super) const ASSUMED_PARAMETERS: &str = "an ICCBased DefaultCMYK was added over \
     GRACoL2006_Coated1v2.icc, the CMYK profile this program ships, as an assumed press (the loss \
     press-assumed): nothing in the file names the press its DeviceCMYK colours were made for \
     and no operator supplied one, so these colours are now read as that profile prints them, \
     which may not be the press the producer used; the file's own output intent is of another \
     colour family and was left as it was";

/// [`ASSUMED_PARAMETERS`] where the press is the one the operator's configuration names: the same
/// loss, and the press named as theirs (`doc/adr/2705`).
pub(super) const CONFIGURED_PARAMETERS: &str = "an ICCBased DefaultCMYK was added over the CMYK \
     press the operator of this conversion names in their configuration, as an assumed press (the \
     loss press-assumed): nothing in the file names the press its DeviceCMYK colours were made \
     for, so these colours are now read as the operator's press prints them, which may not be the \
     press the producer used; the file's own output intent is of another colour family and was \
     left as it was";

/// What writing the default over the assumed inks asserts (`doc/adr/2747`).
pub(super) const INKS_REINTERPRETS: &str = "every DeviceCMYK value in this file, and every \
     transparency group blending in DeviceCMYK, is now read through an ICC profile of the \
     process inks this renderer assumes for colour no profile characterises, because this \
     file's own destination profile is of another colour family and ISO 19005 section 6.2.4.3's \
     other licence for DeviceCMYK is a device independent DefaultCMYK. This renderer already \
     drew those colours through those inks, so they look as they did here; the profile \
     characterises this renderer and not a physical press, and another reader that follows it \
     shows them as this one does";

/// The `parameters` field of the action recorded when the default is the assumed inks' profile.
pub(super) const INKS_PARAMETERS: &str = "an ICCBased DefaultCMYK was added over the profile of \
     the process inks this renderer assumes for DeviceCMYK colour no profile characterises, the \
     inks it drew this file's DeviceCMYK colours through; the profile characterises this \
     renderer and not a physical press, and the file's own output intent is of another colour \
     family and was left as it was";

/// Why the default over the assumed inks is not written where the packet will not carry its
/// recorded action.
pub(super) const INKS_NO_PLACE_TO_RECORD: &str = "the DefaultCMYK over the profile of this \
     renderer's assumed inks is written only where this file's own xmpMM:History records it - \
     this document's XMP packet will not take that entry, so the default is not written either";

/// Why the default over the operator's configured press is not written where the packet will not
/// carry its recorded action.
pub(super) const CONFIGURED_NO_PLACE_TO_RECORD: &str = "the DefaultCMYK over the press your \
     configuration names is written only where this file's own xmpMM:History records that the \
     press was assumed - this document's XMP packet will not take that entry, so the default is \
     not written either";

/// Why the default over the shipped press is not written where the packet will not carry its
/// recorded action: the loss is named in the file or it is not taken.
pub(super) const ASSUMED_NO_PLACE_TO_RECORD: &str = "the DefaultCMYK over the CMYK profile this \
     program ships is written only where this file's own xmpMM:History records that the press \
     was assumed - this document's XMP packet will not take that entry, so the default is not \
     written either";

/// The assumed press as the report states it: the shipped one, or the operator's configured one.
pub(super) fn assumed_profile(plan: &super::ArchivePlan) -> Option<DestinationProfile> {
    let (source, bytes) = plan
        .press
        .as_deref()
        .map_or((ProfileSource::Shipped, super::prepare::CMYK), |press| {
            (ProfileSource::Configured, press)
        });
    let stated = Identification::read(bytes)?;
    Some(DestinationProfile {
        source,
        space: stated.space_name(),
        describes: stated.description,
        copyright: stated.copyright,
    })
}

/// Why the default is not written where the packet will not carry its recorded action.
///
/// RFC 0007 section 5b.1's condition on a `supply`: the operator's statement is recorded as
/// theirs in the report and in the file's own provenance, and a file that cannot carry the second
/// does not get the statement.
pub(super) const NO_PLACE_TO_RECORD: &str = "the DefaultCMYK over the profile you supplied is \
     your statement about this file's colours, and it is written only where this file's own \
     xmpMM:History records it as yours — this document's XMP packet will not take that entry, so \
     the default is not written either";

/// Why no default is written where the profile in hand is a CMYK one.
const BY_THE_INTENT: &str = "the destination profile in hand is a CMYK one, which licenses \
     DeviceCMYK itself, so no DefaultCMYK is written";

/// Why a supplied profile of another family does not answer the clause.
const SUPPLIED_NOT_CMYK: &str = "this file draws in DeviceCMYK, or blends a transparency group in \
     it, beside a destination profile of another colour family, and the profile supplied with \
     --output-intent-profile is not a CMYK one either. ISO 32000-2 \u{a7}8.6.5.6 requires a \
     DefaultCMYK to have four components, so only a CMYK press profile answers it";

/// Why no `DefaultCMYK` is written for a file whose `DeviceCMYK` marks overprint under a mode 1
/// no rewrite of this conversion sets to 0, or whose content walk a bound stopped before it could
/// say that none do.
///
/// A `DefaultCMYK` over an ICC profile makes every `DeviceCMYK` colour an `ICCBased` CMYK one
/// (ISO 32000-2 §8.6.5.6), and ISO 19005-2 and ISO 19005-4 section 6.2.4.2 forbid overprint mode 1
/// for an `ICCBased` CMYK mark with overprinting on. Writing the default would leave the file
/// failing that clause, for the operator's press as for the assumed one, so neither is written
/// and the refusal is this one rather than the output's own verdict (`doc/adr/2518`,
/// `doc/adr/2541`). Where every state can be reached, the states are written 0 instead if the
/// caller authorised the loss (`doc/adr/2749`), and [`OVERPRINT_MODE_NOT_AUTHORISED`] is the
/// refusal if not; this one is for the states no rewrite reaches (`doc/adr/6741`).
const OVERPRINT_MODE_ONE: &str = "this file paints in DeviceCMYK with overprinting on and overprint \
     mode 1, or its content could not be read to the end to say that it does not, and a \
     DefaultCMYK over an ICC profile makes those marks ICCBased CMYK marks, for which ISO 19005 \
     section 6.2.4.2 forbids overprint mode 1. No DefaultCMYK is written for it, whatever press \
     is named: the mode is set by a graphics state this conversion does not set to 0. No \
     ICCBased CMYK mark of the file's own asks for it, and setting it to 0 beside the default is \
     not possible - the content was not read to the end, the state is written inside a resource \
     dictionary, or the mark is blended in four components, where this reader's window would \
     move (doc/adr/2749). A file left with the mode would not conform";

/// Why no `DefaultCMYK` is written where every graphics state setting mode 1 for a `DeviceCMYK`
/// mark could be written 0 beside it, but the caller did not authorise the loss that costs.
///
/// ISO 32000-2 §8.6.7 applies the mode to `DeviceCMYK` marks: under mode 0 a mark's zero
/// components paint out the inks beneath it on a press, so the rewrite is the loss
/// `overprint-mode` (`doc/adr/1978`) even though this reader's window draws the same. The
/// refusal names that loss and the flag that accepts it, apart from [`OVERPRINT_MODE_ONE`]'s
/// states no rewrite reaches, so that a report says which of the two stops the file
/// (`doc/adr/6741`).
const OVERPRINT_MODE_NOT_AUTHORISED: &str = "this file paints in DeviceCMYK with overprinting on \
     and overprint mode 1, and a DefaultCMYK over an ICC profile makes those marks ICCBased CMYK \
     marks, for which ISO 19005 section 6.2.4.2 forbids overprint mode 1. Every graphics state \
     that sets the mode for them could be written 0 beside the default, and this reader's window \
     would draw the same, but a press would not: under mode 0 a mark's zero components paint out \
     the inks beneath it (ISO 32000-2 8.6.7), the loss overprint-mode, which nobody authorised. \
     No DefaultCMYK is written for it, whatever press is named (doc/adr/2749); --authorise \
     overprint-mode allows it";

/// Why no default is written for a document whose content selects no `DeviceCMYK`.
const NOTHING_IN_CMYK: &str = "nothing this document draws selects DeviceCMYK, so a DefaultCMYK \
     would answer nothing; what failed is another family's, which the output intent answers or \
     the output's own verdict refuses";

/// Why the objects could not be numbered.
const NO_SPARE_OBJECT: &str = "no unused object number was found for the DefaultCMYK's profile \
     stream and colour space array";

/// Whether the content this survey walked selects `DeviceCMYK` with no `DefaultCMYK` in force,
/// as a colour or as a transparency group's `CS`.
///
/// The stricter of `pdf_archive::survey::DefaultSpace`'s two readings, as
/// [`super::default_rgb::draws_in_rgb`] reads it for the same reason.
pub(super) fn draws_in_cmyk(survey: &Survey) -> bool {
    survey
        .device_colours()
        .iter()
        .any(|colour| colour.family == DeviceFamily::Cmyk && colour.default.explicit.is_none())
        || survey.group_spaces().iter().any(|group| {
            group.kind == SpaceKind::Device(DeviceFamily::Cmyk) && group.default.explicit.is_none()
        })
}

/// Whether a `DeviceCMYK` mark painted under a non-zero overprint mode leaves that mode only
/// through the graphics state the file's own `ICCBased` CMYK marks already ask
/// `overprint::zeroing` to set to 0.
///
/// That function zeroes every state in [`Survey::icc_overprint_mode_sources`] and refuses inside
/// a group blending in four components, so a mark governed by one of those states and blended
/// in three is one a written default leaves under mode 0; any other keeps mode 1 once the
/// default makes it an `ICCBased` mark.
pub(super) fn zeroed_with_the_icc_marks(survey: &Survey, mark: &ProcessCmykOverprint) -> bool {
    !mark.in_four_components
        && mark
            .mode_set_by
            .is_some_and(|id| survey.icc_overprint_mode_sources().contains(&Some(id)))
}

/// Why no `/DefaultCMYK` was prepared.
#[derive(Debug)]
pub(super) struct NotPrepared {
    /// The refusal the report gives where nothing decides the row otherwise.
    pub(super) because: Because,
    /// Whose press the default would have stated, where the loss `overprint-mode` alone stood in
    /// the way: every graphics state setting mode 1 for a `DeviceCMYK` mark can be written 0
    /// beside the default, and no page has to be photographed. The row is then that loss
    /// unauthorised rather than a refusal, so the report names the flag that writes the file
    /// (`doc/adr/6774`).
    pub(super) unauthorised: Option<Press>,
}

impl From<Because> for NotPrepared {
    fn from(because: Because) -> Self {
        Self {
            because,
            unauthorised: None,
        }
    }
}

/// Prepares the `/DefaultCMYK`: the operator's profile as a stream, and the `ICCBased` array.
///
/// `assumed` is what stands in for a supply, and whose statement it is: the operator's configured
/// press or the profile this program ships where the caller authorised
/// [`Loss::PressAssumed`](super::decision::Loss::PressAssumed), and the assumed inks' profile
/// otherwise. It is read only when the operator supplied none: a supply outranks it, including one
/// that is not a CMYK profile.
///
/// `reach` says what the default may cost: it answers every `DeviceCMYK` use, and with
/// `zero_modes` a `DeviceCMYK` mark overprinting under mode 1 has its graphics state's mode
/// written 0 beside the default rather than keeping the default from being written
/// (`doc/adr/2749`). At part 2 too: the `DeviceN` default that would otherwise answer the marks
/// draws them through §10.4.2.5's formula and not through the inks the source was drawn with, so
/// it is the fallback and a named loss, not the free answer (`doc/adr/4065`).
pub(super) fn prepare(
    document: &Document,
    intent: &Intent,
    supplied: Option<&[u8]>,
    assumed: (Press, &[u8]),
    survey: Option<&Survey>,
    reach: Reach,
    spare: &mut Spare,
) -> Result<SuppliedCmyk, NotPrepared> {
    if intent.family == DeviceFamily::Cmyk {
        return Err(Because::NotBuiltYet(BY_THE_INTENT).into());
    }
    // The profile before the survey's pages are read: a supply outranks the stand-in, and one that
    // is not a CMYK profile refuses the default whatever the pages draw.
    let (press, profile) = supplied.map_or(assumed, |profile| (Press::Supplied, profile));
    let cmyk = Identification::read(profile).is_some_and(|stated| stated.space == *b"CMYK");
    if !cmyk {
        return Err(Because::NotBuiltYet(SUPPLIED_NOT_CMYK).into());
    }
    let Reach {
        zero_modes,
        photographed,
    } = reach;
    let photographed = match (photographed, survey) {
        (true, Some(survey)) => super::overprint::blended_pages(survey),
        _ => BTreeSet::new(),
    };
    if !survey.is_some_and(draws_in_cmyk) {
        return Err(Because::NotBuiltYet(NOTHING_IN_CMYK).into());
    }
    // A `DefaultCMYK` turns every `DeviceCMYK` mark under the mode into an `ICCBased` one, which
    // section 6.2.4.2 forbids the mode for. The default is written where each such mark's mode is
    // set by a graphics state `overprint::zeroing` sets to 0 for the file's own `ICCBased` marks,
    // or, where the caller authorised the loss `overprint-mode`, by one `overprint::under_a_default`
    // sets to 0 beside it; never past a walk a bound stopped before it could say there is no
    // other (`doc/adr/2518`, `doc/adr/2541`, `doc/adr/2749`).
    let modes = match survey {
        Some(s) if s.stopped_short() => return Err(Because::NotBuiltYet(OVERPRINT_MODE_ONE).into()),
        Some(s)
            if !s.process_cmyk_overprints().iter().all(|mark| {
                photographed.contains(&mark.page) || zeroed_with_the_icc_marks(s, mark)
            }) =>
        {
            // Whether the states can be reached is asked before whether the loss is authorised,
            // so that the refusal says which of the two stands in the way (`doc/adr/6741`).
            match super::overprint::under_a_default(document, s, &photographed) {
                Some(modes) if zero_modes => modes,
                // Only the loss stands in the way, and the row is decided as that loss; a page
                // to photograph keeps the refusal, since its losses are known only once it is
                // photographed (`doc/adr/6774`).
                Some(_) if photographed.is_empty() => {
                    return Err(NotPrepared {
                        because: Because::NotBuiltYet(OVERPRINT_MODE_NOT_AUTHORISED),
                        unauthorised: Some(press),
                    });
                }
                Some(_) => return Err(Because::NotBuiltYet(OVERPRINT_MODE_NOT_AUTHORISED).into()),
                None => return Err(Because::NotBuiltYet(OVERPRINT_MODE_ONE).into()),
            }
        }
        _ => super::overprint::OverprintModes::default(),
    };
    let missing = Because::NotBuiltYet(NO_SPARE_OBJECT);
    let stream = spare.take(document).ok_or(missing.clone())?;
    let at = spare.take(document).ok_or(missing)?;
    let icc_based = Object::Array(
        vec![
            Object::Name(Name::new(&b"ICCBased"[..])),
            Object::Reference(stream),
        ]
        .into(),
    );
    Ok(SuppliedCmyk {
        press,
        space: at,
        written: [
            (
                stream,
                super::prepare::profile_stream(profile, DeviceFamily::Cmyk),
            ),
            (at, icc_based),
        ],
        modes,
        photographed,
    })
}
