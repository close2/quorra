# 3027 — `DeviceCMYK` with no intent is the ICC route, and Pol.pdf's digit names are refused

2026-12-17, `pdf-viewer-lane4`, `round-3027` (`main` at e3d49648c), an archive round (lane 4). ADR 8421.

- **Premises.** Both `doc/todo/72` section 3 items about Pol.pdf were written beside ADR 1942, and
  later rounds answered most of them. Pol.pdf itself is no longer on this machine, so every check
  below uses a fixture built in its shape.
- **Item 1, the `DefaultCMYK` sentence: no longer holds.** ADR 4065 gives part 2 the inks'
  `ICCBased` default (a statement, within a level) or the shipped press as `press-assumed`. The
  §10.4.2.5 `DeviceN` default is written only where neither can be, and is then the loss
  `cmyk-by-formula`, whose sentence states the move. The renderer half is right: §10.3.2 "should
  establish CIE-based colour specifications for device colour spaces", and §10.4.2.1 places
  §10.4.2.2–5 below §10.3 as "crude approximations". No pixel moves, raster_golden is untouched, and
  no Q is filed (ADR 8421).
- **One false sentence remained.** `Loss::PressAssumed::describe` gave part 4's reason ("ISO 19005-4
  licenses DeviceCMYK there only through a device independent DefaultCMYK"). Since ADR 4065 the loss
  is also taken at part 2. It now gives both parts' reasons. Test: `press_assumed.rs`
  `at_part_two_the_assumed_press_says_why_part_two_takes_it`, which failed on the old sentence with
  `decision.rs` reverted and passes on the new one.
- **Item 2, Pol.pdf at 2u: holds, and stays refused (ADR 5974).** Annex D gives the digit glyphs
  the names `zero` to `seven`. `/0` to `/7` are names the producer gave its glyph procedures, so
  §9.10.2 derives nothing from them. Test: `archive.rs`
  `a_type_three_fonts_digit_names_state_no_character_and_the_row_is_refused_by_name`: no
  `/ToUnicode`, `/Differences [48 /0 /1]`. 2u is refused with `NAME_NOT_LISTED`, and 2b converts as
  the control. The only route left is a fifth scope amendment extending the photograph to such a
  font. That is the owner's to propose, so no Q is filed. **At 4:** ADR 2747 already writes the
  inks' default beside the RGB intent (`assumed_inks_default.rs`).
- **Documents moved:** none. The renderer is unchanged, and the converter's change is one loss's
  wording. veraPDF passes both new fixtures' outputs (2b).
- Ledger §9.10.2 and §10.4.2.5: one test each, implemented → implemented. Teaching: pdfa *The whole
  walk* and *Stage 2* re-read whole with no correction, then stamped. Audit files: none.
  `doc/todo/72` section 3's two bullets now say what is.
- Left: Pol.pdf at 2u needs an amendment, or the producer's `/ToUnicode`.

**Gates.** `final.sh` over `pdf-archive-convert` and its 14 reverse dependencies: fmt, clippy, bins,
windows, nextest (3 657 passed, 45 skipped), audit-diff (failed 0, expected 0), doc, gates bins and
`archive_corpus` each 0. conformance 100, 558 of 559, on this paragraph alone while it was pending;
rerun after it was filled in. The start and end stamps are equal (e917803c1cb68962).
