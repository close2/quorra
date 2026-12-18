# 8509 — The free text editor answers into the document it was put up for

Session 3038. Status: **accepted**, built in `crates/viewer-gtk/src/host/annotating.rs` (`Host::free_text_typed`).
Answers review 2473's W02 for the GTK window. Test: `viewer-gtk` `host::chrome_tests::a_free_text_accepted_after_the_focus_moved_is_refused_and_edits_neither`.

## Context

The GTK free text editor's OK closure held only the annotation's object number, and `Edit::SetFreeText` edits the
document in front. GTK's arrivals open from an idle source, which a modal dialogue does not stop, so a file dropped
or arriving while the editor was up took the front. The text the reader typed then reached the second document's log
under the first document's object number, marked it unsaved, and never reached the annotation the reader drew.

## Decision

The closure keeps the `DocumentId` in front when the editor is put up. The text goes in only while that document is
still in front. Otherwise the window refuses by name ("it was typed for <label>, which is no longer in front") and
neither document's log is touched. Bringing the first document back to the front would move the window under the
reader's hands; refusing keeps the rule ADR 8416 states for questions, one answer to one subject.

## Consequences

- The fresh copy chooser's half of W02 was ADR 8417's (`WindowState::fresh_copy_for`); the GTK window's chooser
  already answers into the document the offer named.
- Left: the Qt window's `Host::free_text` and the `<name>` placeholder in `viewer_host::saving::fresh_copy_question`,
  whose callers include the confined GTK window and the C ABI, both another lane's files at the time.
