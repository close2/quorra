//! ISO 32000-2 as this project reads it out of its own PDF, for the quotation gate (ADR 9806).
//!
//! The PDF is the standard and `doc/md/` is a conversion of it that has lost characters — the
//! hyphens of broken compounds, minus signs, whole equations — so a quotation is looked for here
//! first. The clause a quotation cites is found the way a reader finds it: §12.3.3's outline names
//! the pages, and the words are looked for in their text, with the running heads and folios
//! §14.8.2.2 marks as artifacts left out, because a sentence that crosses a page break would
//! otherwise be interrupted by them.
//!
//! **The pages are read on every run and nothing is kept between runs.** A page's text is one
//! interpretation of it, which any thread can do, so the document is read by as many as the
//! machine gives; a file of the last run's text would have to be thrown away whenever the
//! extraction changed, and an answer about yesterday's extraction is the one a gate may not give.
//!
//! What bounds an answer is a section's *pages*, so words of a neighbouring clause on a shared page
//! are found under this clause's number too. The gate prints every quotation found here and not in
//! `doc/md/`, whose bound is the clause's own lines; that list is where such a one would show.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use conformance::clause::ClauseNumber;
use conformance::quote;
use pdf_model::Interpretation;
use pdf_model::outline::Outline;
use pdf_model::page::Pages;
use pdf_model::retrieval::{Section, sections};
use pdf_syntax::{Document, FileBytes};

/// The standard, from the repository's root.
pub(crate) const STANDARD_PDF: &str = "doc/ISO_32000-2_sponsored_EC3.pdf";

/// The standard's text by page, and the clauses its outline puts on them.
pub(crate) struct StandardPdf {
    pages: Vec<String>,
    sections: Vec<Section>,
    /// Each clause's text as the gate compares it, made when it is first asked for: one entry for
    /// every outline item with the number, because §14.8.4.7.3 is stated twice.
    clauses: BTreeMap<ClauseNumber, Vec<String>>,
}

impl StandardPdf {
    /// Reads every page of the document at `path`.
    pub(crate) fn read(path: &Path) -> Result<Self, String> {
        let bytes =
            FileBytes::on_disk(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let document =
            Document::open(bytes).map_err(|error| format!("{}: {error}", path.display()))?;
        let pages = Pages::new(&document);
        let outline = Outline::read(&document, &pages);
        Ok(Self {
            sections: sections(&document, &pages, &outline),
            pages: every_page(&document, pages.len()),
            clauses: BTreeMap::new(),
        })
    }

    /// How many pages were read, and how many clauses the outline numbers.
    pub(crate) fn extent(&self) -> (usize, usize) {
        let numbered = self.sections.iter().filter(|it| it.number.is_some());
        (self.pages.len(), numbered.count())
    }

    /// Whether `quotation` occurs in the pages of `clause`, compared as
    /// [`conformance::clause::ClauseIndex::holds_quotation`] compares it.
    pub(crate) fn holds_quotation(&mut self, clause: &ClauseNumber, quotation: &str) -> bool {
        let (sections, pages) = (&self.sections, &self.pages);
        self.clauses
            .entry(clause.clone())
            .or_insert_with(|| {
                let wanted = clause.to_string();
                sections
                    .iter()
                    .filter(|section| section.number.as_deref() == Some(wanted.as_str()))
                    .map(|section| {
                        let text = pages.get(section.first_page..=section.last_page);
                        quote::normalise(&text.unwrap_or_default().join("\n"))
                    })
                    .collect()
            })
            .iter()
            .any(|text| quote::occurs_in(text, quotation))
    }
}

/// Every page's text, artifacts left out, each page read by whichever thread is free.
fn every_page(document: &Document, count: usize) -> Vec<String> {
    let next = AtomicUsize::new(0);
    let readers = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
    let mut read: Vec<(usize, String)> = std::thread::scope(|scope| {
        let readers: Vec<_> = (0..readers)
            .map(|_| {
                scope.spawn(|| {
                    let pages = Pages::new(document);
                    let mut mine = Vec::new();
                    loop {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        if index >= count {
                            return mine;
                        }
                        let text = pages.get(index).map_or_default(|page| {
                            without_artifacts(&pdf_model::interpret(document, &page))
                        });
                        mine.push((index, text));
                    }
                })
            })
            .collect();
        readers
            .into_iter()
            .flat_map(|reader| {
                reader
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect()
    });
    read.sort_by_key(|&(index, _)| index);
    read.into_iter().map(|(_, text)| text).collect()
}

/// A page's text without the ranges §14.8.2.2 makes artifacts.
fn without_artifacts(interpretation: &Interpretation) -> String {
    interpretation
        .text
        .char_indices()
        .filter(|(at, _)| {
            !interpretation
                .artifacts
                .iter()
                .any(|span| span.range.contains(at))
        })
        .map(|(_, character)| character)
        .collect()
}
