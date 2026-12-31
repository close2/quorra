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
        let Self::Here(viewer) = self;
        viewer.facts(document)
    }

    /// Whether [`Self::facts`] will hold anything, asked before page one is drawn
    /// ([`Viewer::may_have_something_to_say`]).
    #[must_use]
    pub fn may_have_something_to_say(&self, document: DocumentId) -> bool {
        let Self::Here(viewer) = self;
        viewer.may_have_something_to_say(document)
    }

    /// The same of the document in front ([`Viewer::front_may_have_something_to_say`]).
    #[must_use]
    pub fn front_may_have_something_to_say(&self) -> bool {
        let Self::Here(viewer) = self;
        viewer.front_may_have_something_to_say()
    }

    /// A number that is another one whenever what `document` says of itself may have changed
    /// ([`Viewer::information_count`]).
    #[must_use]
    pub fn information_count(&self, document: DocumentId) -> u64 {
        let Self::Here(viewer) = self;
        viewer.information_count(document)
    }

    /// The report on `document` by what it is about ([`Viewer::report`]).
    #[must_use]
    pub fn report(&self, document: DocumentId) -> Option<Vec<Told>> {
        let Self::Here(viewer) = self;
        viewer.report(document)
    }

    /// Whether that report was made ([`Viewer::report_is_made`]).
    #[must_use]
    pub fn report_is_made(&self, document: DocumentId) -> bool {
        let Self::Here(viewer) = self;
        viewer.report_is_made(document)
    }

    /// Whether the front document's report was asked for and is still to be said
    /// ([`Viewer::report_waits`]).
    #[must_use]
    pub fn report_waits(&self) -> bool {
        let Self::Here(viewer) = self;
        viewer.report_waits()
    }

    /// Whether the person was told that signatures are being checked, and no more yet
    /// ([`Viewer::checks_signatures`]).
    #[must_use]
    pub fn checks_signatures(&self) -> bool {
        let Self::Here(viewer) = self;
        viewer.checks_signatures()
    }

    /// The files offered that this reader will not import from ([`Viewer::reference_refusals`]).
    #[must_use]
    pub fn reference_refusals(&self) -> &[Refusal] {
        let Self::Here(viewer) = self;
        viewer.reference_refusals()
    }

    /// Whether `document` holds a signature, checked or not ([`Viewer::holds_a_signature`]).
    #[must_use]
    pub fn holds_a_signature(&self, document: DocumentId) -> bool {
        let Self::Here(viewer) = self;
        viewer.holds_a_signature(document)
    }

    /// Whether a later version of `document` can be compared with what was signed
    /// ([`Viewer::was_signed`]).
    #[must_use]
    pub fn was_signed(&self, document: DocumentId) -> bool {
        let Self::Here(viewer) = self;
        viewer.was_signed(document)
    }

    /// How each signature somebody made of the document in front stands ([`Viewer::signed`]).
    #[must_use]
    pub fn signed(&self) -> &[SignedBy] {
        let Self::Here(viewer) = self;
        viewer.signed()
    }

    /// Which signature is shown at `holding` ([`Viewer::signature`]).
    #[must_use]
    pub fn signature(&self, holding: Holding) -> Option<usize> {
        let Self::Here(viewer) = self;
        viewer.signature(holding)
    }

    /// Where the signatures of the document in front stand, and what only looks like one
    /// ([`Viewer::signature_marks`]).
    pub fn signature_marks(&mut self) -> Vec<SignatureMark> {
        let Self::Here(viewer) = self;
        viewer.signature_marks()
    }

    /// Where the certificates behind the signatures of `document` say their status is to be asked for
    /// ([`Viewer::revocation_wanted`]).
    #[must_use]
    pub fn revocation_wanted(&self, document: DocumentId) -> &[Wanted] {
        let Self::Here(viewer) = self;
        viewer.revocation_wanted(document)
    }

    /// The reader's own certificate, as DER ([`Viewer::own_certificate`]).
    #[must_use]
    pub fn own_certificate(&self) -> Option<&[u8]> {
        let Self::Here(viewer) = self;
        viewer.own_certificate()
    }

    /// Whether the person went on with a change that ends a certification in `document`
    /// ([`Viewer::went_on_over_a_certification`]).
    #[must_use]
    pub fn went_on_over_a_certification(&self, document: DocumentId) -> bool {
        let Self::Here(viewer) = self;
        viewer.went_on_over_a_certification(document)
    }
}
