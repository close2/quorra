# 11581 — A key PDF 2.0 added is kept at part two, at the loss `later-construct`

Status: accepted, 2026-12-31; built in `lowering.rs`, `header.rs`, `config.rs` and `decision.rs`
(`Loss::LaterConstruct`). Supersedes decision 2 of ADR 2692 at part 2, and in ADRs 4718, 6869, 6870 and 6894
the refusal of what each did not restate. Follows ADR 7029. Clauses: ISO 19005-2 sections 5.1 and 6.1.2,
ISO 32000-1 Annex E, ISO 32000-2 §7.5.2. Tests: `tests/archive/later_constructs.rs`, `header.rs`.

## The problem

A PDF 2.0 file is written at PDF/A-2 under a PDF 1.7 header. What it holds past ISO 32000-1 is restated in the
older terms where they say the same: a namespace, a blend mode that is `Normal`, an output intent every page
shares. An annotation that multiplies, a page with an output intent of its own, black point compensation
switched on: nothing in PDF 1.7 says those, and one of them cost the document its file, or its pages their
content. A file whose header states a version nobody defined, 3.4, was refused before anything in it was read.

## What can be done, by what each costs

1. **Restate it** where PDF 1.7 has the words. Lossless, and what the earlier decisions did.
2. **Keep the key.** This viewer and every PDF 2.0 reader show the file as before. ISO 32000-1 does not forbid
   a key it does not define, and a reader passes over one it does not know, so a PDF 1.7 reader may paint that
   annotation or that colour otherwise.
3. **Take the key off.** Every reader then shows the poorer page, this one too.
4. **Draw the annotation's blending into the page.** The look stays in both kinds of reader and the
   annotation's marks leave it. Not built; it needs the page's own transparency group stated around it.
5. A picture of every page, or no file.

## Decision

The first where it holds, then the second, named: `[profile] later-construct = "discard"`. `as-shown` and
`at-least-a-scan` take it, because the window shows the same file. The other profiles refuse, because a
reader of the file's own stated version may show less than the source did and none of their sentences allows
that. `append-statement` is a configuration error, as for `associated-file-relationship`: no page lists them.

Only a *key* is kept. A value ISO 32000-1's own key does not admit, and an object of a kind it does not have,
stay refused by name: there the older standard states what the entry holds.

A header past 2.0 is read as 2.0 is. ISO 32000-2 §7.5.2 defines no such version, so the file claims nothing
this converter could look up; the survey reads what is there, and the history says what the header stated.
