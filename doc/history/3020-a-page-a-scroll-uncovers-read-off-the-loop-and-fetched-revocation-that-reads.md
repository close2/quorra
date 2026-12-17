# 3020 — A page a scroll uncovers read off the loop, and fetched revocation kept only where it reads

An audit round, lane 6, on top of round 3017's commit: Q046's U04 remainder and Q047 (review 2467 L01, review 2468
S03, S04). All four still held.

- **U04** (ADR 8365), the half ADR 8342 left: `Viewer::read_out` hands out the arrangement's unread pages where the
  page the view stands at is already read, the first in page order foretold and drawn beside the read; `anticipating`
  is unchanged. `loading::uncovers` names `Scroll`, `Zoom` and `Resize`, `may_turn` takes them, and both `turn`s
  (`native_window.rs`, `quorra/dispatch.rs`) hand such a read out or end the command at once. Such a command that comes
  while a read is out now waits behind it, as a link does. Tests `viewer-core`
  `viewer::tests::a_scroll_that_uncovers_an_unread_page_hands_its_read_out` (planted) and `viewer-host`
  `loading::tests::a_scroll_a_zoom_and_a_resize_may_uncover_a_page_to_read_out`.
- **L01**: §13.4 `implemented` → `partial`. Its note now opens with the size of Table 307's /Rate left unbuilt
  ("The initial speed", default 1.0), states what moves the row, and drops the "states no `shall`" argument.
- **S03** (ADR 8366): `revocation_material` keeps a fetched body only where `RevocationKind::reads` reads it as its
  kind — `certificate_list`, `ocsp_response`, `published_certificates`, Table 261's three streams — and says the
  refusal otherwise; an answer kept earlier stays. Unvalidated caIssuers certificates are argued as Table 261's "may
  be used". Test `viewer-core` `fetched_revocation::a_fetched_body_that_does_not_read_as_its_kind_is_not_kept` (planted).
- **S04** (ADR 8367): `RevocationLocations::of` fetches each location once and at most `MOST_REVOCATION_FETCHES` (16)
  a request; the count past it is said in the question and beside the fetch; `viewer-ffi` hands a C host the same
  list. Test `viewer-host` `revocation_fetch::tests::every_location_is_fetched_once_and_at_most_sixteen_at_a_time` (planted).
- Ledger: §13.4 `implemented` → `partial`, placed in `doc/todo/65`'s feature-depth bucket.

Re-read whole and stamped: the page walk's stage 7 (gains the reads a window hands out, ADR 8365), the
signature walk's stages 1-5 (stage 3 gains fetched material, kept only where it reads, and the bound; stage 5's
`forget_about` sentence narrowed), and unchanged the form walk's 2, 3 and 6 and the text walk's 5.

**Gates.** `final.sh` on the final source, rebased onto main 77afe3a6e above round 3017's d66ae441d (stamps
equal at start and end), -p set print-windows, viewer-accessibility, viewer-confined, viewer-core, viewer-device,
viewer-ffi, viewer-gtk, viewer-host, viewer-qt, viewer-ui: fmt 0, clippy 0, bins 0, windows 0, nextest 0 (2552
passed, 11 skipped; audit-diff: failed 0, expected 0), doc 0, programs 0, launch_path 0 (bug1815476
`frame_kinstructions` 44639.243 in 44178..45072), fuzz 0, conf 100: this paragraph's placeholder alone (558 of
559 passed). turn_path 101 on one clock row, ISO_32000-2 p101's turn at 36.34 ms over 21.20..34.00 at a load
average of 35 to 52; the run before this round's edits read it 29.32 and missed nine other clock rows, and
render-raster's dependency closure holds no crate this round or 3017 changed, so the binary timed is main's.
Conformance rerun on this paragraph: exit 0, 559 passed.

**Left.** Building /Rate's size in the movie players (§13.4 back to `implemented`); review 2468's S05-S10;
review 2394's U06-U11.
