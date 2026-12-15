# 7591 — A typing keystroke's change is the change typed, and its selection the range replaced

Session 2923. Status: **accepted** and **built**. Supersedes ADR 1591 section 2's choice that a
typing keystroke's `event.change` is the whole new value and its selection the whole old value, and
amends ADR 1626's `Typed` for it. Answers review 2336's S03.
Context: ISO 32000-2 §12.6.3 (Table 199's `/K`); Adobe's *JavaScript for Acrobat API Reference* at
`ab3b42a7`, "event properties" (`change`, `selStart`, `selEnd`, `value`, `changeEx`, `fieldFull`).
Code: `crates/pdf-model/src/view/scripts.rs` (`Typed`, `edit_between`),
`view/scripts/keystroke.rs` (`keystroke_verdict`).
Tests: `crates/pdf-model/tests/calculated_and_typed_events.rs` (the S03 section).

## 1. The reading

The reference: `change` is "[a] string specifying the change in value that the user has just typed
… The change may take the form of an individual keystroke or a string of characters (for example,
if a paste into the field is performed)", and at Field/Keystroke `value` is "the text in the text
field before the keystroke is applied". ADR 1591 handed the whole new text as the change because a
host hands a whole value — a property of this program's interface, not of the reference — so
`event.change == ""` never saw a deletion and `event.value.length + event.change.length > 4`
refused the third digit typed into an empty field.

## 2. What is built

The host still hands a whole value; the edit is derived from the two texts. The longest common
prefix, then the longest common suffix of what follows it in each, give `selStart` and `selEnd` (the
range of the old text replaced) and the inserted run, on character boundaries. Where one edit could
be read at more than one place — one `a` typed into `aa` — it is placed after the common prefix:
the derivation is a choice there, and every placement yields the same text. A script's rewritten
`change` replaces that selection, so the field takes the old text with it merged in, as
`AFMergeChange` assembles it. A full field (ADR 1626) hands as `change` and selection the edit that
leaves what the field takes, and as `changeEx` the whole run the person tried to enter. The
library's one-call keystroke is handed the same event. A choice field keeps ADR 1786's whole option
text, since a pick replaces the whole value.
