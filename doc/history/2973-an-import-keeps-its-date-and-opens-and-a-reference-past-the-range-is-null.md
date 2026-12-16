# 2973 — An import keeps its date and opens, and a reference past the range is null

An audit round, lane 6: queue Q040, review 2379's N03, N04 and N05 (annotation authoring) and
review 2383's K01 and K02 (the lexer and objects). All five still held on main; four are fixed and
N05 is planned, which was its own fix.

- **N03** (ADR 7989): `write_additions` stamped Table 166's `/M` on an import's annotations too.
  `Added::retyped` marks an added annotation a person retyped, and the stamp is written on what a
  person made or changed. Test `a_save_keeps_an_imported_comments_own_modification_date_until_a_person_retypes_it`.
- **N04** (ADR 7990): an imported note was drawn but had no window and took no press. `popups` and
  `annotation_at` read the page's additions after its `/Annots` (`ViewState::seen_on`), and
  `popup.rs::Seen` follows `/Popup`, `/Parent` and `/IRT` through the additions before the file;
  `retyped_by` and `retypable` take the view (two `viewer-core` callers), `popup_in_view` serves
  `Open::toggle_popup`, and `set_note_text` retypes an added note. Test
  `an_imported_note_opens_takes_a_press_and_is_retyped_before_any_save`.
- **N05** (ADR 7991): the five verbs planned in `doc/todo/33` section 4, in order, each a §7.5.6
  update. §12.5.6.3's "The T entry ... shall specify the user" makes the state reply refused out
  loud where no author is set. None built.
- **K01** (ADR 7992): `[` or `<<` where a key belongs is read as the value it opens and dropped,
  `syntax/key-not-a-name` logged; a stray value that does not read ends the body (ADR 0787). Tests
  `a_value_where_a_key_belongs_is_skipped_whole`, `a_stray_value_that_does_not_read_refuses_the_dictionary`.
- **K02** (ADR 7993): `N G R` past §7.5.4's 65,535 or past `u32` is §7.3.10's null, not the integer
  `N`; `syntax/reference-out-of-range` logged. Test
  `a_reference_past_the_range_reads_as_null_and_not_as_its_object_number`.
- Ledger rows §7.3.7, §7.3.10, §7.5.4, §12.5.6.14 `implemented` and §12.5.2 `departed`, unchanged.

**Gates.** `final.sh` on the final source (stamps equal at start and end), the -p set pdf-syntax
and every reverse dependency: fmt 0, clippy 0, bins 0, windows 0, nextest 0 (12458 passed, 93
skipped; audit-diff: failed 0, expected 0), doc 0, corpus 0, raster_golden 0, drawn_while_read 0,
fuzz 0, fuzz_seeds 0, fuzz_document 0. conf 100: this paragraph's placeholder alone (554 of 555);
the paragraph was written and conformance alone rerun on it: exit 0 (555 passed).

Re-read whole and stamped: the page walk's stage 1; the form walk's whole walk and stages 1, 2,
3, 5 and 6 (stage 6 now says `write_additions` stamps `/M` only on what a person made or retyped);
the selection walk's whole walk and stages 3, 4 and 5 (unchanged).

**Left.** N05's five verbs, in section 4's order. Nothing else of Q040.
