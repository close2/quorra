//! A print job's two questions to the worker, asked the one way every window over a worker asks them.
//!
//! The ordinary window over workers and the confined winit window each print a granted operation whose
//! pages are interpreted in the worker and drawn on the broker's side (ADRs 5261, 9054, 9110).
//! What a job asks of the worker is the same in both: every chosen page's losses before anything
//! is drawn — ADR 4337 point 5's hold, decided by `viewer_host::printing::hold_counted` — and then
//! each page's marks, one page at a time, with the press its output intent names. Asked here, the
//! two windows cannot disagree about which parts of a `Reply::PrintPage` a hold reads or which a
//! page is drawn from.

use std::sync::Arc;

use viewer_core::Query;

use crate::{Confined, ConfinedError, Reply};

/// One page of a print operation as it crossed: what the broker's side draws for the printer.
///
/// The parts of [`Reply::PrintPage`] a drawing reads, the page's press unboxed. What a spool reads
/// besides — the glyphs, images and colours a vector job writes — stays in the reply, which a
/// window that spools vectors asks for itself.
#[derive(Debug)]
pub struct CrossedPage {
    /// Which page, zero-based.
    pub page: usize,
    /// Its marks.
    pub list: Arc<pdf_render::DisplayList>,
    /// What they are drawn onto, or `None` where the worker refused the page a target, its reason
    /// among `reports`.
    pub target: Option<pdf_render::TargetSpec>,
    /// What the page already reports.
    pub reports: Vec<String>,
    /// The press its output intent names, which the press's route converts it into (ADR 9054).
    pub press: Option<pdf_model::output_intent::PrintPress>,
}

/// One mark a job's page would leave out: the page, zero-based, and the sentence naming the mark.
pub type PageLoss = (usize, String);

impl Confined {
    /// Every loss on `pages` (zero-based) of the granted print operation, in page order:
    /// [`viewer_core::PrintPage::losses_of`] of each page's answer.
    ///
    /// **What this costs** is one interpretation of each page in the worker, and the display list
    /// that crossed with each answer is let go at its count rather than kept for the job — what a
    /// job holds of a page before it is drawn is its losses (ADR 4797). A page the worker answers
    /// no print page for has no losses here; the drawing says it is not the document's to print.
    ///
    /// # Errors
    ///
    /// The pipe's, as any question's.
    pub fn print_losses(&mut self, pages: &[usize]) -> Result<Vec<PageLoss>, ConfinedError> {
        let mut losses = Vec::new();
        for &page in pages {
            if let Reply::PrintPage {
                fields,
                annotations_lost,
                ..
            } = self.query(Query::PrintPage(page))?
            {
                losses.extend(
                    viewer_core::PrintPage::losses_of(page, &fields, &annotations_lost)
                        .into_iter()
                        .map(|sentence| (page, sentence)),
                );
            }
        }
        Ok(losses)
    }

    /// Page `page`'s marks and press as they crossed, or `None` where the worker's viewer answered
    /// no print page for it.
    ///
    /// # Errors
    ///
    /// The pipe's, as any question's.
    pub fn print_page(&mut self, page: usize) -> Result<Option<CrossedPage>, ConfinedError> {
        Ok(match self.query(Query::PrintPage(page))? {
            Reply::PrintPage {
                page,
                list,
                target,
                reports,
                press,
                ..
            } => Some(CrossedPage {
                page,
                list,
                target,
                reports,
                press: press.map(|crossed| crossed.0),
            }),
            _ => None,
        })
    }
}
