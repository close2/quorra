//! What a document reads after page one, and says about itself when first asked.
//!
//! The outline, the whole page tree placed, the labelling ranges and the document's own report
//! are each a function of the immutable file that page one does not need, so each is a
//! [`OnceLock`] filled at first use or by a [`crate::Preparation`] a host ran on a thread of its
//! own (ADRs 1044, 1543, 1855, 9351).

use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, OnceLock};

use pdf_model::Pages;
use pdf_model::outline::{Outline, Sections};
use pdf_model::page_label::PageLabels;
use pdf_syntax::ObjectId;

use super::{Open, Preparation, Prepared};

/// Whether §12.8 has anything in `document` to check: a signature a field holds, one the
/// permissions dictionary names, or a form too large to be sure that it holds none. Digests nothing.
pub(super) fn is_signed(document: &pdf_syntax::Document) -> bool {
    use pdf_signature::signature;

    let named = signature::permissions(document);
    !signature::signatures(document).is_empty()
        || signature::signature_walk_was_cut(document)
        || named.usage_rights_signature.is_some()
        || named.doc_mdp_signature.is_some()
}

impl Open {
    /// Whether the document is one whose report digests what its signatures cover.
    pub(crate) fn is_signed(&self) -> bool {
        is_signed(&self.opened)
    }

    /// Whether the document's report reads earlier revisions of its file, or looks for them.
    pub(crate) fn states_an_earlier_revision(&self) -> bool {
        pdf_signature::signature::states_an_earlier_revision(&self.opened)
    }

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
        if let Some(order) = &self.in_order {
            return order.outline.get_or_init(|| {
                let (file, indices) = (self.outline_of_the_file(), self.page_indices_of_the_file());
                self.view
                    .outline_in_order(&self.document, file, indices)
                    // not a repair: with no page taken out, the outline is the file's.
                    .unwrap_or_else(|| file.clone())
            });
        }
        self.outline_of_the_file()
    }

    /// [`Self::outline`] as the file has it, whatever a person did to its pages.
    fn outline_of_the_file(&self) -> &Outline {
        self.outline
            .get_or_init(|| Outline::read(&self.document, &Pages::new(&self.document)))
    }

    /// §7.7.3's page tree placed — which page each object is — built now if nothing has built it.
    pub(crate) fn page_indices(&self) -> &BTreeMap<ObjectId, usize> {
        if let Some(order) = &self.in_order {
            return order.indices.get_or_init(|| self.pages().indices());
        }
        self.page_indices_of_the_file()
    }

    /// [`Self::page_indices`] as the file has them.
    fn page_indices_of_the_file(&self) -> &BTreeMap<ObjectId, usize> {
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
        // not a repair: with the pages as the file has them, the sections are its own.
        let sections = self
            .in_order
            .as_ref()
            .map_or(&self.sections, |order| &order.sections);
        sections.get_or_init(|| self.outline().sections(&self.document, self.page_indices()))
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
                &self.earlier,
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
        self.judged = self.judged.saturating_add(1);
    }

    /// Whether a [`Preparation`] that makes the report is out, its answer still to come.
    fn a_report_is_coming(&self) -> bool {
        Arc::strong_count(&self.reporting) > 1
    }

    /// Whether the person waits for the report and nothing is making it.
    pub(crate) fn wants_its_report_made(&self) -> bool {
        self.report.waits() && self.about.get().is_none() && !self.a_report_is_coming()
    }

    /// Whether every file is to be looked for and no [`Preparation`] has taken that yet.
    pub(crate) fn wants_its_files_found(&self) -> bool {
        self.every_file.as_ref().is_some_and(|every| {
            Arc::ptr_eq(&every.of, &self.document) && !every.taken.load(Ordering::Relaxed)
        })
    }

    /// Whether a person waits for anything a [`Preparation`] makes and none is making.
    pub(crate) fn waits_for_a_preparation(&self) -> bool {
        self.wants_its_report_made() || self.wants_its_files_found()
    }

    /// Asks for every file the document carries, unless that was asked of it as it stands.
    pub(crate) fn want_every_file(&mut self) {
        if self
            .every_file
            .as_ref()
            .is_none_or(|every| !Arc::ptr_eq(&every.of, &self.document))
        {
            self.every_file = Some(super::EveryFile {
                of: Arc::clone(&self.document),
                taken: false.into(),
                found: Vec::new(),
            });
        }
    }

    /// §12.4.2's label of page `index`, where the document states one.
    ///
    /// The opening page's is the one read at the open, by a descent; any other page's reads the
    /// labelling ranges whole, once (ADR 9351). Both reads answer every file alike.
    pub(crate) fn label(&self, index: usize) -> Option<String> {
        if self.in_order.is_some() {
            return self.labels().label(index);
        }
        match self.labels.get() {
            Some(labels) => labels.label(index),
            None if index == self.opening_label.0 => self.opening_label.1.clone(),
            None => self.labels().label(index),
        }
    }

    /// §12.4.2's labelling ranges, read whole now if nothing has read them.
    pub(crate) fn labels(&self) -> &PageLabels {
        let of_the_file = || self.labels.get_or_init(|| PageLabels::read(&self.document));
        let Some(order) = &self.in_order else {
            return of_the_file();
        };
        order.labels.get_or_init(|| {
            self.view
                .labels_in_order(of_the_file())
                // not a repair: labels that only count go on counting.
                .unwrap_or_else(|| of_the_file().clone())
        })
    }

    /// The work [`Preparation`] carries, where it is still to do.
    ///
    /// The outline and what is read with it first, then the report, then the files a person asked the
    /// whole document for, each a preparation of its own, so that no title waits for a digest.
    pub(crate) fn preparation(
        &self,
        id: crate::DocumentId,
        trust: &Arc<crate::TrustPolicy>,
    ) -> Option<Preparation> {
        let unread = self.outline.get().is_none()
            || self.page_indices.get().is_none()
            || self.labels.get().is_none();
        let report = !unread && self.wants_its_report_made();
        let files = !unread && !report && self.wants_its_files_found();
        if files && let Some(every) = &self.every_file {
            every.taken.store(true, Ordering::Relaxed);
        }
        (unread || report || files).then(|| Preparation {
            id,
            document: Arc::clone(&self.document),
            judging: report.then(|| super::Judging {
                opened: Arc::clone(&self.opened),
                earlier: Arc::clone(&self.earlier),
                trust: Arc::clone(trust),
                copies: self.policy_copies.clone(),
                fetched: self.revocation_fetched.clone(),
                judged: self.judged,
                coming: Arc::clone(&self.reporting),
            }),
            files,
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
            report,
            every_file,
            ..
        } = prepared;
        if let (Some(found), Some(every)) = (every_file, self.every_file.as_mut()) {
            every.found = found.files;
        }
        // One judged under a policy or by material that has changed since says nothing about this
        // one: it is dropped, and made again where a person waits for it.
        if let Some(report) = report.filter(|report| report.judged == self.judged) {
            self.about.get_or_init(|| report.about);
        }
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
