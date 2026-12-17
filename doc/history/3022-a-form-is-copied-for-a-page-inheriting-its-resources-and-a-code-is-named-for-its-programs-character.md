# 3022 — A form is copied for a page inheriting its resources, and a code is named for its program's character

2026-12-17, `pdf-viewer-lane4`, `round-3022` (`main` at 77afe3a6e), a normal round (lane 4). ADRs
8381, 8382.

- **CI's miri job.** `pdf-syntax`'s `file::tests::a_window_of_white_space_moves_past_the_run_instead_of_growing_over_it`
  calls `mkdir` and now carries its neighbours' `cfg_attr(miri, ignore = …)`. Miri over `file::`: 6 passed, 6 ignored.
- **ADR 8381, item 1.** `sites::page_resources` is prepared before `reader_resources::assign` and
  handed to it. A page inheriting a direct dictionary from a page tree node, which section 6.2.2's
  rewrite writes its own copy of (TechNote 0010 A003), holds a form's copy in that copy:
  `Place::OwnResources` on the page, as in ADR 8310. §7.7.3.4 makes the copy the dictionary in
  force. The node's dictionary is left as it is, and no other page is flattened. Without such a copy
  the refusal stands. Test: one page writing its own dictionary and two inheriting from nodes of
  their own, drawn before and after at 2b and 4, mark for mark.
- **ADR 8382, item 2.** Where the `/ToUnicode` maps a code but states several characters for it,
  or one the Adobe Glyph List does not name, the code is named for the lowest listed character the
  program's own (3, 1) subtable maps to the drawn glyph (§9.6.5.4's route; never glyph 0). The text
  stays the `/ToUnicode`'s (§9.10.2's first method), and which character is recorded as a choice.
  Refused still: a code the `/ToUnicode` does not map, whose text the new name would then give, and
  a glyph no listed character reaches. The restated `cmap` is tried next, and no loss is added. Test:
  Liberation Sans's `uniFB01` under `/ToUnicode` "fi" is named `fi`; glyph, program and text are
  unchanged. ADR 8309's U+E000 fixture drew the "A" glyph, which a listed character now names, so its
  test pins the limit with `uniF004` as `…whose_glyph_no_listed_character_reaches_is_restated_in_the_program`.
- **Census.** An instrumented copy ran `archive_corpus`'s walk (pdf.js, `doc/corpora`, veraPDF). No
  page took the inherited copy, and no form was refused for differing pages. The names' fallback was
  reached by 9 documents and answered none: pdf.js `issue13211`, `issue14117`, `issue5501` and
  `issue6127`, and veraPDF's 6-2-11-4-1-t02-fail-c, 6-2-11-6-t02-fail-d and 6-2-11-8-t01-fail-b with
  their part 4 twins. `archive_corpus`'s listing equals round 3016's, so 0 documents move. veraPDF
  passes the three new fixture outputs (2b, 2b, 4) and the three it passed before.
- Ledger §7.8.3, §9.6.5.4: tests and notes, implemented → implemented. Teaching: pdfa *The whole
  walk*, *Stages 1, 2, 3, 5* and the page walk's *Stage 1*, re-read whole with no correction, then
  stamped. Audit files: none. `doc/todo/72` items 5 and 8, `pdfa-remedies.md` and
  `pdfa-blocking-issues.md` updated.
- Left: an inheriting page given no copy (none known); an unmapped or unreached code the restatement refuses.

**Gates.** `final.sh`: fmt, clippy, bins, windows, fuzz, nextest (11 838 passed), audit-diff (failed 0,
expected 0), doc, gates bins, `pdf-model` corpus, raster_golden, both archive corpora: each 0.
drawn_while_read 101 on `bug1771477` alone, the intermittent rounds 2889 and 2913 saw; rerun alone, 0.
conformance 100, 558 of 559, on this paragraph alone while it was pending; rerun after it. The stamps
differ (a9ad09f8ceaf9a26, ee8ed1baaac5f09c) because the census lines were written during the run.
