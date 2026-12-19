# 3064 — A refused font's text, a bead's page, and the rest of Q092

2026-12-19, `pdf-viewer-lane5`, `round-3064` (`main` at a3c7f0831), an audit round (lane 5, Q092's remainder). ADRs 8709–8714.

- **2368-X11 fixed (ADR 8709, amending 1094).** A refused font advanced the pen and read nothing back, even where its
  `/ToUnicode` named every code. `LoadedFont::metrics_only` now keeps `/ToUnicode` and the registered collection, and
  `Type3Font::metrics_only` keeps `/ToUnicode`. The refused path reads each code back and places its quadrilateral where
  `/W` puts it; it paints nothing. §9.10.2's second method and the closing permission stay declined. Tests
  `a_refused_composite_font_reads_back_what_its_to_unicode_states` and `a_refused_font_is_read_back_and_placed_where_its_widths_say`.
- **2363-W03 fixed (ADR 8710).** A page walk followed a bead's `/N` and `/V` into other pages' beads, so they were filed
  as shared. `Boundaries::stops` now stops at a bead whose `/P` names another page (§F.3.10). Test `a_bead_is_placed_with_the_page_that_holds_it`.
- **2363-W04 fixed (ADR 8711).** The outline's walk claimed an orphan `/Dest` page and its whole closure. It now stops
  at any page object, and that page falls to part 9's closing run. Test `an_outline_destination_outside_the_tree_is_not_the_outline_s`.
- **2364-D14 answered (ADR 8714).** The crates.io archives were read against the fork's five commits. Upstream carries
  only the extended template. `hayro-jpeg2000` 0.6.0 has neither deep-integer commit, so `deny.toml`'s condition is
  unmet and no dependency changed.
- **2367-E04 answered (ADR 8712).** Table 178 says `/BS` and `/LE` are both "used in drawing the line". So the endings
  take the dash by the clause. The drawing is unchanged and `draw_endings` now says why.
- **2367-E05 held for Q2564 (ADR 8713, proposed).** Laying FreeText text out in `/RD`'s rectangle less the border's
  thickness, as a widget's is, moves `raster_golden`'s `poppler-395-0-fuzzed.pdf` p1 (two bordered FreeTexts). By the
  brief's rule the digest is not taken: the patch is in `doc/questions/Q2564` and the tree draws as before.
- **2367-E08 fixed.** Tests added in `appearance::markup_tests`: a quarter-turned quad in both orders, a slanted quad,
  and a highlight's written stream. The owner's `text_markup_orientation_audit` already held the rotated
  counterclockwise case. `file_attachment_icon_audit.rs` is the owner's and was not edited.
- Each fix's test failed with its change disabled or before it. Ledger: §9.10.2, §F.3.10, §12.5.6.7 and §12.5.6.10
  stay `implemented`, with tests and notes added; no row moved. Audit files: none edited. Q092 holds E05 alone,
  behind Q2564.

**Gates.** `final.sh` over `pdf-syntax`, `pdf-font`, `pdf-model`, their 37 reverse dependencies and `conformance`, stamp `a3c7f0831 41f15707e7c2d68e`: fmt 0, clippy `-D warnings --all-targets` 0, worker bins 0, Windows lint 0, rustdoc `-D warnings --document-private-items` of the three crates 0, `corpus` 0, `drawn_while_read` 0, and `raster_golden` 0 (held 974, moved 0: with E05 held out the tree draws as before). Nextest `--lib --bins --tests` exited 100 with 3 failures in 12 548 tests, none in `expected-failures-current.json` (`audit_diff` 0, its manifest empty and unchanged): `pdf-transform linearize every_object_the_first_page_needs_lies_before_the_end_of_the_first_page` walked a first-page bead's `/N` into page two's bead, which ADR 8710 now places with page two, so the test names that bead as placed elsewhere beside the threads it already skips; the ledger check wanted the five new test citations without their module names; and this record's placeholder. Each fixed in the test, the ledger and this paragraph, after the run: `pdf-transform --test linearize` 19 of 19, `pdf-syntax --lib` 188 of 188, clippy `-D warnings` of `pdf-transform` 0, fmt 0, and `conformance` rerun alone on the record 563 of 563. No fuzz run: no public type changed. The stamp before the fix is not the stamp after it; the merge's recheck is `final.sh` again.
