# 9182 — A Type 1 program's negative `lenIV` is written as 4 over the same commands

Status: accepted and built. Session 3123. Amends ADR 8023's row for `issue7769` and ADR 7325's list of refused
departures. Built in `crates/pdf-font/src/type1_followed.rs` (`negative_len_iv`, `with_len_iv_given`). Clauses:
ISO 19005-2 section 6.2.11.2, ISO 19005-4 section 6.2.10.2, ISO 32000-2 §9.9's Table 124, Adobe Type 1 Font Format
(1990) sections 5.12, 7.3 and 2.4, cited and paraphrased (`doc/third-party-data.md`).

## Context

`issue7769.pdf`'s two programs state `/lenIV -1` over charstrings stored without encryption or leading bytes.
Sections 5.12 and 7.3 make `lenIV` the count of random bytes each charstring opens with before charstring
encryption; no edition gives a negative count a meaning, and the judge names it (`Fault::NegativeLenIv`). ADR 8023
refused it as "a count of no random bytes no edition defines".

## Decision

**A negative `lenIV` is written as 4, and every charstring and `Subrs` entry is stored behind four zero bytes under
section 7.3's encryption, its commands byte for byte.** `read-fonts`, like FreeType, reads a negative `lenIV` as
charstrings stored as they are; that is how this program draws the source, so the restated program runs the same
commands (section 2.4's `RD` counts each rewritten). Section 5.12 recommends 4, and section 7.3 places no restriction
on the initial bytes, so zeros are as good as any. Nothing is chosen that a reader sees: the restatement is judged
again and every glyph's name, advance and outline drawn from both programs, as ADR 7325 does for every answer.

## Consequences

No loss is named: the commands, outlines and advances are the source's. A program whose charstrings are read under
a `lenIV` that is not negative beside one that is keeps its departure.
