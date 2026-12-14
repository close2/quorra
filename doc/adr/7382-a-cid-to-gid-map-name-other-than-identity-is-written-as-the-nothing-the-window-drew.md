# 7382 — A `/CIDToGIDMap` name other than `Identity` is written as the nothing the window drew

Session 2897. Status: **accepted** and built, by the owner's answer `doc/questions/A2370` (option (b)).
Context: ADR 7157 (an absent entry written as read), ADR 2830 (a composite font drawn as nothing written
drawing that nothing), ADR 2870 (a refused font is no unreadable program), ADR 1094 (a font drawn from
its widths alone), ADR 2636 (`CutProgram`).
Clauses: ISO 32000-2 §9.7.4.2 (Table 115), §9.9; ISO 19005-2 section 6.2.11.3.2, ISO 19005-4 section
6.2.10.3.2 (paraphrased, ADR 0187).
Code: `crates/pdf-archive-convert/src/fonts.rs` (`refused_map`, `CutProgram::refused_map`,
`Substitutes::refused_maps`, `embed_pass`), `src/fonts/machine_cid.rs` (`drawn_as_nothing`'s loss),
`src/sites.rs` (`CidToGidSites::refused`, `losses`, `history`, `names_a_refused_map`),
`src/prepare.rs`, `src/lib.rs`, `src/decision.rs` (`Loss::RefusedMapAsDrawn`), `src/decision/fonts.rs`,
`src/rewrite/values.rs`, `src/report.rs`, `src/statement/fonts.rs`; the three shipped profiles.
Tests: `tests/archive/cid_to_gid_as_read.rs`'s
`a_stated_name_other_than_identity_is_written_as_the_nothing_the_window_drew`,
`without_the_grant_a_stated_name_other_than_identity_waits_on_the_loss` and
`the_producers_refused_value_is_named_in_the_files_own_history`.

## Context

Table 115: "If the value of CIDToGIDMap is a name, it shall be Identity". The standard says nothing of
what a reader does with any other name. This reader refuses the font (`pdf_font::composite`), which is
not an unreadable program (ADR 2870), so the text is drawn from the widths alone and marks nothing (ADR
1094). Q2370 found four veraPDF witnesses refused for it (`/NoIdentity`, `/identity`, and the empty name
twice). The owner chose (b): write what the window shows.

## Decision

1. **The program is dropped as ADR 2636 drops a cut one.** `cut_program` names a Type 0 font over a
   `CIDFontType2` whose map is a name other than `Identity`, whose program is whole (neither stopping
   short nor unparsed), which `LoadedFont::load` refuses, and which the window draws from its widths
   alone. Its `CutProgram` carries the producer's value (`refused_map`), so the type is no longer `Copy`.
2. **ADR 2830's route writes it.** `machine_cid::drawn_as_nothing` embeds the shipped face with every
   shown CID sent to an empty glyph at its width, reached by a map stream that takes the place of the
   producer's name, and proves it draws what the window drew. The loss is `refused-map-as-drawn`, not
   `unreadable-program`: the program was readable.
3. **The row answers only what the substitution wrote.** The preparation asks for the substitution when
   `fonts/cid-to-gid-map-present` names such a font, and runs it before the row's sites. `cid_to_gid_maps`
   accepts a stated name only for a `CIDFont` in `Substitutes::refused_maps`; another stated value keeps
   the refusal, and a refused substitution's reason is the row's. The decision costs `refused-map-as-drawn`
   (beside `cid-to-gid-map-as-read` only where an absent entry was also written), and once authorised it
   asks for `substitute-font-program`, as `page-as-image` does.
4. **The value is named twice.** The report's font entry and the substitution's history sentence give
   `CutProgram::describe`'s clause with the value; the row's own `xmpMM:History` sentence names each font
   and its value (`7 0 R stating /NoIdentity`). The JSON report gains `cut_program.refused_map`.
5. **The three shipped profiles grant it** through the row's site, as they grant `cid-to-gid-map-as-read`:
   no mark changes.

## Consequences

The four witnesses convert under `as-shown` and `as-if-printed` (and `fail-c` at part 4 under
`state-every-loss`); veraPDF passes all eight outputs, and page 1 renders byte-identical to the source.
The producer's glyphs leave the archive: a reader that read `/identity` as meant drew the heading, and
the archive no longer can. A name inside a `CIDFont` written directly in another object, a font the
window draws from a substitute, and a `CIDFontType0` stay refused.
