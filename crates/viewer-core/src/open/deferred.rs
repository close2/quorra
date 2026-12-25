//! What a document reads after page one, and says about itself when first asked.
//!
//! The outline, the whole page tree placed, the labelling ranges and the document's own report
//! are each a function of the immutable file that page one does not need, so each is a
//! [`OnceLock`] filled at first use or by a [`crate::Preparation`] a host ran on a thread of its
//! own (ADRs 1044, 1543, 1855, 9351).

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use pdf_model::Pages;
use pdf_model::outline::{Outline, Sections};
use pdf_model::page_label::PageLabels;
use pdf_syntax::ObjectId;

use super::{Open, Preparation, Prepared};

impl Open {
    /// Whether the document holds a `PAdES` signature, §12.8.3.4.5's `ETSI.CAdES.detached`.
    ///
    /// The clause's steps are owed "when the user opens a signed document or requests
    /// verification of these signatures", so a document that holds one is verified at its open
    /// and not only when a host asks for its report. The question reads the signature fields and
    /// digests nothing (ADR 2969).
    pub(crate) fn holds_pades_signature(&self) -> bool {
        pdf_signature::signature::signatures(&self.document)
            .iter()
            .any(|signature| signature.sub_filter.as_deref() == Some("ETSI.CAdES.detached"))
    }

    /// §12.3.3's outline, read now if nothing has read it yet.
    ///
    /// The first use pays for it, on whichever thread asks; [`crate::Preparation`] is how a host
    /// makes that a thread other than the one that draws (ADR 1543).
    pub(crate) fn outline(&self) -> &Outline {
        self.outline
            .get_or_init(|| Outline::read(&self.document, &Pages::new(&self.document)))
    }

    /// §7.7.3's page tree placed — which page each object is — built now if nothing has built it.
    pub(crate) fn page_indices(&self) -> &BTreeMap<ObjectId, usize> {
        self.page_indices
            .get_or_init(|| Pages::new(&self.document).indices())
    }

    /// The §12.3.3 section covering `index`, where the outline names one.
    ///
    /// `read` false answers only from what is already read, which is what the opening
    /// announcement asks: a section is not worth the outline and the whole page tree in front of
    /// page one (ADR 1543).
    pub(crate) fn section_at(&self, index: usize, read: bool) -> Option<String> {
        if !read && (self.outline.get().is_none() || self.page_indices.get().is_none()) {
            return None;
        }
        self.sections().at(index).map(ToOwned::to_owned)
    }

    /// §12.4.3's threads and their beads, read now if nothing has read them yet (ADR 9402).
    pub(crate) fn articles(&self) -> &pdf_model::article::Articles {
        self.articles
            .get_or_init(|| pdf_model::article::Articles::read(&self.document))
    }

    /// The outline's items by page, resolved once (ADR 4460).
    pub(crate) fn sections(&self) -> &Sections {
        self.sections
            .get_or_init(|| self.outline().sections(&self.document, self.page_indices()))
    }

    /// What this document says about itself, worded once and kept.
    ///
    /// The clauses [`crate::notes::about`] answers, produced the first time
    /// [`crate::Command::Report`] asks and read from [`Self::about`] every time after. `&self`
    /// rather than `&mut self` because a [`OnceLock`] is what makes "once" a property of the
    /// value rather than of the caller's discipline — and because the document is immutable, so
    /// the sentences are a function of the file and are the same sentences every time.
    pub(crate) fn about(&self, trust: &crate::TrustPolicy) -> &crate::notes::About {
        self.about.get_or_init(|| {
            // Of the file: what an import brought is no revision of it and is signed by nobody.
            crate::notes::about(
                &self.opened,
                trust,
                &self.policy_copies,
                &self.revocation_fetched,
            )
        })
    }

    /// Drops the wording, because the policy it was worded under has changed.
    ///
    /// [`crate::Command::Trust`], [`crate::Command::PolicyCopy`] and
    /// [`crate::Command::RevocationMaterial`] are the three things that can invalidate it: the
    /// sentences are a function of the document, of whom this reader believes and of what a host
    /// fetched, and the first of those is immutable while the others are a host's to change at
    /// any moment.
    pub(crate) fn forget_about(&mut self) {
        self.about = OnceLock::new();
    }

    /// §12.4.2's label of page `index`, where the document states one.
    ///
    /// The opening page's is the one read at the open, by a descent; any other page's reads the
    /// labelling ranges whole, once (ADR 9351). Both reads answer every file alike.
    pub(crate) fn label(&self, index: usize) -> Option<String> {
        match self.labels.get() {
            Some(labels) => labels.label(index),
            None if index == self.opening_label.0 => self.opening_label.1.clone(),
            None => self.labels().label(index),
        }
    }

    /// §12.4.2's labelling ranges, read whole now if nothing has read them.
    pub(crate) fn labels(&self) -> &PageLabels {
        self.labels.get_or_init(|| PageLabels::read(&self.document))
    }

    /// The work [`Preparation`] carries, where it is still to do.
    pub(crate) fn preparation(&self, id: crate::DocumentId) -> Option<Preparation> {
        (self.outline.get().is_none()
            || self.page_indices.get().is_none()
            || self.labels.get().is_none())
        .then(|| Preparation {
            id,
            document: Arc::clone(&self.document),
            stop: super::PreparationStop::default(),
        })
    }

    /// Takes in what a [`Preparation`] read, where it is this document's and still wanted.
    ///
    /// A part a stopped preparation never reached is `None`, and its cell is left to first use.
    ///
    /// Returns whether it was this document's. A cell already filled — a first use that came
    /// before the answer did — keeps what it holds: both are functions of one immutable file.
    pub(crate) fn prepared(&mut self, prepared: Prepared) -> bool {
        if !Arc::ptr_eq(&self.document, &prepared.document) {
            return false;
        }
        let Prepared {
            outline,
            indices,
            sections,
            labels,
            ..
        } = prepared;
        // A part a stopped preparation did not reach stays to be read at first use.
        if let Some(outline) = outline {
            self.outline.get_or_init(|| outline);
        }
        if let Some(indices) = indices {
            self.page_indices.get_or_init(|| indices);
        }
        if let Some(sections) = sections {
            self.sections.get_or_init(|| sections);
        }
        if let Some(labels) = labels {
            self.labels.get_or_init(|| labels);
        }
        true
    }
}
