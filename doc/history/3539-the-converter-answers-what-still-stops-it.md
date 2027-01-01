# 3539 — The converter answers what still stops it

2026-12-31, `pdf-viewer-lane5`, branch `round-3539` from d1a3d9138 (the eighth train).

- **3239-M12, a document whose own structure defeats the conversion** ([ADR 11577](../adr/11577-a-document-nothing-else-answers-is-written-as-pictures.md)). Where no answer made a file, `at-least-a-scan` writes the document as a new file of one picture a page, each drawn with its annotations, its text under it, under the loss `document-as-images`. No other shipped profile takes it. It is not offered at 2a or 4f, nor to a form whose pages are built when it is opened.
- **3248-M18, second half: a redaction without a drawn form** ([ADR 11579](../adr/11579-an-annotation-nothing-says-a-mark-for-stays-and-draws-nothing.md)). It, a stamp and a caret stay with an appearance that draws nothing, under the loss `undrawn-annotation`, in `as-shown`, `at-least-a-scan`, `no-data-loss` and, stated on its page, `state-every-loss`.
- **Already answered, and nothing written for them**: 3239-M09 by rounds 3417 and 3449 (b415bcb8a, 365b187ee; ADRs 10628 to 10631), 3340-C02 by round 3417 (b415bcb8a; ADR 10626), and 3248-M18's first half by b415bcb8a, fc185cf53 and 5c9d5383f, whose answers at the four named sites `as-shown` carries as `at-least-a-scan` does.

**What the corpora showed.** The converter ran over the 3411 files of `doc/corpora` and `doc/veraPDF-corpus` at 2b and 4 under `at-least-a-scan`. 28 files at 2b and 15 at 4 were first written as pictures, and three of them were forms whose one page asks for another viewer: they are refused, and a test holds it. The other 37 results and the 26 with an annotation drawing nothing pass veraPDF. Under `as-shown` the same files stop 193 times and never at a site 3248-M18 names; each place where the two profiles answer differently has its reason in `tests/profiles.rs`.

Seen while at it, and left: three small faults are answered by the last step because no smaller answer is built. They are an `/Info` that is no dictionary at PDF/A-4, an optional content configuration with no name or a name used twice, and a file whose header states a version past 2.0 at PDF/A-2.

Teaching walks. The PDF/A walk read whole, its five stages and the section before them corrected and stamped.

**Gates.** `cargo clippy --all-targets -D warnings` and the documentation of `pdf-archive-convert` and `quorra-transform` without a finding; `cargo nextest run` of both: 2088 passed, 34 skipped; the archive, profile, annex and redaction tests of `viewer-host`, `viewer-ffi`, `viewer-confined`, `pdf-transform` and `confined-transport`: 165 passed; the Windows lint without a finding; the conformance suite whole green, 613 passed. veraPDF passes every file the corpus run wrote under the two new losses. No clock was run.
