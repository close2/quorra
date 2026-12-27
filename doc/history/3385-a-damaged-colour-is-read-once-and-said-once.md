# 3385 — A damaged colour is read once, said once, and never drawn as its opposite

2026-12-26, `pdf-viewer-audit3385`, `round-3385` at `263355e53`. A reading-and-fixing round beside the build lanes, on review 3384 and on
what round 3376 found and left.

- **C05 and 3376-N01, held.** Full ink of a refused `DeviceN` was white. Such a space, and a `Separation`, is drawn by its inks now, for an
  operator, an image and a shading alike, which settles C06 with it
  ([ADR 10474](../adr/10474-a-refused-ink-space-is-drawn-by-its-inks.md)).
- **C03, held.** Streams of equal bytes are one profile, and the profile asked for longest ago leaves first
  ([ADR 10475](../adr/10475-equal-profiles-are-one-and-the-oldest-leaves.md)).
- **C02, C07 and 3376-N04, held.** A space is remembered with what was said of it, so a second `cs` reads nothing and the page is told
  whoever read the space first ([ADR 10476](../adr/10476-what-was-said-of-a-space-is-kept-with-the-space.md)).
- **C04, held.** The profiles of an output intent and of a JPEG 2000 image are said too
  ([ADR 10477](../adr/10477-an-output-intents-profile-and-a-jpeg-2000-images-are-said-too.md)).
- **3376-N02 and N03, held.** A table that ends early, an absent `/N` and an alternate of another count are said
  ([ADR 10478](../adr/10478-an-absent-n-and-an-alternate-of-another-count-are-said.md); ADR 10420 for the table).
- **C08, held.** A damaged grey or CMYK destination of a class PDF/A bars is replaced again
  ([ADR 10479](../adr/10479-a-destination-profile-that-cannot-be-read-is-replaced-by-its-family.md)).
- **C01.** The ledger names the test that is there, and the sentences of ADRs 10420 and 10422 that were not true are mended in place.
- **C09.** Each of the parts it names has a test, red on the base.
- **Found by a test of this round.** Bytes that are no profile at all, whose ninth happens to be 5 or more, passed for a profile of a later
  version, and the page was told nothing.
- **Found by the older tests, in this round's own first form.** The profile an output intent and an `ICCBased` space share was one
  allocation, by which the interpreter tells the two apart, so a colour of the second was redefined inside a CMYK group. An `NChannel` entry
  and a default space that were refused took the place of something better. All three are mended, and ADRs 10474 and 10475 say how.
- **Question.** None. Q2881 is unused, and so are ADRs 10480 and 10481.

**Gates.** None of the build round's gates ran: a reading-and-fixing round has the shared check slot only. There, on its own base, with the
twelve lines round 3376 and this one hand over for `crates/pdf-archive/src/repairs.rs`: `pdf-colour --lib` 211 passed; `viewer-core --lib` 164;
`pdf-archive-convert --lib` 372 and its new `archive_damaged_destination` 2; `pdf-model --test colour_suite` 300. `pdf-model --lib` 1298 of 1299,
`--test images_suite` 242 of 243, `--test syntax_suite` 339 of 342, `--test content_suite` 462 of 465, `pdf-archive --lib`
424 of 425 and `conformance --lib` 344 of 346: each of the rest wants a document or a standard's text the slot does not have. The
images and syntax suites ran before the last edits, which move no answer. Twelve of the new tests are red on the base. Conformance `names`, `cited`, `rustdoc_brackets`, `repair_classes`, `adr_status`, `spelled_ordinals`, `round_numbers` and
`retired_sentences` are green; `repair_census` is red for six sites in `pdf-syntax` and `pdf-model`, all on the base too. Clippy is clean on `pdf-colour`,
`pdf-model` and `pdf-archive-convert`; in `viewer-core` it stops at an error of the base in `notes.rs`. The conformance checker itself, the
raster gate, the counted rows, `--test archive` and the converter's corpora were not run.
