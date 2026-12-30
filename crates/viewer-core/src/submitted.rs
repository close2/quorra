//! What the submissions a document asked for hold in memory until each has ended.
//!
//! ISO 32000-2 §12.7.6.2's request is composed here and sent, or declined, by the host, which asks
//! the person first; until then the whole body waits. §12.6.2 makes `/Next` a sequence, so one click
//! may ask for hundreds of them, and a script's timer asks again on every tick with nobody clicking
//! at all. Each may hold the whole document (Table 240 bit 9). So the bound is on everything that
//! waits, whichever command composed it (ADR 10534).

use pdf_model::submission::Submission;

/// How much the submissions of one document that have not ended may hold before no further one is
/// composed: 64 MiB of request.
///
/// One alone is never declined for its size: it is the sum that a document multiplies.
const MAX_SUBMITTED_BYTES: usize = 64 << 20;

/// The submissions one document had composed that have not ended, by what each holds.
#[derive(Debug, Default)]
pub(crate) struct Submitted {
    /// Each one's size in memory.
    held: Vec<usize>,
    /// Whether the person was told that no more are composed, which is said once for as long as it
    /// is so.
    said: bool,
}

impl Submitted {
    /// What they hold together.
    fn bytes(&self) -> usize {
        self.held.iter().copied().fold(0, usize::saturating_add)
    }

    /// Whether no further submission is composed.
    pub(crate) fn is_full(&self) -> bool {
        self.bytes() >= MAX_SUBMITTED_BYTES
    }

    /// Why the submission `subject` names is not composed, where the person was not told yet.
    pub(crate) fn declined(&mut self, subject: &str) -> Option<String> {
        if std::mem::replace(&mut self.said, true) {
            return None;
        }
        Some(format!(
            "{subject} was not followed, and neither is every submission after it until one \
             before it has ended — {} wait to be sent or declined and hold {} byte(s), and past \
             {MAX_SUBMITTED_BYTES} no more is composed (ADR 10534)",
            self.held.len(),
            self.bytes()
        ))
    }

    /// `submission` was composed and goes to the host.
    pub(crate) fn composed(&mut self, submission: &Submission) {
        self.held.push(
            size_of::<Submission>()
                .saturating_add(submission.body.len())
                .saturating_add(submission.url.len()),
        );
    }

    /// A submission ended: it was answered, or came to nothing.
    ///
    /// An end names its document and not its submission, and answers come in any order, so the
    /// smallest is let go of: what is counted is then never less than what is held.
    pub(crate) fn ended(&mut self) {
        let smallest = (0..self.held.len()).min_by_key(|&index| self.held.get(index).copied());
        if let Some(index) = smallest {
            self.held.swap_remove(index);
            self.said = false;
        }
    }
}
