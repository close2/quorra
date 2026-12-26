# 10320 — A change the worker has not answered is unsaved work

Status: accepted, 2026-12-26. Review 3320's C02 in the two confined windows. Amends ADR 9568.
Code: `crates/viewer-host/src/unsaved.rs` (`Edits::closed`), `kept_edits.rs` (`a_change_is_out`); `closing_said` in `quorra-confined`'s
`window.rs`; `closes` in `viewer-gtk/src/confined.rs`.
Tests: `quorra-confined/keyboard_tests.rs`, `viewer-gtk/src/confined/tests/losing.rs`.

A confined window says at a close that unsaved changes go with it (ADR 9568). It knew of them by the mark, and the worker raises the mark in
its answer. A letter typed and the window closed at once, or an edit held behind a slow page, had no answer yet, and the window closed without a word.

**A close now counts a change that is out with the worker, and one held behind it, as unsaved.** Where the change then turns out to be refused, the
window has said one sentence too many, which is the cheaper mistake.

The mark in the title still follows the worker's word. A close still says and does not ask (ADRs 9568, 10054).
