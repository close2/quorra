//! What a configuration answers site by site: the losses each site's own answer admits, and the
//! sites it stops at (ADR 9869).
//!
//! `doc/rfc/0007` section 1 has an operator answer a *site*: the losses taken there are the ones
//! that answer names. One loss may be several sites', so a set of losses for the whole document
//! would let an answer at one of them accept it at the others, and a document would be written at a
//! loss nobody answered for the requirement that failed. The map here is asked by site, and
//! [`super::ArchivePlan::authorised`] holds only what is accepted wherever the document costs it:
//! a loss the caller names for the conversion as a whole, and the losses that belong to no site.

use std::collections::{BTreeMap, BTreeSet};

use super::decision::{Authorisations, Loss, Losses};
use super::to_unicode::unknown::{Counting, UNICODE_REQUIREMENTS};

/// The answers a configuration gives at its sites, by requirement identifier.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SiteAnswers {
    /// Each site that admits a loss, with the ones it admits.
    at: BTreeMap<String, Losses>,
    /// The sites answered `stop` though each costs a named loss.
    stops: BTreeSet<String>,
}

impl SiteAnswers {
    /// Records that `site` is answered `stop`.
    pub fn stop(&mut self, site: &str) {
        self.stops.insert(site.to_owned());
    }

    /// Whether `site` is answered `stop`: it keeps its refusal whatever the document's own
    /// authorisations hold (ADR 9554).
    #[must_use]
    pub fn stops_at(&self, site: &str) -> bool {
        self.stops.contains(site)
    }

    /// These answers with a `stop` kept only at the sites `kept` holds of.
    ///
    /// A loss the command line names is accepted wherever the document costs it, which is the
    /// person at the call site speaking after the file.
    #[must_use]
    pub fn stopping_only_where(mut self, kept: impl Fn(&str) -> bool) -> Self {
        self.stops.retain(|site| kept(site));
        self
    }

    /// Adds `losses` to what `site` admits.
    pub fn admit(&mut self, site: &str, losses: Losses) {
        if losses.is_empty() {
            return;
        }
        let held = self.at.entry(site.to_owned()).or_default();
        *held = held.and(losses);
    }

    /// What `site`'s own answer admits.
    #[must_use]
    pub fn at(&self, site: &str) -> Losses {
        self.at.get(site).copied().unwrap_or_default()
    }

    /// The sites whose answer admits `loss`.
    pub fn admitting(&self, loss: Loss) -> impl Iterator<Item = &str> {
        self.at
            .iter()
            .filter(move |(_, losses)| losses.contains(loss))
            .map(|(site, _)| site.as_str())
    }

    /// Every site that admits a loss, with the ones it admits.
    pub fn iter(&self) -> impl Iterator<Item = (&str, Losses)> {
        self.at
            .iter()
            .map(|(site, losses)| (site.as_str(), *losses))
    }
}

/// The losses of a page kept as the picture this reader draws of it: its text as text, the text
/// of a page a reader could read, its place in the structure tree, and its layers.
pub(crate) const PICTURE: Losses = Losses::one(Loss::TextAsImage)
    .with(Loss::PageAsImage)
    .with(Loss::TaggingOfPhotographedPages)
    .with(Loss::OptionalContentOfPhotographedPages);

impl super::ArchivePlan {
    /// What is accepted whichever site failed: what the caller accepts wherever the document costs
    /// it, and the losses that belong to a row of their own.
    ///
    /// **`overprint-mode` is asked of the overprint row whichever site needs it**: the row binds a
    /// mark painted through an `ICCBased` `CMYK` space, and it is the `/DefaultCMYK` written for
    /// another row that makes the document's own marks such ones, so the loss is that row's
    /// although the source did not fail it.
    ///
    /// **`unknown-character` is asked of the three rows about characters, for the same reason**: a page
    /// another site's fault made a picture keeps its codes under it, and one the file names no
    /// character for reads there as U+FFFD, the value those rows accept (ADR 10021).
    fn authorised_everywhere(&self) -> Authorisations {
        let modes = self.stopped.at(super::overprint::SITE);
        let modes = if modes.contains(Loss::OverprintMode) {
            Losses::one(Loss::OverprintMode)
        } else {
            Losses::default()
        };
        self.authorised.with(modes).with(self.unknown_characters())
    }

    /// The loss of a code the file names no character for, where one of the rows about characters
    /// accepts it.
    fn unknown_characters(&self) -> Losses {
        if UNICODE_REQUIREMENTS
            .iter()
            .any(|site| self.stopped.at(site).contains(Loss::UnknownCharacter))
        {
            Losses::one(Loss::UnknownCharacter)
        } else {
            Losses::default()
        }
    }

    /// What becomes of a code this reader counted on to a character for: asked of the rows about
    /// characters, whichever row has the text written (ADR 10626).
    pub(super) fn counting(&self) -> Counting {
        Counting::under(self.authorised_at_any(&UNICODE_REQUIREMENTS), self.target)
    }

    /// What is accepted where `site` failed: `Self::authorised_everywhere`, and what the site's
    /// own answer admits.
    #[must_use]
    pub fn authorised_at(&self, site: &str) -> Authorisations {
        self.authorised_everywhere().with(self.stopped.at(site))
    }

    /// What is accepted at any of `sites` together, for a fault one answer at one of them takes
    /// out of the file whichever of them reported it.
    pub(crate) fn authorised_at_any(&self, sites: &[&str]) -> Authorisations {
        sites
            .iter()
            .fold(self.authorised_everywhere(), |held, site| {
                held.with(self.stopped.at(site))
            })
    }

    /// Whether `site` admits a page kept as a picture, at a target that offers one. A site
    /// answered `stop` admits none, whoever granted the loss for the rest of the document.
    pub(crate) fn pictures_at(&self, site: &str) -> bool {
        super::fonts::Gate::admits(self.target)
            && !self.stopped.stops_at(site)
            && self.authorised_at(site).grants(Loss::PageAsImage)
    }

    /// What is accepted for a fault that left the file with a photographed page: the losses of the
    /// picture that some site, whose own fault stands on that page, admitted.
    ///
    /// A page's group, a font only its resources reach and a digit missing in its content are no
    /// reason the page was photographed. They go because the page went, and the loss is the one
    /// already answered where the page's own fault was. The characters under the picture are answered
    /// as in [`Self::authorised_everywhere`].
    pub(crate) fn authorised_by_photographs(&self) -> Authorisations {
        let taken = PICTURE
            .iter()
            .filter(|loss| self.stopped.admitting(*loss).next().is_some());
        self.authorised
            .with(taken.fold(Losses::default(), Losses::with))
            .with(self.unknown_characters())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loss_admitted_at_one_site_is_admitted_at_no_other() {
        let mut admitted = SiteAnswers::default();
        admitted.admit("one", Losses::one(Loss::ContentAsDrawn));
        admitted.admit("one", Losses::one(Loss::ImageSmoothing));
        admitted.admit("none", Losses::default());
        assert!(admitted.at("one").contains(Loss::ContentAsDrawn));
        assert!(admitted.at("one").contains(Loss::ImageSmoothing));
        assert!(admitted.at("other").is_empty());
        assert_eq!(admitted.iter().count(), 1);
        assert!(!admitted.stops_at("one"));
        admitted.stop("one");
        assert!(admitted.stops_at("one"));
        assert!(!admitted.stopping_only_where(|_| false).stops_at("one"));
        let mut admitted = SiteAnswers::default();
        admitted.admit("one", Losses::one(Loss::ContentAsDrawn));
        assert_eq!(
            admitted.admitting(Loss::ContentAsDrawn).collect::<Vec<_>>(),
            ["one"]
        );
    }
}
