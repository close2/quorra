# 7654 — A calculation of either kind runs when a value changes, and typing changes none

Session 2931. Status: **accepted** and **built**. Supersedes ADR 1579's walk of `/CO` after every
keystroke, and amends ADR 1603's split that left one-call calculations at the keystroke and script
ones at the commit. Answers review 2336's S07.
Context: ISO 32000-2 §12.6.3 (Table 199's `/K`, `/V`, `/C`), §12.7.3 (Table 224's `/CO`); Adobe's
*JavaScript for Acrobat API Reference* at `ab3b42a7`, "Event type/name combinations".
Code: `crates/pdf-model/src/view/scripts/calculation.rs` (`recalculate_scripts`, the only walk),
`view/fields.rs` (`set_field`, `clear_field`, `import`), `view/scripts/commit.rs`
(`abandon_typing`, `refuse_commit`), `view/pages.rs`.
Tests: `crates/pdf-model/tests/calculation_order.rs` (the S07 section),
`crates/pdf-script/tests/hook.rs`
(`a_one_call_total_and_the_script_reading_it_move_together_at_the_commit`).

## 1. The reading

Table 199 runs `/K` "when the user modifies a character", `/V` "when the field's value is
changed", and `/C` "to recalculate the value of this field when that of another field changes".
`/V` and `/C` name one moment in the same words, and `/V` runs at the commit (ADR 1603): a character
typed is `/K`'s moment and changes no value yet. Table 224's `/CO` orders recalculation "when the
value of any field changes", the same change. The reference agrees: Field/Validate is "the first
event generated for a field after the value has been committed", and "[i]f the validate event is
successful, the next event triggered is the calculate event".

## 2. What is built

One walk, `recalculate_scripts`, runs every `/CO` entry's `/C` — one call of the library or a
script through the runner — at the same point, with `event.source` the field that changed. It runs
at a commit; at an entry that is whole when made (a clear, a button's state), which has no commit to
follow, with that field as the source; at a reset, an import, a template's values and a refused
commit put back, with no source. Typed text and a pick in a list are held for their commit and
calculate nothing. Abandoning the typing puts the value back and calculates nothing, since nothing
was calculated from it. With no runner, a script's `/C` is said at the walk, as before.

## 3. Cost

A total no longer moves under the typing. That early total was a value the commit's keystroke or
validate could still refuse, and it was out of step with every script calculation of the same form;
the reference's order is the commit's. The walk's per-keystroke cost is gone with it.
