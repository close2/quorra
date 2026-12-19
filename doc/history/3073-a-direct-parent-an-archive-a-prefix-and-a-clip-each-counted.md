# 3073 — A direct parent, an archive, a prefix and a clip, each counted

2026-12-19, `pdf-viewer-lane6`, branch `round-3073` on `main` `c52a84aea`. ADR 8837 (renumbered from 8781, which the owner took on main) and ADRs 8782 to 8784 (8785 to
8788 unused); no question. Lane 6, audit queue Q053's B10 and B13, Q054's D07, R14, G05 and G07.

- **2496-B10** (ADR 8837): answered as stated, and fixed where it still held. Round 2715 built the
  memo (ADR 5925), which is keyed by an indirect `/Parent`. Table 226 also lets `/Parent` be written
  in place, around one shared `/Kids` reference. 20 000 such widgets: killed past the 10 s processor
  bound before, 1.2 s after. The memo is now also filed under the `/Kids` array.
- **2496-B13**: no longer held. Round 2739 prices the matched values before they are copied (ADR 6119,
  `fields_of_one_name_matched_to_many_widgets_are_priced_before_they_are_copied`).
- **2497-D07**: no longer held. ADR 4415 retired the copy half; ADR 6118 built the R01 half (one walk
  allowance of array entries) and ADR 7133 its field-name bytes, each with a counted `hostile_walks` test.
- **2499-G05** (ADR 8782): held. `absorb` files items under (signed bytes, signature) and asks the
  derived equality only within an entry. 1 024 held and 256 archived lists of one length: 294 785
  equalities before (planted), 1 after.
- **2499-G07** (ADR 8783): held. Prefixes map to stacks of bindings, and an element's close pops its
  own. 4 096 prefixes and 4 097 elements read 16 789 506 bindings before (planted), 4 097 after. A
  test covers shadowing, a default undeclared with `xmlns=""`, and an outer binding's return.
- **2498-R14** (ADR 8784): Q01 and Q02 were built in outline bytes by ADR 5607, which asks every 64
  glyphs. That allowed 64 outlines between asks. A show now also asks after each mebibyte of clip
  growth. A 60 000-segment TrueType glyph, 256 codes in mode 7, 32 MiB bound: the refusal's charge
  passed the bound by 72 290 860 bytes before (planted) and by 47 248 after.
- **Callgrind**, `callgrind_interpret`, `RAYON_NUM_THREADS=1`, HEAD against this tree: ISO 32000-2
  page 101 (text) 1 416 631 472 to 1 418 239 903 Ir (+0.114%, the per-glyph clip test);
  `file_pdfjs_form.pdf` page 1 (form) 4 476 703 to 4 475 507 (−0.03%; the memo runs only on a replaced value).
- **Ledger**: §§12.7.5.2.4, 9.3.6 and 12.8.3.3.2 stay `implemented`, and each gains its new test.
  Owner audit files: none. **Left of Q053/Q054**: none.

**Habit.** Before taking a finding's "IN" as open, read its ADR trail. Four of the six were closed
or half-closed, and their queue evidence lines predated the fixes. **Teaching**: twelve stages re-read
whole and stamped; the signature walk's stage 3 now says how `absorb` joins the archive to the store.

**Gates.** `final.sh` (`-p` pdf-model, pdf-signature and their 31 reverse dependencies; fuzz; pdf-model's
corpus, raster_golden and drawn_while_read; audit-diff), run on the final source with both stamps equal:
fmt 0, clippy 0, bins 0, Windows lint 0, nextest 100 (10250 of 10251), audit_diff 0, doc 0, conf 100
(this paragraph's placeholder), fuzz 0, corpus 0, raster_golden 0, drawn_while_read 0. The one nextest
failure, `viewer-confined` `scripts::a_script_s_beep_and_console_cross_as_the_in_process_viewer_raises_them`
(the in-process side saw no events), is in code this round does not reach and passed 3 of 3 alone.
Conformance alone was rerun on this record: exit 0 (563 of 563).
