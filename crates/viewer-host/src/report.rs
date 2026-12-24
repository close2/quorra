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

/// Whether the document that is open still owes its report.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Due {
    /// Whether it is owed.
    owed: bool,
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
    /// ([`Self::reopening`]): it is the same file, and its report was read.
    pub const fn opened(&mut self) {
        if !self.again {
            self.owed = true;
        }
    }

    /// A viewer has ended and another opens the document, which is the `same` file. Answers
    /// whether the ended one had been told of its first frame, for
    /// [`crate::kept_edits::KeptEdits::reopened`]: nothing is then owed at the next.
    pub const fn reopening(&mut self, same: bool) -> bool {
        self.again = same && !self.owed;
        self.again
    }

    /// Whether the report is still owed, without taking it: a host that asks from its main loop
    /// rather than from inside the paint that found a frame takes it there, where the document in
    /// front can be checked again.
    #[must_use]
    pub const fn is_owed(&self) -> bool {
        self.owed
    }

    /// A frame has been presented; whether this is the moment to ask.
    ///
    /// True exactly once per opened document: the report does not change while a document is
    /// open — it is a function of an immutable file — so a host that asked on every frame would
    /// print the same sentences at every scroll.
    pub const fn after_a_frame(&mut self) -> bool {
        let owed = self.owed;
        self.owed = false;
        self.again = false;
        owed
    }
}
