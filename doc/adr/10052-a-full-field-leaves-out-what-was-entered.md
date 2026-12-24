# 10052 — A full field leaves out what was entered, not what was there

Status: accepted. Session 3289. Review 2375's F03. Clauses: ISO 32000-2 §12.7.5.3, Table 231 bit 24, Table 232 `/MaxLen`.
Code: `crates/pdf-model/src/view/fields.rs` (`entered_at_most`, `accepted`), `appearance.rs` (`accepted_run`).

## Context

A window sends the whole value after each key. The model cut a value that was too long at its end. A character typed at the front of a full
field was therefore taken, and the field's last character disappeared.

## Decision

Table 231 says of bit 24: "Once the field is full, no further text shall be accepted for interactive form filling". The
text refused is the text being entered. **What was entered is the run by which the new value differs from the old one; the field takes as
much of the beginning of that run as fits, and keeps everything around it.** `/MaxLen` is held in the same way.

A field whose own file states too long a value takes nothing more, and lets a person delete. What was not taken is said, because a paste that
was cut looks like one that was not.

## What shows it

`crates/pdf-model/tests/max_len_model.rs`, `tests/variable_text.rs`.
