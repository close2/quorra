# 2909 — Three tests whose claims raced a clock

2026-12-14, `pdf-viewer-lane7`, `round-2909` (`main` at 72514d87d), a host round. ADR 7477.

- **The deadline test** (`pdf-script-worker`'s `an_activation_a_run_s_deadline_ends_names_the_deadline`).
  The claim is the sentence an activation a deadline ends says. The run is now 10^18 callbacks inside
  nested `map` calls. That is ADR 1590's named gap: no slice yields inside a native call, so the engine
  checks neither its wall nor its steps, and only the kill can end the run. Probed at a 3 s deadline, the
  worker had still not answered. The sibling wall test is not this race, because load only makes the
  worker's own wall fire sooner. It is unchanged and was run under the same load.
- **The threading test** (`pdf-model`). `popups` now hands the identities to `popup::thread`, which is
  generic in the key. A unit test counts the comparisons with a key whose `Ord` counts:
  425 000 → 1 800 000 for 12 500 → 50 000 replies, and 156 312 500 → 2 500 250 000 with the B11 scan
  planted (failed at ×16 against ×8). `hostile_host_reads`' test becomes
  `a_page_of_replies_to_one_note_threads_into_the_note_s_window`. It asserts one window and its 49 999
  replies in order, with its processor bound kept as a hang guard. ADR 4830 carries an amendment line.
- **`run_here_within`** (`pdf-sandbox`). The claim is that a run inside its budget answers, and the
  caller is asked for other work while it waits. The work now waits on the caller's first ask, and
  every budget of work that ends by itself is a one-minute hang guard. The old comment said a budget
  shorter than a sleep does not end it, but the code never tested that: its budget was longer than its
  sleep. ADR 3150's own tests carry that claim.
- **Load** (ADR 5070's): each test pinned to processor 27 beside eight busy loops. Results: deadline
  40 of 40, wall sibling 20 of 20, threading count 40 of 40, threading file 10 of 10, `run_here_within`
  40 of 40. No contrast run of the old tests was made.
- No code defect found: in each case the test was wrong, not the code. Ledger: §12.5.6.2 `implemented` →
  `implemented`. No question filed. Owner audit files: none edited. Teaching: no stamped stage named.
- Left: nothing of the three.

**Gates.** The round's gate script on the final source (stamps equal, bd9f499c8718a05f): fmt 0,
clippy 0, clippy_engine 0, bins 0, windows 0, nextest 0 (9690 run, 9690 passed, 91 skipped; audit-diff:
failed 0, expected 0), nextest_engine 0 (67 passed), doc 0, model_corpus 0, raster_golden 0,
drawn_while_read 0, fuzz 0. Conformance 100 on this paragraph's placeholder alone
(`every_record_since_the_rule_states_its_gates`, 539 of 540); rerun alone on these figures, it exited 0 (540 of 540).
