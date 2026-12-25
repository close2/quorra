# 10107 — A full field reads line breaks as a window does, and says every cut

Status: accepted. Session 3301. Review 3298's C02 and C06. Clauses: ISO 32000-2 §12.7.5.3, Table 231 bits 13 and 24, Table 232 `/MaxLen`.
Amends ADR 10052.
Code: `crates/pdf-model/src/view/scripts.rs` (`edit_between`, `read_as`), `view/fields.rs` (`cut_run`, `take_left_out`),
`view/scripts/keystroke.rs`.

## Context

ADR 10052 finds what was entered by comparing the new value with the old one. A file may spell a line break CR, or CR LF, and a
window's text control hands back LF. Every line break then differed, so the entered run went from the first break to the last, and a full
field of several lines lost text it held. A cut was said by the one caller that asked for it, so a window that did not ask cut in silence.

## Decision

- **Two values are compared as a text control reads them**: CR LF, CR and the two Unicode separators are one line break, and a no-break
  space is a space. Only the comparison reads them so. What the field takes is the window's spelling.
- `/MaxLen` counts the value the field then holds, since Table 232's limit is on "the field's text, in characters". That is the window's spelling,
  so a CR LF that came back as one LF leaves room for one character more; but a break never comes back longer than it was (ADR 10148).
- **The model writes down every cut where it makes it**, one a keystroke script rewrote the rest of included, and the core says it after the
  command. A replay makes the same cut again and says nothing, because the person was told when they typed.

## What shows it

`crates/pdf-model/tests/max_len_model.rs`, `crates/viewer-core/tests/field_commit.rs`.
