# 3106 — The transform and host-input audit findings are answered

2026-12-20, `pdf-viewer-lane5`, branch `round-3106` off `main` `82cab6873`. ADRs 9047 to 9053
(9046 unused); no question. Lane 5, the audit queue from the back: § Q086's 2500-W16, W17 and
2501-I04 to I08, I10, I11, each held on `main`; 2470-V09 taken with I11.

- **W16** (`pdf-transform` `pages.rs`, `range.rs`): `--delete`, `--move` and an exclusion walk one
  flag per position instead of searching the selection; three 200 000-page tests.
- **W17** (`attachments.rs`): `every_home` answers a `Cut`; `list`, `extract` and `remove` by place
  warn with the bound and the page (exit 3); duplicates through a set of stream identities (ADR 9047).
- **I04**: `document_title` and `caption` write through `untrusted::said`; `pattern::sanitise`, and
  with it `saving::file_name`, replaces Bidi_Control; `--help` says so (ADR 9048). A file's own name
  in a title is left, ADR 9048 says why.
- **I05**: `Named::signed_revision` turns both separators to U+2215 and goes through `file_name`,
  which now cuts a name at 255 bytes keeping its extension (ADRs 9049, 9050).
- **I06**: `dropped_path` and `local_file` refuse `Prefix::UNC`/`VerbatimUNC` and `file:////` with
  the another-machine sentence (ADR 9051); the UNC test is `cfg(windows)`.
- **I07, I08** (`viewer-core` `open/fragments.rs`): 256 parameters of a kind and 256 search words,
  the rest noted once; a negative zoom noted; a fragment's corners kept inside the display box;
  the `zoom` arm became a method for `too_many_lines` (ADR 9052).
- **I10**: the core ignores a non-finite scroll, scale zoom or held point and takes a non-finite
  scale as 1.0; the session ABI answers `QUORRA_NUMBER_OUT_OF_RANGE` at scroll, zoom, resize,
  pointer, the hit tests, form coordinates, markup, free text and attach (ADR 9053).
- **I11**: nine `to_string_lossy` reads in `host.rs` answer `QUORRA_NOT_UTF8` through
  `shared::utf8`; `quorra.h` states once that a handle is consumed only on `QUORRA_OK` and that
  handles are checked for null alone. The ownership half is documentation; no Miri test was run.
- **Tests**: unit tests in `pages.rs`, `range.rs`, `documents.rs`, `saving.rs`, `dropping.rs`,
  `viewer.rs`; `pdf-transform/tests/writer.rs`; new `viewer-core/tests/fragment_budget.rs` and
  `viewer-ffi/tests/abi_refuses_what_no_caller_means.rs`. Ledger untouched; Annex O stays
  `implemented`.
- **Teaching**: re-read whole the page walk's stage 7, the form walk's 3 and 6, the text walk's 3
  and 5, the PDF/A walk's whole walk, 1 and 5, and the signature walk's 5; all stand; all stamped.
- **Count**: `unsafe_position` says 456 signatures, five helpers: `shared::utf8` is one.
**Gates.** `final.sh` on `bc16cdb7d` plus this tree, 17 crates: fmt 0, clippy 0, bins 0, Windows lint
0, nextest 100, doc 0, conformance 0 (562 passed, `records` apart), fuzz 0. Nextest: 4 801 run, 2
failed, neither in `expected-failures-current.json`: `unsafe_position` counted 456 for 455 (the
helper above; corrected after the run, passes, `fmt --check` 0), and viewer-gtk's
`a_script_s_beep_through_the_worker_is_said_as_in_process` timed out at 121 s under the parallel run
and passes alone in 1.6 s (load; unexplained). The first run died on a usage limit after clippy.
`records` run alone after this paragraph.
