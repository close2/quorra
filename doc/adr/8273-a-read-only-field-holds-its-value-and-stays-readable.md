# 8273 — A read-only field holds its value and stays readable

Session 3008. Status: **accepted**, built in `crates/viewer-gtk/src/controls.rs` (`states_its_flags`, `entry`,
`editable_combo`, `combo`, `list`). Answers review 2393's H10 for GTK. Tests: `viewer-gtk` `controls::read_only::*`.

## Context

ISO 32000-2 §12.7.4.1, Table 227 bit 1: "If set, an interactive PDF processor shall not allow a user to change the
value of the field. Additionally, any associated widget annotations should not interact with the user; that is, they
should not respond to mouse clicks nor change their appearance in response to mouse motions." The control was made
insensitive, which also drew the producer's value in the theme's disabled style — an appearance neither sentence asks
for — and took it out of keyboard focus, keeping a screen reader that follows focus off it. Review 2393's H10 and the
round's brief read only the first sentence and asked for a selectable, copyable control; the second sentence's
"should" is against the pointer half of that, and the clause wins (principle 5).

## Decision

The control takes no pointer (`set_can_target(false)`), the second sentence, and keeps its look and its keyboard
focus. Against the keyboard each control holds its value its own way: a text control is not editable (focus, selection and copy remain); an
editable combo's entry is not editable and its list button is not offered; a toggle's click is refused and put back
by `viewer_host::toggling`, as it already was; a drop-down or list's selection is put back where it was, with
nothing sent. Bits 1 and 2 are stated to GTK's accessibility tree as `ReadOnly` and `Required`, where the tooltip
alone carried the second.

## Consequences

viewer-qt's `setEnabled(!read_only)` has the same shape and is left for a Qt round. A file-select field that is read
only offers no chooser.
