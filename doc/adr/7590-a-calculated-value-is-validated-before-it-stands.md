# 7590 — A calculated value is validated before it stands

Session 2923. Status: **accepted** and **built**. Amends ADR 1603 section 1 and RFC 0008 section
6.5 step 5, which listed `/K`, `/V`, `/C`, `/F` with no `/V` after `/C`. Answers review 2336's S02.
Context: ISO 32000-2 §12.6.3 (Table 199's `/V` and `/C`), §12.7.3 (Table 224's `/CO`); Adobe's
*JavaScript for Acrobat API Reference* at `ab3b42a7`, "Event type/name combinations".
Code: `crates/pdf-model/src/view/scripts/calculation.rs` (`set_calculated`, `calculated_refusal`),
`view/scripts/commit.rs` (`shown_before`, `hold_before`), `view/scripts/events.rs` (a late
calculation, a late refusal).
Tests: `crates/pdf-model/tests/calculated_and_typed_events.rs`
(`a_calculated_value_outside_its_range_is_not_taken`, `a_validate_script_judges_the_calculated_value`).

## 1. The reading

Table 199 performs `/V` "when the field's value is changed", and nothing in the row restricts the
change to a person's; a calculation changes it. The reference's Field/Calculate entry says the
recalculated fields "may in turn generate additional Field/Validate, Field/Blur, and Field/Focus
events". RFC 0008 section 6.5 read the order off the "Form event processing" diagram and did not
take that sentence, and no ADR stated the omission as a choice. So a total whose `/V` is
`AFRange_Validate(true, 0, true, 100)` showed and saved 250.

## 2. What is built

Wherever a calculation — one call of the library, a script, or a late one answered after a
question — produces a value that differs from what the field shows, `set_calculated` runs the
calculated field's own `/V` on it first: a one-call `/V` as Tier 0 runs it, any other script
through the runner with `event.value` the calculated value and `willCommit` true. A refusal leaves
the field as it was, as a refused commit does, and a sentence names it: *Total: … so the calculated
value "250" was not taken and the field keeps what it showed*. As at a commit, a value the validate
script writes into `event.value` is not taken. A validation that waits on a person's answer keeps
what the field showed, so a late refusal puts it back through the path a commit's uses.

## 3. Cost, stated

A one-call calculation runs per keystroke (ADR 1579), so a field it calculates is validated per
keystroke too, a script `/V` through the runner included. The calculation itself already ran there;
validating its value where it is produced is what the reference orders, and S07's question of
whether one-call calculations should wait for the commit is its own finding.
