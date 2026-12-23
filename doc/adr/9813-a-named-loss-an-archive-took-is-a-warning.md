# 9813 — A named loss an archive took is a warning

Status: accepted, 2026-12-23; the built parts are `crates/pdf-archive-convert/src/lib.rs`
(`warn_of_the_losses_taken`) and `src/report.rs` (`Conversion::losses`).
Context: `doc/questions/A2666` (the owner, 2026-12-22: "agreed" to option 1); RFC 0002 section 4.4;
ADR 3969; ADR 3517.

## The question

`split`, `merge`, `pages` and `optimize` warn for every signature the output no longer states, and exit
3. The converter named its losses in its own report and put nothing in the seam's warnings, so an
archive that lost its signatures, annotations or metadata exited 0, as one that lost nothing did.

## Decision

1. **One warning per loss, in the seam's report.** `convert` adds them after the file is written, from
   `Conversion::losses`. `Report::exit` is unchanged, so 3, `--strict`'s 2 and `--quiet-warnings`' 0
   follow for the archive as for the other verbs, and a window, the C library and the JSON report read
   the losses where they read every other verb's warnings.
2. **Who granted the loss does not matter.** A profile, a flag and a default are the same to a script
   that reads the status. Option 2 of the question (only a loss the profile did not grant) is not taken.
3. **`Conversion::losses` is whole.** It missed two sources: the signatures' own decision, which no row
   of a PDF/A-4 target asks, and what a conversion inside this one took of an attached or derived PDF.
4. **A refused conversion warns of nothing.** No file was written, so nothing was lost; the status is 4.

## Cost

Under `as-shown` and `at-least-a-scan` many archives now exit 3. A script that takes any status but 0
for a failure passes `--quiet-warnings`, or reads 0 and 3 as "written". No program of this tree reads
the converter's status but its tests; the corpus walks and the windows call the library.
