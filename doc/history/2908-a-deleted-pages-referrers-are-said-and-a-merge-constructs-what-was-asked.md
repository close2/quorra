# 2908 — A deleted page's referrers are said, and a merge constructs what was asked

Lane 6 (`main` at `e5ea180fa`), queue Q029 (review 2335's J07, J04) and Q026 (2320's L04). Each finding still held first.

**J07** (ADR 7469). `update`'s `DeletePage` and `ReplacePage` freed the page and every referrer became §7.3.10's null,
said nowhere. Keeping and reporting wins over removing or retargeting: the null is §7.3.10's to read, and no clause names
a page to retarget to, except Table 176's `/PA`, kept "so that it can be changed back". `update::referrers` counts the
annotations, outline items, named destinations and `/OpenAction`, gives a link its `/PA` URI action back and names each
field left without a widget (named, not pruned). Tests in `tests/update.rs`:
`every_referrer_to_a_deleted_page_is_counted_by_kind`, `a_link_that_kept_its_uri_action_is_given_it_back`,
`a_field_left_without_a_widget_is_named`, `a_replaced_page_s_referrers_are_counted_too`. J07 closed.

**J04** (ADR 7470). Table 224's writer obligation can be met by providing the appearances. `merge::appearances` gives
every crossing text or choice widget of a source stating `/NeedAppearances true` what that source's reader draws: its
stored stream with the value laid out again (`pdf_model::appearance::for_widget_in`, new and public), or §12.7.4.3's
construction where it holds none. A first build that also constructed signatures, and a second that built every text
widget whole from `/MK`, each drew `bug1669099.pdf` and `bug1883609.pdf` differently in `merge_corpus` (a grey box the
stored stream never drew). The flag is written only where a widget stays unprovided, with its field named and ADR
3972's warning kept. Tests in `tests/whole_file_rewrites.rs`: `a_merge_constructs_what_a_source_asked_for_and_states_no_flag`,
`a_stored_appearance_keeps_its_marks_and_has_its_value_laid_out_again`,
`a_refused_construction_keeps_the_flag_and_names_the_field_and_the_drawn_source`. J04 closed.

**L04** (ADR 7471), decided and not built. Completing an incomplete `xmpMM:History` entry invents provenance; removing
it invents nothing, so the fence was the wrong answer. The row is `NotBuiltYet` with the remedy named; the editor needs
the converter's shared packet spine, so it was not started. L04 stays open.

**Ledger.** 12.3.2.2, 12.5.6.5 and 12.7.3 stay `implemented`, each with code, tests and a sentence added. No owner
audit file was edited. Teaching stages re-read whole and stamped: the Gates paragraph names them; none needed a correction.

**Gates.** `final.sh` run 3, on the source before one doc-comment fix: fmt=1 (`fmt --all`; its only diff is
`pdf-archive/src/table/fonts.rs:1241`, main's own, fixed on main by `5e3e6fe38`), fmt_own=0 (the round's crates and
`pdf-model`), clippy=0, bins=0, windows=0, nextest=0 (3582 of 3582), nextest_model=0 (`pdf-model --lib`, 1083 of 1083),
audit_diff=0 (failed 0, expected 0; the manifest is empty), doc=101 (a public comment linking private `regenerates`),
fuzz=0, archive_corpus=0 (8 passed), merge_corpus=0 (974 documents, drew differently 0), conf=100 (this record's
placeholder, and form-field Stage 5, 6 and The whole walk, pdfa Stage 3, unstamped against `appearance.rs`). After it: the
comment fixed, those four stages re-read whole and stamped, doc=0, clippy=0 and fmt=0 rerun on `pdf-model` and
`pdf-transform`, and conformance alone rerun on this record: conf_record=0 (540 of 540).

**Left, in order.** L04's history-entry editor (ADR 7471's last section). J07's field pruning in an update (ADR 7469).
Q029's 2333-H06 after round 2907.
