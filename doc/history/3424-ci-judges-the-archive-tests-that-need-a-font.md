# 3424 — CI judges the archive tests that need a font, and a pack's test judges the pack

2026-12-27, a build round over `8eebc0bdd`, for the 15 tests CI run 52097909998 failed in `--test archive`. ADR 10650. No question.

- **Nine of the `test` job (`machine_cid` 6, `machine_face` 3).** The fonts were installed and are found. Other tests of the suite called
  `no_machine_fonts`, which holds for the process, and `cargo test` gives the suite one. Reproduced with the unedited binary: the same nine fail
  in one process and pass alone; one planted call in one other test fails the same nine. Each test that gives the faces up now runs in a process
  of its own.
- **Four of `cjk-pack`.** The converter did what ADR 10018 says: the runner's Droid face went in ahead of the pack. The tests now offer the
  window no face, so the pack is what they judge. `font_names`' test of a GBK name, which CI does not run, failed for the same reason.
- **Two of `lgc-pack`.** They had offered no face since ADR 10018. The fixture's font declared only codes that no shipped face draws, so on a
  machine without fonts the font was not read and the pack was not asked. The fixture now declares one code more, as on the trains.
- **Found, mended on the trains, not here.** That last refusal is a fault of the program, older than ADR 10018. ADR 10389 (`2dcbb9053`) mends it
  with a test that needs no pack. It reaches into `pdf-font`, so it was not copied.
- **`fonts-urw-base35` is named in the `test` job.** With DejaVu and Droid alone two `machine_face` tests fail: `A` is stated at Nimbus Sans's
  667, and DejaVu's goes in narrowed. The runner has the package because `ghostscript` asks for it.
- **On the trains.** `final.patch` conflicts in two places of `land-AA` and `land-AB`; the carry over `land-AB` was built and run. Their `lgc-pack` line
  runs a test that needs an ideograph, and that job installs no such face: the carry adds `fonts-droid-fallback` there.
- **Left.** Three notes in `machine_face.rs` still say that CI has DejaVu alone.

**Gates.** `-p pdf-archive-convert` only: `--test archive` under `cargo test`'s one process, 1383 passed and 0 failed, under this machine's fonts and
under the runner's (bind-mounted); both packs built by the workflow's steps, `cjk_pack rekeyed font_names` 6 passed, `lgc_pack` 6 passed; the digest
test of each pack; clippy over all targets with warnings as errors. The conformance crate ran after it, whole and green but for this record. No walk ran.
