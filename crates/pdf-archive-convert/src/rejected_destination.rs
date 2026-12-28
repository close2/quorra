//! A destination profile this reader draws through and ISO 19005 does not admit: moved into the
//! default colour space its colours are drawn by, or replaced (`doc/questions/A2659`, ADR 9816).
//!
//! ISO 19005-2 and ISO 19005-4 section 6.2.3 admit an output or a monitor profile over grey, RGB
//! or CMYK as an output intent's `DestOutputProfile`. This reader draws the page's device colour
//! through any intent profile it can parse, a scanner's included, so a replacement written alone
//! would move every colour drawn through it. Two answers, the first wherever it can be made:
//!
//! - **The producer's profile becomes the page's default colour space.** ISO 32000-2 §8.6.5.6 has
//!   `DefaultGray`, `DefaultRGB` or `DefaultCMYK` stand in for the device space wherever a page
//!   draws one, and §8.6.5.5's Table 67 admits four device classes in an `ICCBased` space, an input
//!   device's among them. So the profile goes there, the intent takes the profile this conversion
//!   supplies, and each colour is drawn through the profile that drew it before.
//! - **The profile is replaced alone**, where it is of a class no `ICCBased` space may name, is
//!   short of a tag its own edition requires, or describes another colour space than the intent it
//!   stands in. The device colours are then drawn through the supplied profile, which is the loss
//!   `destination-profile-replaced`, and the rejected profile is filed as an attachment at the two
//!   targets that hold a file unchanged.
//!
//! **A profile this reader could not read is replaced the same way** (ADRs 10479, 10527). The page
//! was drawn as though the file stated no intent, `DeviceRGB` and `DeviceGray` as sRGB and
//! `DeviceCMYK` through the inks this program assumes. The profiles this program writes in its
//! place state those colours, and what they can move is what the next paragraph names; a profile
//! the operator supplied states its own, so the colours of its family move.
//!
//! **What the default colour space cannot reach is that loss too.** Under a four-component intent
//! this reader draws `DeviceGray` as the press's black ink (ISO 19005-2 section 6.2.4.3), and a
//! transparent page may take its blending space from it; neither goes through `DefaultCMYK`. A file
//! that does either under such a profile keeps its `DeviceCMYK` colours and moves the others.
//!
//! **A `DefaultCMYK` makes a `DeviceCMYK` mark an `ICCBased` one**, and either part's section
//! 6.2.4.2 then forbids overprint mode 1 where the mark is painted with overprinting on. The
//! graphics states that set the mode have it written 0 beside the default, at the loss
//! `overprint-mode`, as beside every `DefaultCMYK` this converter writes (`doc/adr/2749`). Where
//! the mode cannot be reached, or the window composites by it, the profile is replaced alone.

use std::collections::BTreeSet;
use std::sync::Arc;

use pdf_archive::survey::{DeviceFamily, SpaceKind, Survey};
use pdf_archive::{Flavour, Target};
use pdf_model::icc::{Identification, Profile};
use pdf_syntax::Document;
use pdf_syntax::object::{Name, Object, ObjectId};

use super::decision::{Authorisations, Because, Loss, Losses};
use super::overprint::{OverprintModes, default_history, under_a_default};
use super::prepare::{Spare, profile_stream};

/// The requirement whose profile this module answers for.
pub(super) const SITE: &str = "graphics/destination-profile-class-and-colour-space";

/// The rows one replacement of a rejected profile answers, each asked for its own admission of
/// the losses when it is decided.
pub(super) const ROWS: [&str; 3] = [
    SITE,
    "graphics/destination-profile-carries-the-tags-its-class-requires",
    "graphics/destination-profile-states-a-correct-profile-id",
];

/// The device classes ISO 32000-2 §8.6.5.5's Table 67 admits for an
/// `ICCBased` colour space.
const ICC_BASED_CLASSES: [[u8; 4]; 4] = [*b"scnr", *b"mntr", *b"prtr", *b"spac"];

/// The name the rejected profile is filed under at PDF/A-4f and PDF/A-4e.
pub(super) const FILE_NAME: &str = "rejected-destination-profile.icc";

/// What moving the profile to the default colour space asserts.
pub(super) const MOVED: &str = "the destination profile this file's own output intent names is not \
     an output or a monitor profile over grey, RGB or CMYK, and this reader drew the page's device \
     colours through it. The same profile is written as the page's default colour space \
     (DefaultGray, DefaultRGB or DefaultCMYK, ISO 32000-2 8.6.5.6), so each of those colours is \
     drawn through it as before, and the output intent names a profile ISO 19005 admits. What \
     changes is what the file says of the device it was made for: a processor that reads the \
     output intent as its destination is told of another one, beside the producer's own \
     identification of the output condition. The report names both profiles";

/// What replacing the profile asserts where no colour on a page is drawn through it.
pub(super) const NOTHING_THROUGH_IT: &str = "the destination profile this file's own output intent \
     names is not one ISO 19005 admits, and no page draws a device colour through it, so the \
     profile written in its place moves nothing this reader shows. What changes is what the file \
     says of the device it was made for. The report names both profiles";

/// Why the profile is not replaced by one of another colour family.
pub(super) const OF_ANOTHER_FAMILY: &str = "the destination profile this file's own output intent \
     names is not one ISO 19005 section 6.2.3 admits, and the profile named with \
     --output-intent-profile is of another colour family, which licenses none of the device colour \
     the file's own was for. Naming a profile of the same family, or none, converts the file \
     (ADR 9816)";

/// The producer's profile as a default colour space, and the two objects that takes.
#[derive(Debug)]
pub(super) struct DefaultSpace {
    /// §8.6.5.6's key for the device space the profile stands in for.
    pub(super) key: &'static str,
    /// The colour space array, in the source's numbering.
    pub(super) space: ObjectId,
    /// The profile stream and the array naming it.
    pub(super) written: [(ObjectId, Object); 2],
}

/// What replacing a profile this reader could not read asserts where no colour moves
/// (`doc/adr/2007`).
pub(super) const UNREAD: &str = "the destination profile this file's own output \
     intent names is not an output or a monitor profile over grey, RGB or CMYK, and this reader \
     cannot draw through it, so it drew the page as though no intent were stated - which ISO \
     32000-2 14.11.5 permits, the intent being for informational purposes only. The profile a \
     file stating no intent would be given is written at the object every entry names, so the \
     device colours are stated as this reader showed them. What changes is for a processor that \
     could read the producer's profile, and the producer's own identification of the output \
     condition is kept beside a profile it did not choose. The report names the profile written";

/// The same where the profile written is the operator's, which states colours of its own: no page
/// paints one it decides (ADR 10527).
pub(super) const UNREAD_AND_SUPPLIED: &str = "the destination profile this file's own output \
     intent names is not an output or a monitor profile over grey, RGB or CMYK, and this reader \
     cannot draw through it, so it drew the page as though no intent were stated - which ISO \
     32000-2 14.11.5 permits, the intent being for informational purposes only. The profile the \
     operator supplied is written at the object every entry names, and no page paints a device \
     colour that it states otherwise than this reader showed it. What changes is for a processor \
     that could read the producer's profile, and the producer's own identification of the output \
     condition is kept beside a profile it did not choose. The report names both profiles";

/// How this reader drew the family's device colours in the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Drawn {
    /// Through the producer's profile.
    ThroughIt,
    /// Without it, since it could not be read, and as the profile that takes its place states them.
    AsReplaced,
    /// Without it, since it could not be read, and otherwise than by the profile written in its
    /// place.
    Otherwise,
}

/// The producer's profile the intent stops naming, and what became of it.
#[derive(Debug)]
pub(super) struct Rejected {
    /// The profile stream's object in the source.
    at: ObjectId,
    /// The profile, as far as its stream decodes: empty where it does not.
    pub(super) profile: Arc<[u8]>,
    /// The colour family of the device space that can move: the one this reader drew through the
    /// profile, or the one the profile written in its place decides, where it could not be read.
    pub(super) family: DeviceFamily,
    /// The profile as a default colour space, where it can be one.
    pub(super) moved: Option<DefaultSpace>,
    /// How this reader drew the family in the source.
    drawn: Drawn,
    /// The family the pages' marks decided the profile written is for, where the header of the
    /// producer's and its stream's `/N` name none between them (ADR 10528).
    by_the_marks: Option<DeviceFamily>,
    /// Whether a colour this reader shows is drawn otherwise after the conversion: the loss
    /// `destination-profile-replaced`. True until [`Rejected::settle`] has read the survey.
    pub(super) moves_colours: bool,
    /// The graphics states whose overprint mode is written 0 beside a `DefaultCMYK`
    /// ([`Rejected::settle`]).
    pub(super) modes: OverprintModes,
    /// Whether the profile is filed as an attachment ([`Rejected::settle`]).
    pub(super) filed: bool,
}

impl DefaultSpace {
    /// Whether §8.6.5.5 admits `profile` in an `ICCBased` space over `family`: one of Table 67's
    /// device classes, over that colour space, with every tag its own edition requires.
    pub(super) fn admits(profile: &[u8], family: DeviceFamily) -> bool {
        let signature = match family {
            DeviceFamily::Gray => *b"GRAY",
            DeviceFamily::Rgb => *b"RGB ",
            DeviceFamily::Cmyk => *b"CMYK",
        };
        Identification::read(profile).is_some_and(|stated| {
            stated.space == signature && ICC_BASED_CLASSES.contains(&stated.class)
        }) && pdf_archive::icc_version_tag_shortfall(profile).is_none()
    }

    /// `profile` as the default colour space of `family`, or `None` where its two objects cannot be
    /// numbered. A stale `Profile ID` is written as the digest of the bytes, which no transform
    /// reads.
    pub(super) fn over(
        document: &Document,
        profile: &[u8],
        family: DeviceFamily,
        spare: &mut Spare,
    ) -> Option<Self> {
        let stream = spare.take(document)?;
        let array = spare.take(document)?;
        let named = Object::Array(
            vec![
                Object::Name(Name::new(&b"ICCBased"[..])),
                Object::Reference(stream),
            ]
            .into(),
        );
        let profile = super::destination::with_its_own_id(profile);
        Some(Self {
            key: match family {
                DeviceFamily::Gray => "DefaultGray",
                DeviceFamily::Rgb => "DefaultRGB",
                DeviceFamily::Cmyk => "DefaultCMYK",
            },
            space: array,
            written: [(stream, profile_stream(&profile, family)), (array, named)],
        })
    }
}

impl Rejected {
    /// The profile at `at`, which `parsed` reads, and its default colour space where §8.6.5.5
    /// admits one.
    ///
    /// # Errors
    ///
    /// `no_number` where the default colour space's two objects cannot be numbered.
    pub(super) fn of(
        document: &Document,
        at: ObjectId,
        profile: Arc<[u8]>,
        parsed: &Profile,
        no_number: &Because,
        spare: &mut Spare,
    ) -> Result<Self, Because> {
        let family = match parsed.channels() {
            1 => DeviceFamily::Gray,
            4 => DeviceFamily::Cmyk,
            _ => DeviceFamily::Rgb,
        };
        let moved = if DefaultSpace::admits(&profile, family) {
            let default = DefaultSpace::over(document, &profile, family, spare);
            Some(default.ok_or_else(|| no_number.clone())?)
        } else {
            None
        };
        Ok(Self {
            at,
            profile,
            family,
            moved,
            drawn: Drawn::ThroughIt,
            by_the_marks: None,
            moves_colours: true,
            modes: OverprintModes::default(),
            filed: false,
        })
    }

    /// The profile at `at`, which this reader could not read, replaced by one over `written`.
    /// `shipped` is whether that is one of this program's own, which state the device colours as it
    /// draws them for want of an intent.
    pub(super) fn never_drawn_through(
        at: ObjectId,
        profile: Arc<[u8]>,
        written: DeviceFamily,
        shipped: bool,
    ) -> Self {
        Self {
            at,
            profile,
            family: written,
            moved: None,
            drawn: if shipped {
                Drawn::AsReplaced
            } else {
                Drawn::Otherwise
            },
            by_the_marks: None,
            moves_colours: true,
            modes: OverprintModes::default(),
            filed: false,
        }
    }

    /// The same, the profile written being for `family` because the pages paint in it, where they
    /// decided it.
    pub(super) const fn for_what_is_painted(mut self, family: Option<DeviceFamily>) -> Self {
        self.by_the_marks = family;
        self
    }

    /// Reads off the survey whether a colour moves and whether an overprint mode goes with the
    /// default colour space, and off the target, the authorisations and the document's own date
    /// whether the profile is filed. The file is kept beside a loss already taken, so a document
    /// that states no date for it (ISO 32000-2 §7.11.4.1, Table 45) converts without it. A document no survey read to the end is taken to move a colour.
    ///
    /// `copies_fit` says whether every page can be given a resource dictionary the default colour
    /// space is written in.
    pub(super) fn settle(
        &mut self,
        document: &Document,
        survey: Option<&Survey>,
        (target, authorised): (Target, Authorisations),
        (copies_fit, dated): (bool, bool),
    ) {
        let pages = pdf_model::Pages::new(document).len();
        let granted = authorised.grants(Loss::DestinationProfileReplaced);
        if self.moved.is_some() && self.family == DeviceFamily::Cmyk {
            let modes =
                survey.and_then(|survey| under_a_default(document, survey, &BTreeSet::new()));
            match modes {
                // Where only the replacement is authorised, it is what converts the file; where
                // neither loss is, the smaller of the two is the one asked for.
                Some(modes)
                    if modes.costs_nothing()
                        || authorised.grants(Loss::OverprintMode)
                        || !granted =>
                {
                    self.modes = modes;
                }
                _ => self.moved = None,
            }
        }
        if !copies_fit {
            self.moved = None;
            self.modes = OverprintModes::default();
        }
        self.moves_colours =
            survey.is_none_or(|survey| survey.stopped_short() || self.moves(survey, pages));
        self.filed = self.moved.is_none()
            && (granted || !self.moves_colours)
            && !self.profile.is_empty()
            && matches!(target, Target::Four(Flavour::F | Flavour::E))
            && dated;
    }

    /// What the replacement asserts where it costs nothing.
    pub(super) fn reinterprets(&self) -> &'static str {
        match (&self.moved, self.drawn) {
            (Some(_), _) => MOVED,
            (None, Drawn::ThroughIt) => NOTHING_THROUGH_IT,
            (None, Drawn::AsReplaced) => UNREAD,
            (None, Drawn::Otherwise) => UNREAD_AND_SUPPLIED,
        }
    }

    /// Whether a colour the survey found is drawn through the intent and not through a default
    /// colour space that states the same.
    fn moves(&self, survey: &Survey, pages: usize) -> bool {
        let family_moves = self.moved.is_none()
            && self.drawn != Drawn::AsReplaced
            && draws_in(survey, self.family);
        if self.family != DeviceFamily::Cmyk {
            return family_moves;
        }
        family_moves
            || draws_in(survey, DeviceFamily::Gray)
            || (0..pages).any(|page| survey.page_is_transparent(page))
    }

    /// The report's and the history's sentence: which profile, and what became of it.
    pub(super) fn sentence(&self) -> String {
        let stated = Identification::read(&self.profile);
        let class = stated.as_ref().map_or_else(String::new, |stated| {
            format!(", of device class '{}'", stated.class.escape_ascii())
        });
        let named = stated
            .and_then(|stated| stated.description)
            .map_or_else(String::new, |name| format!(" {name:?}"));
        let became = match (&self.moved, self.moves_colours) {
            (Some(default), false) => format!(
                "is written as the {} of every page, which draws each colour as before",
                default.key
            ),
            (Some(default), true) => format!(
                "is written as the {} of every page; the DeviceGray and the transparent pages it \
                 also drew are drawn through the profile written in its place \
                 (destination-profile-replaced)",
                default.key
            ),
            (None, true) if self.drawn != Drawn::ThroughIt => {
                "is replaced: it could not be read, so no colour was drawn through it, and the \
                 device colours are now drawn through the profile written in its place \
                 (destination-profile-replaced)"
                    .to_owned()
            }
            (None, true) => "is replaced, and the device colours drawn through it are drawn \
                             through the profile written in its place (destination-profile-replaced)"
                .to_owned(),
            (None, false) if self.drawn != Drawn::ThroughIt => {
                "is replaced: it could not be read, so no colour was drawn through it, and each \
                 colour is drawn as before"
                    .to_owned()
            }
            (None, false) => "is replaced, and no page drew a colour through it".to_owned(),
        };
        let decided = self.by_the_marks.map_or_else(String::new, |family| {
            format!(
                "; its header and its stream's N name no one colour family between them, so what the \
                 pages paint decided that the profile written is for {}",
                family.name()
            )
        });
        let modes = if self.modes.costs_nothing() {
            String::new()
        } else {
            format!(
                ", and {} graphics state(s) have the overprint mode their DeviceCMYK marks were \
                 painted under written 0 (overprint-mode)",
                self.modes.at.len()
            )
        };
        let kept = if self.filed {
            format!("; the archive holds it as the file {FILE_NAME}")
        } else {
            String::new()
        };
        format!(
            "the destination profile object {} {}{named}{class}, {became}{modes}{decided}{kept}",
            self.at.number, self.at.generation
        )
    }

    /// The `xmpMM:History` parameters naming the profile, with the clause that rejects it.
    pub(super) fn history(&self, target: Target) -> String {
        let part = match target {
            Target::Two(_) => "ISO 19005-2",
            Target::Four(_) => "ISO 19005-4",
        };
        let modes = default_history(&self.modes, target.part())
            .map_or_else(String::new, |modes| format!("; {modes}"));
        format!("{part} section 6.2.3: {}{modes}", self.sentence())
    }

    /// What the answer costs: nothing where every colour is drawn as it was and no overprint mode
    /// goes.
    pub(super) fn losses(&self) -> Losses {
        let mut losses = Losses::default();
        if self.moves_colours {
            losses = losses.with(Loss::DestinationProfileReplaced);
        }
        if !self.modes.costs_nothing() {
            losses = losses.with(Loss::OverprintMode);
        }
        losses
    }
}

/// Whether a page draws `family`'s device space, as a colour or as a transparency group's `CS`,
/// with no default colour space standing in for it.
pub(super) fn draws_in(survey: &Survey, family: DeviceFamily) -> bool {
    survey
        .device_colours()
        .iter()
        .any(|colour| colour.family == family && colour.default.explicit.is_none())
        || survey.group_spaces().iter().any(|group| {
            group.kind == SpaceKind::Device(family) && group.default.explicit.is_none()
        })
}
