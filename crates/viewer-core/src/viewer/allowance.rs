//! What one command's events may carry out of a document, in decoded bytes.
//!
//! The files a document holds reach a host as events, each with its bytes: an embedded file a click
//! extracts, a media clip an action plays, a movie a poster is cut from. Each stream is bounded by
//! [`Limits::max_stream_len`](pdf_syntax::Limits::max_stream_len), and the *entries* naming one are
//! not: thousands of them may name one stream, in one list a host receives only when it is whole.
//! So the list has one budget, that same bound, and nothing past it is decoded (ADRs 9600, 9604).

use std::collections::BTreeMap;
use std::sync::Arc;

use pdf_syntax::filter::Decoded;
use pdf_syntax::{Document, FilterRefusal, Stream, StreamRefusal};

use super::DocumentId;
use crate::event::Event;

/// What is left of the budget for the command being performed.
///
/// One for each open document, renewed when the command's events are complete. `Default` is an
/// allowance with nothing in it, which is what stands in a document's place while its own is lent.
#[derive(Debug, Default)]
pub(crate) struct Allowance {
    /// The whole budget: the document's own bound on one stream.
    limit: usize,
    /// How many bytes may still go.
    left: usize,
    /// Whether a file has been refused for want of what is left. The first ends the list: looking
    /// for smaller ones would decode up to the remainder once for each.
    ended: bool,
    /// Each stream asked for, by the address of its allocation, with its answer: the names that
    /// share one stream share one decode, whatever became of it. The stream is held so that its
    /// address stays its own.
    answers: BTreeMap<usize, (Arc<Stream>, Result<Decoded, StreamRefusal>)>,
}

/// Why [`Allowance::take`] gave no bytes.
#[derive(Debug, PartialEq)]
pub(crate) enum Untaken {
    /// The stream refused, for its own reason.
    Refused(StreamRefusal),
    /// The stream would pass what is left of the budget, or one before it did.
    Past,
}

impl Allowance {
    /// The budget of `document`, whole.
    pub(crate) fn of(document: &Document) -> Self {
        let limit = document.limits().max_stream_len;
        Self {
            limit,
            left: limit,
            ..Self::default()
        }
    }

    /// Makes the budget whole again and lets go of every decode it held.
    ///
    /// Asked after every command, the launch's included, so one that carried nothing out costs one
    /// comparison.
    pub(crate) fn renew(&mut self) {
        if self.answers.is_empty() {
            return;
        }
        *self = Self {
            limit: self.limit,
            left: self.limit,
            ..Self::default()
        };
    }

    /// The decoded data of `stream`, charged to what is left.
    ///
    /// A stream past the *whole* budget is refused in the words of its own bound, as it is
    /// wherever it is asked for alone, and ends nothing.
    pub(crate) fn take(
        &mut self,
        document: &Document,
        stream: &Arc<Stream>,
    ) -> Result<Decoded, Untaken> {
        if self.ended {
            return Err(Untaken::Past);
        }
        let left = self.left;
        let (_, answer) = self
            .answers
            .entry(Arc::as_ptr(stream).addr())
            .or_insert_with(|| (Arc::clone(stream), document.decoded_within(stream, left)));
        let past = match &*answer {
            Ok(whole) => whole.data.len() > left,
            // The remainder's bound and not the stream's own.
            Err(StreamRefusal::Filter {
                why: FilterRefusal::TooLarge { limit },
                ..
            }) => *limit < self.limit,
            Err(_) => false,
        };
        if past {
            self.ended = true;
            return Err(Untaken::Past);
        }
        let whole = answer.clone().map_err(Untaken::Refused)?;
        self.left = left.saturating_sub(whole.data.len());
        Ok(whole)
    }

    /// The end of a sentence about what was not handed over: the bound and why it stopped there.
    pub(crate) fn why(&self) -> String {
        format!(
            "one command hands over at most {} byte(s) of decoded data, this program's stream \
             budget, and that file would pass it",
            self.limit
        )
    }
}

/// The files of one list that a spent [`Allowance`] kept back, counted for the one sentence that
/// says so.
#[derive(Debug, Default)]
pub(crate) struct KeptBack {
    /// How many files the list has asked for.
    asked: usize,
    /// How many of them were kept back.
    kept: usize,
    /// The name of the first.
    first: Option<String>,
}

impl KeptBack {
    /// Counts one file asked for, kept back or not.
    pub(crate) fn count(&mut self, past: bool, name: impl FnOnce() -> String) {
        self.asked = self.asked.saturating_add(1);
        if past {
            self.kept = self.kept.saturating_add(1);
            self.first.get_or_insert_with(name);
        }
    }

    /// The sentence, where any file was kept back: `files` says what the list is of.
    pub(crate) fn said(
        &self,
        id: DocumentId,
        files: &str,
        allowance: &Allowance,
        events: &mut Vec<Event>,
    ) {
        let Some(first) = &self.first else {
            return;
        };
        events.push(Event::Reported {
            document: id,
            page: None,
            notes: vec![format!(
                "{} of the {} {files} were not handed over, from {first:?} on: {}",
                self.kept,
                self.asked,
                allowance.why()
            )],
        });
    }
}

#[cfg(test)]
mod tests;
