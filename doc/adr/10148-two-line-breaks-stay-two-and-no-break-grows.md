# 10148 — Two line breaks stay two, and a break looked at does not grow

Status: accepted. Session 3310. Review 3308's C09, C10 and C11. Clauses: ISO 32000-2 §12.7.5.3, Table 232 `/MaxLen`; §12.6.3 Table 199 `/K`.
Amends ADR 10107.
Code: `crates/pdf-model/src/view/scripts.rs` (`Typed`, `joined`, `respelled`), `view/scripts/keystroke.rs`, `view/fields.rs`.

## Context

A field's keystroke script may rewrite what is entered, and the model then puts the text together from what stood before, the rewrite and what
stood after. Three things went wrong at the seams. A cut made before the script saw the change was not said. A CR before a rewrite that begins with
LF became one break where the person had made two. And a window that spells every break CR LF sent a full field back one character longer for each,
which no comparison counted as entered, so the field passed its own limit.

## Decision

- **A cut is said whether or not a script rewrote the rest**, once, where it is made.
- **Where a CR would come to stand before an LF that is another break, it is written LF.**
- **A break the field already has never becomes longer.** A CR LF sent for a one-character break is taken as LF. Every other
  spelling is taken as the window sends it, and a break the person enters is spelled as they entered it.

## What shows it

`crates/pdf-model/tests/max_len_model.rs`.
