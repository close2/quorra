# 3376 — A damaged profile or font is said, and not drawn as a plausible wrong colour or shape

2026-12-26, `pdf-viewer-audit3376`, `round-3376` at `eaf08afae`. A reading-and-fixing round beside the build lanes, on what reviews
2344, 2333 and 2345 found in the colour and font readers.

- **Told on the page.** A colour space's reading had a way to tell its page what it refused and none to tell it what it replaced. It has
  both now ([ADR 10418](../adr/10418-what-was-put-in-place-of-a-damaged-colour-space-is-said-on-the-page.md)).
- **2344-I07, I06 and I08, held.** A profile whose tone curve is missing, whose table does not fit it, or that is a device link, an abstract
  or a named-colour profile gives way to its alternate, and the page says so
  ([ADR 10419](../adr/10419-a-device-link-an-abstract-and-a-named-colour-profile-are-not-colour-spaces.md),
  [ADR 10420](../adr/10420-a-profile-is-read-where-the-transform-a-colour-takes-is-whole.md)).
- **2344-I09, held, with a second fault beside it.** The way back into a matrix profile's space left the black point compensation in, and
  undid the media white twice under the absolute intent.
- **2344-I10, held.** A kept profile was counted at its stream and not at its tables.
- **`/N` that is not the profile's count.** The profile is used, as it was, and the difference is said
  ([ADR 10421](../adr/10421-a-profile-is-used-whatever-n-says-and-the-difference-is-said.md)).
- **2333-K03, K04 and K05, held**
  ([ADR 10422](../adr/10422-a-tint-transform-that-does-not-fit-its-alternate-is-refused.md),
  [ADR 10423](../adr/10423-a-white-point-nobody-wrote-is-said-and-one-in-percent-is-used-as-written.md),
  [ADR 10424](../adr/10424-an-indexed-space-is-read-as-far-as-it-states-its-colours.md)).
- **Found by refusing a tint transform.** A refused `Separation` was drawn as `DeviceGray`, so its darkest tint was white and the text was
  gone. It is drawn dark now.
- **2345-T09 and T10, held; T05 settled by a text the review did not have open.** Technical Note #5015's errata correct what the Type 1 book
  says of an accent's place, and the corrected text is what is drawn. The flex is a choice and is written down as one
  ([ADR 10425](../adr/10425-how-a-damaged-charstring-an-accent-and-a-flex-are-drawn.md)).
- **Question.** None. Q2870 is unused.

**Gates.** None of the build round's gates ran: a reading-and-fixing round has the shared check slot only. There, on its own base: `pdf-colour --lib` 208 passed;
`viewer-core --lib` 162; `pdf-model --test colour_suite` 300; `pdf-archive-convert --lib` 372. `pdf-model --lib` 1295 of 1296, `--test syntax_suite` 329 of 332,
`--test content_suite` 462 of 465, `--test images_suite` 241 of 242, `pdf-font --lib` 830 of 835 and `pdf-archive --lib` 424 of 425: each of the rest wants a
document or a standard's text the slot does not have. `pdf-archive-convert --test archive` 1383 of 1402, and the same 19 fail on the base. Conformance `repair_classes`
is green with eight lines for `crates/pdf-archive/src/repairs.rs` that are handed over apart, and red without them. `repair_census` is red for seven sites in
`pdf-syntax` and `pdf-model`, all of them on the base too. Clippy stops at three errors in files this round did not touch, so the test targets and `conformance`
were not linted. The conformance checker itself, the raster gate and the counted rows of `launch_path` and `turn_path` were not run.
