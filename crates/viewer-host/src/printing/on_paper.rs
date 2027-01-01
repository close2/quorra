//! Which prints wait because the document is no longer what was signed (ADR 11491).

use std::collections::BTreeSet;

use viewer_core::{DocumentId, Sheet};
use viewer_seat::Seat;

use crate::message_line::{Saying, on_paper};

/// What a window remembers of it.
#[derive(Debug, Default)]
pub struct OnPaper {
    /// The document a print was asked for of, and the sheet it began with.
    held: Option<(DocumentId, Sheet)>,
    /// The documents a person had printed as they are, who are not asked of them again.
    as_they_are: BTreeSet<DocumentId>,
}

impl OnPaper {
    /// The question a print of `document` waits for; nothing where it goes on at once.
    pub fn asks(&mut self, viewer: &Seat, document: DocumentId, sheet: Sheet) -> Option<Saying> {
        if self.as_they_are.contains(&document) {
            return None;
        }
        let question = on_paper::before_printing(&viewer.facts(document)?)?;
        self.held = Some((document, sheet));
        Some(question)
    }

    /// The person had `document` printed as it is: the sheet of the print that waited for it.
    pub fn goes_as_it_is(&mut self, document: DocumentId) -> Option<Sheet> {
        let (_, sheet) = self.held.take().filter(|(held, _)| *held == document)?;
        self.as_they_are.insert(document);
        Some(sheet)
    }
}
