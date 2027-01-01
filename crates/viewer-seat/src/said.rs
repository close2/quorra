//! What a document says of itself and what its signatures come to, for a window to tell a person.

use pdf_model::reference::Refusal;
use pdf_signature::revocation::wanted::Wanted;
#[cfg(doc)]
use viewer_core::Viewer;
use viewer_core::{DocumentId, Facts, Holding, SignatureMark, SignedBy, Told};

use crate::Seat;

impl Seat {
    /// What a window may have to tell a person about `document` ([`Viewer::facts`]).
    #[must_use]
    pub fn facts(&self, document: DocumentId) -> Option<Facts> {
        match self {
            Self::Here(viewer) => viewer.facts(document),
            Self::Confined(_) => None,
        }
    }

    /// Whether [`Self::facts`] will hold anything, asked before page one is drawn
    /// ([`Viewer::may_have_something_to_say`]).
    #[must_use]
    pub fn may_have_something_to_say(&self, document: DocumentId) -> bool {
        match self {
            Self::Here(viewer) => viewer.may_have_something_to_say(document),
            Self::Confined(_) => false,
        }
    }

    /// The same of the document in front ([`Viewer::front_may_have_something_to_say`]).
    #[must_use]
    pub fn front_may_have_something_to_say(&self) -> bool {
        match self {
            Self::Here(viewer) => viewer.front_may_have_something_to_say(),
            Self::Confined(_) => false,
        }
    }

    /// A number that is another one whenever what `document` says of itself may have changed
    /// ([`Viewer::information_count`]).
    #[must_use]
    pub fn information_count(&self, document: DocumentId) -> u64 {
        match self {
            Self::Here(viewer) => viewer.information_count(document),
            Self::Confined(_) => 0,
        }
    }

    /// The report on `document` by what it is about ([`Viewer::report`]).
    #[must_use]
    pub fn report(&self, document: DocumentId) -> Option<Vec<Told>> {
        match self {
            Self::Here(viewer) => viewer.report(document),
            Self::Confined(_) => None,
        }
    }

    /// Whether that report was made ([`Viewer::report_is_made`]).
    #[must_use]
    pub fn report_is_made(&self, document: DocumentId) -> bool {
        match self {
            Self::Here(viewer) => viewer.report_is_made(document),
            Self::Confined(_) => false,
        }
    }

    /// Whether the front document's report was asked for and is still to be said
    /// ([`Viewer::report_waits`]).
    #[must_use]
    pub fn report_waits(&self) -> bool {
        match self {
            Self::Here(viewer) => viewer.report_waits(),
            Self::Confined(_) => false,
        }
    }

    /// Whether the person was told that signatures are being checked, and no more yet
    /// ([`Viewer::checks_signatures`]).
    #[must_use]
    pub fn checks_signatures(&self) -> bool {
        match self {
            Self::Here(viewer) => viewer.checks_signatures(),
            Self::Confined(_) => false,
        }
    }

    /// The files offered that this reader will not import from ([`Viewer::reference_refusals`]).
    #[must_use]
    pub fn reference_refusals(&self) -> &[Refusal] {
        match self {
            Self::Here(viewer) => viewer.reference_refusals(),
            Self::Confined(_) => &[],
        }
    }

    /// Whether `document` holds a signature, checked or not ([`Viewer::holds_a_signature`]).
    #[must_use]
    pub fn holds_a_signature(&self, document: DocumentId) -> bool {
        match self {
            Self::Here(viewer) => viewer.holds_a_signature(document),
            Self::Confined(_) => false,
        }
    }

    /// Whether a later version of `document` can be compared with what was signed
    /// ([`Viewer::was_signed`]).
    #[must_use]
    pub fn was_signed(&self, document: DocumentId) -> bool {
        match self {
            Self::Here(viewer) => viewer.was_signed(document),
            Self::Confined(_) => false,
        }
    }

    /// How each signature somebody made of the document in front stands ([`Viewer::signed`]).
    #[must_use]
    pub fn signed(&self) -> &[SignedBy] {
        match self {
            Self::Here(viewer) => viewer.signed(),
            Self::Confined(_) => &[],
        }
    }

    /// Which signature is shown at `holding` ([`Viewer::signature`]).
    #[must_use]
    pub fn signature(&self, holding: Holding) -> Option<usize> {
        match self {
            Self::Here(viewer) => viewer.signature(holding),
            Self::Confined(_) => None,
        }
    }

    /// Where the signatures of the document in front stand, and what only looks like one
    /// ([`Viewer::signature_marks`]).
    pub fn signature_marks(&mut self) -> Vec<SignatureMark> {
        match self {
            Self::Here(viewer) => viewer.signature_marks(),
            Self::Confined(_) => Vec::new(),
        }
    }

    /// Where the certificates behind the signatures of `document` say their status is to be asked for
    /// ([`Viewer::revocation_wanted`]).
    #[must_use]
    pub fn revocation_wanted(&self, document: DocumentId) -> &[Wanted] {
        match self {
            Self::Here(viewer) => viewer.revocation_wanted(document),
            Self::Confined(_) => &[],
        }
    }

    /// The reader's own certificate, as DER ([`Viewer::own_certificate`]).
    #[must_use]
    pub fn own_certificate(&self) -> Option<&[u8]> {
        match self {
            Self::Here(viewer) => viewer.own_certificate(),
            Self::Confined(_) => None,
        }
    }

    /// Whether the person went on with a change that ends a certification in `document`
    /// ([`Viewer::went_on_over_a_certification`]).
    #[must_use]
    pub fn went_on_over_a_certification(&self, document: DocumentId) -> bool {
        match self {
            Self::Here(viewer) => viewer.went_on_over_a_certification(document),
            Self::Confined(_) => false,
        }
    }
}
