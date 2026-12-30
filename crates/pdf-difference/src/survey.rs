//! What the objects of a document say against every version somebody signed, joined: which versions
//! there are, what no page shows, and which pages have to be looked at.
//!
//! The first answer there is, before any page is drawn. It is a value and holds no document, so that
//! it can be handed from the process that read the document to the one that shows it.

use pdf_signature::signature::Modification;

use crate::baselines::{Baselines, NoBaseline, Since};
use crate::elsewhere::Elsewhere;
use crate::pages::Gap;

/// A version somebody signed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Version {
    /// Which signature: its place among the document's, as
    /// [`every_signature`](pdf_signature::signature::every_signature) counts them.
    pub signature: usize,
    /// Which later changes its signer said may be made, where they said so (ISO 32000-2 §12.8.2.2).
    pub allows: Option<Modification>,
}

/// Why nothing is compared with what a signature signed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotCompared {
    /// It does not fit the bytes it is for, so neither side could be trusted ([`NoBaseline`]).
    DoesNotFit,
    /// It fits, and the version it signed cannot be put beside the present one.
    NoVersion,
}

/// What became of the document and stands on no page that both versions have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OfTheFile {
    /// This page was put in, by its place now.
    PageAdded(usize),
    /// A page was taken out.
    PageTakenOut(Gap),
    /// The pages both have stand in another order.
    PagesReordered,
    /// Anything else no page shows.
    Elsewhere(Elsewhere),
}

/// Something of the file, and the versions it differs from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InTheFile {
    /// What it is.
    pub what: OfTheFile,
    /// The versions that are different, by their places in [`Survey::versions`], ascending.
    pub differs_from: Vec<usize>,
    /// The first version after the last of those.
    pub since: Since,
}

/// What is known before any page is looked at.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Survey {
    /// The versions, the earliest signed first.
    pub versions: Vec<Version>,
    /// The signatures that are none, by their places among the document's.
    pub left_out: Vec<(usize, NotCompared)>,
    /// What changed that is on no page.
    pub in_the_file: Vec<InTheFile>,
    /// The pages to look at, ascending.
    pub to_look_at: Vec<usize>,
    /// Whether everything was followed. Where not, [`Self::in_the_file`] is *at least* what changed.
    pub complete: bool,
}

impl Survey {
    /// Joins what each of `baselines` says.
    #[must_use]
    pub fn of(baselines: &Baselines) -> Self {
        let mut survey = Self {
            versions: Vec::new(),
            left_out: baselines
                .left_out()
                .iter()
                .map(|(at, why)| {
                    let why = match why {
                        NoBaseline::TheBytesDoNotFit(_) | NoBaseline::TheSignatureDoesNotHold => {
                            NotCompared::DoesNotFit
                        }
                        NoBaseline::NotComparable(_) => NotCompared::NoVersion,
                    };
                    (*at, why)
                })
                .collect(),
            in_the_file: Vec::new(),
            to_look_at: baselines.pages_to_look_at(),
            complete: true,
        };
        for (version, baseline) in baselines.versions().iter().enumerate() {
            survey.versions.push(Version {
                signature: baseline.signature,
                allows: baseline.allows(),
            });
            let plan = baseline.plan();
            survey.complete &= plan.complete();
            let pages = plan.pages();
            let added = pages.added.iter().copied().map(OfTheFile::PageAdded);
            let removed = pages.removed.iter().copied().map(OfTheFile::PageTakenOut);
            let reordered = pages.reordered.then_some(OfTheFile::PagesReordered);
            let elsewhere = plan.elsewhere().iter().cloned();
            for what in added
                .chain(removed)
                .chain(reordered)
                .chain(elsewhere.map(OfTheFile::Elsewhere))
            {
                survey.file(what, version);
            }
        }
        let many = survey.versions.len();
        for found in &mut survey.in_the_file {
            found.since = Since::after(&found.differs_from, many);
        }
        survey
    }

    fn file(&mut self, what: OfTheFile, version: usize) {
        let held = self
            .in_the_file
            .iter_mut()
            .find(|held| held.what == what && !held.differs_from.contains(&version));
        match held {
            Some(held) => held.differs_from.push(version),
            None => self.in_the_file.push(InTheFile {
                what,
                differs_from: vec![version],
                since: Since::TheLast,
            }),
        }
    }
}
