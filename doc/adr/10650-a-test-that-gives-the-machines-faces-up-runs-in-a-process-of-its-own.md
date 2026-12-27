# 10650 — A test that gives the machine's faces up runs in a process of its own

Status: accepted, 2026-12-27. Context: ADR 3130 (a test that turns the machine's fonts off is a binary of its own), ADR 10018 (the window's face
goes in first). Code: `judged_without_machine_faces` in `crates/pdf-archive-convert/tests/archive.rs`.

## Context

Since ADR 10018 a face of this machine's goes in ahead of a shipped face and of either pack, so a test of those later routes must be offered no such
face. `pdf_font::substitute::no_machine_fonts` says that for the whole process and cannot be undone. Some twenty tests of the `archive` suite called it.
`cargo test`, CI's runner, gives a suite one process, so every test after the first call found no face. CI failed nine tests on a runner that had the
fonts installed. The gates here run `cargo nextest`, which gives each test its own process, and saw nothing.

ADR 3130 answers this with a `[[test]]` of its own. Here the tests stand on helpers and fixtures of a suite of 1 400 tests; a second binary would
compile them twice or need them moved out.

## Decision

`judged_without_machine_faces(the_test)` starts the suite's own binary again for that one test, and only the process it started gives the faces up. It
does so under either runner. A run that judged no test is a failure, since the harness calls a name it does not know a success.

Three things keep it so: `no_machine_fonts` is called at one place in the suite, which a test of the suite counts; a helper whose answer rests on it
stops where a face could still be offered; and the machine's own tests fail when it is called in their process.

## Cost

About twenty processes more for each run of the suite. The conformance gate of ADR 3130 still looks only at crates that turned test discovery off,
which this one has not; the suite's own test stands in for it.
