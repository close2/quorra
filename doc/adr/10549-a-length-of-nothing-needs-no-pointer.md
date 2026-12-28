# 10549 — A length of nothing needs no pointer, and a number that is none is refused

Status: accepted. Session 3401. Review 3174's H16, H17, H18 and H25. Builds on ADRs 9030 and 4401.

Code: `crates/viewer-ffi/include/quorra.h`; `crates/viewer-ffi/src/abi/` (`shared.rs`' `copy_file_out` and `finite`, and
the modules that call them); test `crates/viewer-ffi/tests/saves_and_empty_files.rs`,
`header_says_what_the_code_does.rs`.

## Decision, and what a caller that exists sees

**A file of no bytes is a file.** A null pointer beside a length of 0 was refused where bytes go in, and an empty buffer
was `QUORRA_BUFFER_TOO_SMALL` for ever where they come out. In: `quorra_open`, `quorra_attach`, the answers to a request
for a file, trust anchors and lists, the print job's document. Out: `quorra_event_bytes`, a thumbnail's pixels, the print
job's package. Such a call answers `QUORRA_OK` now, or, for opening, that an empty file is no document. A null pointer
beside any other length is refused as before.

**A float that is not a number is refused** where it would be kept: `quorra_set_view`'s scroll and its scale, a render
request's window, a path to measure, a leader's and a rule's sides. The answer is `QUORRA_OUT_OF_RANGE`, and nothing
changes. The viewer keeps the scroll it has where it is given one that is none, whoever gives it. `quorra_viewer_new`
goes on taking such a scale as 1.0, which the header now says.

**What was set can be set back.** `QUORRA_DUPLEX_INHERIT` is the document's own `/Duplex`; the header said that 0 gave it
back, and 0 is one-sided.

**Every array of floats has its length in the header**, and a test reads the header for one that has not.

## What was found and does not hold

H16's list of what `quorra_owed_text` answers is complete today. A resolution that is no number was refused already, by
its range.
