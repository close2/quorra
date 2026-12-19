# 3066 — flaky tests count what they claim, and an `AF` array is a reported repair

2026-12-19, `pdf-viewer-lane3`, branch `round-3066` on `main` `55dec3e51`. ADRs 8725 to 8728 (8729
to 8732 unused); no question. Lane 3.

- **miri (`pdf-render`)** (ADR 8725): a census marked every rayon call site and ran the library's
  343 tests on one thread; twenty reach a pool, seventeen already declined under Miri, two reach
  only a `cfg(not(miri))` drop. The failing `a_mesh_whose_boxes_pass_the_budget_is_refused_before_it_is_painted`
  now asserts the refusal's `demanded` as the boxes' count, admits the thousand over the full
  target by `mesh_demand`, and draws them on a 63 by 63 raster under `MESH_PARALLEL_FLOOR`: serial,
  so Miri still runs it; its 30 s wall-clock bound is gone. `strips`'
  `an_index_past_four_keys_a_command_is_dropped_and_the_costs_hold` needs its seven threads and
  declines under Miri. crossbeam-epoch 0.9.21's changelog names no fix for the retag.
- **`viewer-core` `hostile_host_reads`** (ADR 8726): `pdf_model::destination::destinations_resolved`,
  a thread-local count in `Destination::resolve`. The preparation resolves 1024, ten turns 0;
  with a turn made to call `section_at_with`, the test fails at 10 240. `pdf-model`'s own
  `…linear…` test was already a count (ADR 7477).
- **`viewer-confined` `scripts`** (ADR 8727): the deadline is `pdf_script_worker::DEADLINE`, 250 ms,
  through `viewer_host::scripting`. `viewer_host::scripting_held_to(level, ScriptClocks)` builds the
  same runners with a host-stated deadline and wall; the tests' `unhurried` uses it at every level
  and the two `on` tests open with it. Forty loops pinned with the test (`taskset -c 11`): before,
  `at_warn` failed 2 of 3; after, the three passed 5 of 5 and the whole file passed.
- **The `AF` reading** (ADR 8728): Issue #374 (ISO approved) makes the named resource "this
  dictionary" with `MCAF`, and NOTE 4 says a marked-content property list "is always a dictionary";
  EXAMPLE 2's array is the retired form. The files stay read and `model/property-list-unresolved`
  stays said; its sentence now says the files were kept. EXAMPLE 2's test asserts both.
- **Left**: todo 74 §16 not reached. Handing a level over after the open (scripts off first) left
  the batch test's asking half with no question crossing; not this round's subject, unexamined.
- **Ledger**: §14.6.2, §14.13.5, §14.13.10 stay `implemented`; the latter two notes rewritten.
  **Teaching**: re-read whole and stamped, unchanged: the page walk's stage 3, the form walk's
  stage 4, the selection walk's whole walk and stages 1 and 2, the signature walk's stage 3.

**Gates.** `final.sh` over the five edited crates and their 37 further reverse dependencies: fmt 0,
clippy 0, bins 0, Windows lint 0, nextest 0 (12 741 of 12 741; audit-diff 0, failed 0, expected 0),
rustdoc 0, conformance 100 (this paragraph's placeholder alone), fuzz 0, `pdf-model` corpus 0,
raster_golden 0, drawn_while_read 0; the two stamps are equal. Then conformance alone, rerun on
this paragraph: exit 0 (563 of 563). Miri was not run to the end here: the shading test alone ran past two
hours under the gate run's load before it was stopped; CI's `miri (pdf-render)` is the check.
