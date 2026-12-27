# 3415 — The Windows printing mended, and its decisions written down

2026-12-27, `pdf-viewer-audit3415`, `round-3415` at `a30c25c29`. A reading-and-fixing round over review 3414.

- **C01, C03.** Only the print broker gives a limit of processor time. It grows with the pages, can be set, and is said by its name.
- **C02.** `--install` grants each worker we ship, by one list that the packaging step and a test read too.
- **C04, C05, C09.** The broker's table of permitted steps is written once and keeps what the person answered.
- **C06.** A backwards pair of `/PrintPageRange` is left out and the others print; the ledger's §12.2 row says it.
- **C07.** A job the queue took is reported as sent, with what is not known. This closes 3200-P16.
- **C08, C10, C11, C12.** A full driver's name is ended in place, a thread that is not given is an error, the claims that did not hold
  are gone, and the JSON report is written again.
- **Found beside them.** The Windows archive did not ship `quorra-transform-worker`, without which `quorra-transform` does nothing.
- **Decisions.** ADRs 10610 to 10616.
- **Question.** None. Q2910 was not used.
- **Not covered.** 3188-S2 and 3212-R01, which are not this round's, and all that only a Windows machine can show.

**Gates.** On Linux, by the shared compile slot: `print-windows`' programs 35 of 35, `quorra_print` 28 of 28,
`the_job_in_a_worker` 7 of 7, `the_job_as_a_library` 10 of 10, `unsafe_position` 7 of 7; `confined_worker` 9 of 9; `print-job`'s `gdi_bands` 10 of 10;
`pdf-model`'s `viewer_preferences` 7 of 7. Clippy exits 0 for Linux and for `x86_64-pc-windows-gnu`.
On the merge with main, whole crates: `print-job`, `print-windows`, `windows-sandbox`, `pdf-sandbox` 516 passed; `viewer-ui` 307; `viewer-host` 846;
`viewer-ffi`'s two header tests 7; clippy exit 0 for both platforms; conformance exit 0. Nothing was run on Windows: CI's jobs are the first.

**Beside it.** CI run 52132105235 failed `viewer-confined`'s test of a save on disk on Windows, where the document crosses as bytes and the save comes
back whole, as ADR 10158's code has it. The test now asks for that there, and for the section alone elsewhere.
