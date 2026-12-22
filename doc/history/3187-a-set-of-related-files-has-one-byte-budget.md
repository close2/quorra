# 3187 — A set of related files has one byte budget, and so has a form's XFDF

2026-12-22, `pdf-viewer-lane3`, branch `round-3187` on `0a9a82dbf`, the tip of train K. ADRs 9600 (amends 9399)
and 9601 (amends 9407). Four findings of review 3185 that train K itself introduces; each test failed on the old
code first.

- **3185-K09, high.** One extraction handed over every pair of `/RF`, each a copy of its decode: sixty-four
  names of one 256 KiB stream under a 1 MiB budget sent 16 777 220 bytes. The set is now held to the document's
  own `max_stream_len`, the named file included, a shared stream is decoded once, and the first file past the
  budget ends the set: "61 of the 64 files related to the embedded file "a.eps" … were not handed over beside
  it, from "p3" on".
- **3185-K08, medium.** §7.11.4.2's EXAMPLE lists the named file as the first pair of its own array, so it was
  handed over twice. The pair under the named file's name is passed over; the test is now the clause's five
  pairs, and `Attachment::related`'s comment says what the array holds.
- **3185-K01, high.** The XFDF file had no bound: an inherited `/V` is written under every field below it. What
  is read and what is written share 16 777 216 bytes, and past them the row is refused by name.
- **3185-K02, medium.** A `/V` stated as a text stream was left out unsaid. `/V` and `/RV` go through one
  reader; a value that is not text or does not decode is counted in the attachment's description, and so is one
  a damaged stream cuts short.
- **Siblings, not fixed.** Four are queued: a click on an annotation carrying many files (the budget here is
  each file's), poster movies, an action chain's clips, and the names `attachment::related` copies.
  `attachment::related` has one other caller, `absence_audit`, which counts pairs and decodes nothing.
- **Ledger.** 7.11.4.2 and 7.9.3 gain tests and a sentence and stay `implemented`.
- **Teaching.** `how-a-document-becomes-pdfa` Stages 2 and 3 re-read whole and stamped; Stage 3 gained a
  sentence on the budget and the count.

**Gates.** One run over 32 packages (the three changed crates and every reverse dependency), stamp equal at both
ends: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 100 (9790 of 9791 passed, 87 skipped), rustdoc 0,
conformance without `records` 0, `archive_corpus` 0 and its lines the same as before the change. The one failure is
`quorra-transform`'s `every_verb_writes_what_the_in_process_route_writes`: its two archives differ in one XMP
`stEvt:when` second, 04:25:06Z against 04:25:07Z; alone it passed three times of three. Then `records` alone: 0.
