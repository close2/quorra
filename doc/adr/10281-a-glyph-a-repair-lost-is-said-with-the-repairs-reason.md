# 10281 — A glyph a repair lost is said with the repair's reason

Status: accepted, 2026-12-26. Context: ISO 32000-2 §9.10.2 and §9.6.4; ADRs 0808, 2586, 10223; review 3340, finding C05. Code:
`crates/pdf-model/src/content/text/show.rs`, `content/text/accounts.rs`. Tests:
`crates/pdf-model/tests/unreadable_glyphs_are_said.rs`.

## The question

A CFF whose Font DICTs cannot be read is drawn against an empty one, and a glyph that calls a subroutine the lost DICT held is not drawn (ADR
0808). The page says so with that reason. Where the glyph's code reads as a space, or stands in a Type 3 glyph description, ADR 10223's arm
took it first and said that the evaluator refuses a malformed program. That names the wrong fault, and counts the code as a refusal.

The review expected such a page to say nothing. A test showed that it spoke, for the wrong reason: drawing the glyph fails, which is a
refusal too.

## Decision

The repair is asked before the refusal in this arm, as it is for a code that reads as a mark. The question is a look into an `Option` that is
`None` for every font that needed no repair.
