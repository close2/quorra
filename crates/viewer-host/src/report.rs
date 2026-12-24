//! When a host asks the document what it says about itself.
//!
//! `viewer_core::Command::Report` answers clauses about the *file* rather than about any
//! page — §12.11's requirements, §12.8's signatures, §7.11.4's embedded files, §14.13.2's
//! associated files that are not embedded, §7.5's rebuilt cross-reference table, Annex I's
//! version, Annex K's XFA form, §14.8.6.2's namespaces and §14.8.6.3's unenclosed `MathML`. The core used to say them
//! as part of opening the document and no longer does, because §12.8.1's byte range digest reads
//! and hashes the signed part of the file and `CLAUDE.md` principle 2 keeps off a launch
//! "\[a]nything not needed to show page one".
//!
//! **So the asking is a host's, and *when* is the only decision in it.** Once the reader has
//! their page: every host here acknowledges the frame it has just presented, and that is the
//! moment. Asking earlier would move the same work back in front of the first page while hiding
//! it from `crates/viewer-ui/tests/launch_path.rs`, which measures `Command::Open` — a gate
//! green and a program no faster, which is the worst of the four outcomes.
//!
//! One small state machine here rather than four fields in four hosts, for `password::Asking`'s
//! reason: the rule is the same in all of them and a host that forgot it would go quietly silent
//! about a signature. ADR 1044.

/// What a document is asked for once a frame of it is on the screen, in the order every host sends
/// it: what the file says about itself, then RFC 0008 section 6.5's open sequence, at the same
/// moment and for the same reason — after the first present, never in front of it (ADR 1602).
///
/// Both commands are about the focused document, so a host sends them only while the document
/// whose [`Due`] it took is the one in front. **Two moments reach that**, and a host needs both:
/// the viewer answered for a page of the document in front, and the window put on its screen a
/// frame the viewer already held — a tab brought to the front whose page was drawn while it was
/// behind is the second and never the first (ADR 2544).
#[must_use]
pub const fn owed() -> [viewer_core::Command; 2] {
    [
        viewer_core::Command::Report,
        viewer_core::Command::Presented,
    ]
}

/// How far a document's report has come.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Stands {
    /// No document has opened, so none was asked for.
    #[default]
    Unopened,
    /// It is owed.
    Owed,
    /// It was asked for, at a frame.
    Asked,
}

/// Whether the document that is open still owes its report.
///
/// What it does not tell is whether an answer came: a report asked for and not answered when its
/// viewer ends is said to be missing by [`crate::kept_edits::KeptEdits::worker_died`], which knows
/// what each exchange carried (ADR 9994).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Due {
    /// How far it has come.
    stands: Stands,
    /// Whether the document now opening was shown before, in a viewer that has ended.
    again: bool,
}

impl Due {
    /// A document opened, so its report is owed.
    ///
    /// Every document, rather than the first: Annex O's `ef` and §12.6.4.4's embedded go-to both
    /// put a second document in front of the reader without restarting the program, and what the
    /// *new* file says about itself is a different set of sentences.
    /// Except one that opens again in the viewer that replaces an ended one
    /// ([`Self::reopening`]): it is the same file, and its report was asked for.
    pub const fn opened(&mut self) {
        if !self.again {
            self.stands = Stands::Owed;
        }
    }

    /// A viewer has ended and another opens the document, which is the `same` one. Answers
    /// whether the ended one had been told of its first frame, for
    /// [`crate::kept_edits::KeptEdits::reopened`]: nothing is then owed at the next.
    ///
    /// Not where the ended viewer never opened it: it was then told nothing.
    pub const fn reopening(&mut self, same: bool) -> bool {
        self.again = same && matches!(self.stands, Stands::Asked);
        self.again
    }

    /// Whether the report is still owed, without taking it: a host that asks from its main loop
    /// rather than from inside the paint that found a frame takes it there, where the document in
    /// front can be checked again.
    #[must_use]
    pub const fn is_owed(&self) -> bool {
        matches!(self.stands, Stands::Owed)
    }

    /// A frame has been presented; whether this is the moment to ask.
    ///
    /// True exactly once per opened document: the report does not change while a document is
    /// open — it is a function of an immutable file — so a host that asked on every frame would
    /// print the same sentences at every scroll.
    pub const fn after_a_frame(&mut self) -> bool {
        let owed = self.is_owed();
        if owed {
            self.stands = Stands::Asked;
        }
        self.again = false;
        owed
    }
}

#[cfg(test)]
mod tests {
    use super::Due;

    /// **A document no viewer has opened was told nothing**, so where the first viewer ends before
    /// the document opened, the next is owed its report (ADR 9994).
    #[test]
    fn a_viewer_that_ended_before_the_document_opened_was_told_nothing() {
        let mut due = Due::default();
        assert!(!due.reopening(true));
        due.opened();
        assert!(due.after_a_frame());
        assert!(!due.after_a_frame(), "once");
        assert!(due.reopening(true), "and this one was");
        due.opened();
        assert!(!due.after_a_frame());
        assert!(!due.reopening(false), "another document was not");
        due.opened();
        assert!(due.after_a_frame());
    }
}
