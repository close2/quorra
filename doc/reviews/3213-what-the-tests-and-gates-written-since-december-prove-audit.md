# Review 3213 — the tests and gates written since December: what each one would notice

2026-12-22. A read-only audit of the test and gate files that changed between `b4fb6627c` and `4270a794a`. It was worked
in the worktree `pdf-viewer-audit3213`. Nothing was built or run. Each finding is evidence from reading the code, and
each names the failing test a fix round writes first.

Findings: [`3213-what-the-tests-and-gates-written-since-december-prove-audit/findings.json`](3213-what-the-tests-and-gates-written-since-december-prove-audit/findings.json),
`3213-E01` to `E35`: **35 findings: 1 high, 21 medium, 13 low.**

## The question

A finding is closed on the test its fix round wrote. This review asks of each such test: if the fix were taken out,
would it fail? And of each gate: what does it say when its input, its worker or its quiet machine is not there? The
tests are mostly good. Those listed here are the ones where the answer was no.

## Where the findings gather

- **A gate that had nothing to judge says so in a line and exits 0** (E01, E04, E11, E19, E32, E33). ADR 3958 and ADR
  8101 settled this for two gates: a run that judged nothing fails. Two sibling clock gates never got it. The same
  shape is in corpus walks that print the documents they refused and assert that one was not refused.
- **A test that counts steps in place of time, and counts the wrong step** (E14). Clocks failed under load, so rounds
  put counters in their place. A counter inside the new, fast code reads zero when the old, slow code comes back.
- **A fix made in one copy of a rule** (E02, E12). The core count and the census's reading of a file each exist twice,
  and one of each was mended.
- **"Kept" asserted by silence** (E16, E17, E18, E21). The archive converter's tests hold what is stated and what the
  validator accepts. Where nothing is stated and the content is gone, both are satisfied.
- **Tests no routine runs** (E08, E09). A feature nobody turns on, and a file name missing from one Windows line.
- **A guard whose answer is in its own words** (E03, E20): a comment that contains the word the gate searches for, and
  an expected table that is the table under test.

## The findings

Each row's evidence, failing test and change are in `findings.json`.

| id | severity | what | where |
|---|---|---|---|
| E01 | high | A window's launch time over the load ceiling is printed as not judged and the gate is green; the daily clock run leaves these two gates out | `crates/viewer-host/tests/toolkit_launch/mod.rs:384-396` |
| E02 | medium | The two window gates count 48 cores for their load ceiling where the process may use 32 (ADR 3959's sibling) | `crates/viewer-host/tests/toolkit_launch/launch_machine.rs:115-132` |
| E03 | medium | `turn_path`'s sandbox exemption is untrue, and its own comment satisfies the gate that asks for the call | `tools/conformance/tests/sandbox_gates.rs:182-187` |
| E04 | medium | `turn_path` and `launch_path` are green with all but one document absent, and `turn_path` writes that one itself | `crates/viewer-ui/tests/launch_path.rs:5277-5282` |
| E05 | low | The merge's check for scratch names looks for rounds numbered 1xxx | `tools/batch.sh:679-687` |
| E06 | low | No test holds that a perf gate refuses another build profile | `crates/render-raster/tests/turn_path.rs:725` |
| E07 | low | The newest of two clock records of one day is taken as the older | `tools/daily-clocks.sh:125-129` |
| E08 | medium | The script engine's tests run in CI only; a merge runs one walk with the feature on | `crates/pdf-script/tests/` |
| E09 | medium | The Windows confinement tests of the media and script workers run nowhere | `crates/pdf-media-worker/tests/end_to_end.rs:61` |
| E10 | medium | The shipped README says macOS and Windows have no confinement, and that a packed worker is absent | `.github/workflows/ci.yml:1528-1534` |
| E11 | low | The import check of the print worker passes when no import was read | `.github/workflows/ci.yml:1080-1085` |
| E12 | medium | The reservation census stops at the first test helper of `xref.rs`, `cff.rs`, `variable_text.rs` and `type1.rs` | `tools/conformance/tests/reservation_census.rs:538-551` |
| E13 | medium | The bound ratchet does not read a limit written as `1 << 28` | `tools/conformance/tests/ratchets.rs:470-486` |
| E14 | medium | Five counters in the font tests stay low if the slow code comes back | `crates/pdf-font/src/hostile_cost_tests.rs:155-168` |
| E15 | medium | The damaged-dictionary test's file never opens, so the function it holds is not called | `crates/pdf-syntax/tests/hostile_shapes.rs:294-307` |
| E16 | medium | The `no-data-loss` test accepts a loss nobody stated | `crates/pdf-archive-convert/tests/archive/per_document_losses.rs:399-419` |
| E17 | medium | Seven archive tests say 'kept' and do not look at the output | `crates/pdf-archive-convert/tests/archive/optional_content_actions_discarded.rs:83-107` |
| E18 | medium | Attachments drawn as pages are counted, never read | `crates/pdf-archive-convert/tests/archive/attachments_as_pages.rs:72-120` |
| E19 | medium | The script corpus walk forgets a held document that stops being read | `crates/pdf-model/tests/script_corpus.rs:324-339` |
| E20 | medium | The structure containment test takes its expected answers from the table it tests | `crates/pdf-model/src/pdfua/tests.rs:3355-3432` |
| E21 | low | A combo box or check box that stops printing is accepted | `crates/pdf-model/tests/printed_annotations.rs:256-303` |
| E22 | low | A comment's state is tested with one user and one model | `crates/pdf-model/tests/comments.rs:225-255` |
| E23 | low | Three bounds are tested where the assertion can not fail | `crates/pdf-model/tests/hostile_functions.rs:441-450` |
| E24 | medium | The byte budget on related files (the fix for a high finding, 3185-K09) has no test | `crates/viewer-core/src/viewer/media.rs:628-671` |
| E25 | medium | A sound left playing after its document closes is not noticed | `crates/viewer-host/tests/played_sounds.rs:38` |
| E26 | low | The sound program's playing test passes on a failed pass | `crates/quorra-sound/tests/pipe.rs:129-138` |
| E27 | medium | A signed version's refusal to import data has no test | `crates/viewer-core/src/interact.rs:802-810` |
| E28 | medium | Five hostile records of the window's pipe are not planted | `crates/viewer-confined/src/protocol/display_list.rs:489-528` |
| E29 | low | The zero-byte replacement for C callers can be removed unseen | `crates/viewer-ffi/tests/text_with_a_nul.rs:79` |
| E30 | low | The build stamp's test edits one of its three roots | `crates/confined-transport/tests/build_stamp.rs:52-110` |
| E31 | low | The C program's structure checks are skipped if no structure is found | `crates/viewer-ffi/tests/a_c_program_drives_the_abi.rs:344-374` |
| E32 | medium | An operation that refuses every PDF/UA file passes the PDF/UA gate | `crates/pdf-transform/tests/pdf_ua_claim.rs:283-316` |
| E33 | medium | Five transform corpus walks have a floor of one document | `crates/pdf-transform/tests/split_corpus.rs:577-580` |
| E34 | low | The `stop` test of the command line has no control | `crates/quorra-transform/tests/verbs.rs:2150-2180` |
| E35 | low | Three transform assertions hold less than they say | `crates/pdf-transform/tests/redaction_is_removal.rs:206-210` |

## What holds

Read for the same questions and found to fail where they should:

- the fixture counts of the hostile suites other than those named, `corpus.rs` and `oracle.rs` and their named sets;
- `redaction_leaves_no_trace`, the hidden-object tests, the unsaved mark and the embedded files' authorisation;
- `repair_census`, `retired_sentences`, the teaching stamps, and `daily_clocks`' planted loads and process tables;
- the selection and accessibility censuses, the `pdf-vfs` corpus floors and the print job tests;
- the archive tests of recovered pages, TrueType character maps and pages kept as drawn.

The structure containment table itself (E20) was compared with ISO/TS 32005's Table 5 in `doc/md`: it is right. What is
missing is a test that would say so tomorrow.

## What was read, and what was not

About 877 files changed in the range. The test files among them were read by eighteen helper passes, whole where new and
by changed part where old, and each hit was then read again here, with its production code, before it was filed. Read
whole here: `tools/batch.sh`, `daily-clocks.sh`, `slow-release.sh`, the CI workflow, `turn_path.rs`, `sandbox_gates.rs`,
`daily_clocks.rs`, `reservation_census.rs`, `retired_sentences.rs`, and ADRs 9366 and 9415.

**Not read whole:** `launch_path.rs` beyond its judging and its load rule; the unchanged parts of `archive.rs`,
`redact.rs`, `verbs.rs`, `merge.rs`, `update.rs`, `bounded.rs`, `state_sections.rs` and `ratchets.rs`; `hostile_budgets.rs`
from line 1112; `tools/fuzz.sh` and `wait.sh`; the band files under `doc/checks`; `doc/verify.md`. A finding may be
waiting there. No test was run with its fix taken out: that is each fix round's first step, and a finding whose test
fails already when the fix is removed is to be closed as wrong.

**Not filed again:** 3185-K12 to K15 (the worker `turn_path` finds, among them), 2346-Q01 to Q15, 2474-G01 to G09 and
2366-Z07. E03 says why two gates do not see K12, and E13 is what 2346-Q09's fix left.

## Fix groups

No two groups share a file, so they can run side by side. G1 and G2 first: they decide what the others' gates are worth.

1. **G1-clock-gates-and-merge-script** (E01, E02, E03, E04, E05, E06, E07, E08). Files:
   `crates/viewer-host/tests/toolkit_launch/{mod,launch_machine}.rs,
   crates/viewer-ui/tests/{window_stages,launch_path}.rs, crates/render-raster/tests/turn_path.rs,
   tools/{batch,daily-clocks,round}.sh, tools/conformance/tests/{sandbox_gates,bounded,batch,daily_clocks}.rs,
   doc/verify.md`.
2. **G2-ci** (E09, E10, E11). Files: `.github/workflows/ci.yml, tools/conformance/tests/worker_features.rs`.
3. **G3-census-gates** (E12, E13). Files: `tools/conformance/tests/{reservation_census,ratchets}.rs`.
4. **G4-counters-and-hostile-shapes** (E14, E15). Files: `crates/pdf-font/src (cost.rs, the five test files and the
   loops they count), crates/pdf-syntax/tests/hostile_shapes.rs`.
5. **G5-converter-tests** (E16, E17, E18). Files: `crates/pdf-archive-convert/tests/archive/*.rs`.
6. **G6-model-tests** (E19, E20, E21, E22, E23). Files:
   `crates/pdf-model/tests/{script_corpus,printed_annotations,comments,print_tiled_fills,hostile_functions}.rs,
   crates/pdf-model/src/pdfua/tests.rs`.
7. **G7-window-and-pipe-tests** (E24, E25, E26, E27, E28, E29, E30, E31). Files: `crates/viewer-core
   (src/viewer/allowance/tests.rs, tests/), crates/viewer-host/tests/played_sounds.rs,
   crates/viewer-confined/src/protocol/tests/frames.rs, crates/viewer-ffi (src/abi/shared.rs tests, tests/),
   crates/quorra-sound/tests/pipe.rs, crates/confined-transport/tests/build_stamp.rs`.
8. **G8-transform-tests** (E32, E33, E34, E35). Files: `crates/pdf-transform/tests/*.rs,
   crates/quorra-transform/tests/verbs.rs`.

One exception is written into E23: its third part is in `derived_converted.rs`, which G5 owns.
