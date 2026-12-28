# 3438 — A profile written for an intent is an object of its own, and a page's colours are told apart in one reading

2026-12-27, `pdf-viewer-audit3438`, a reading-and-fixing round at `5f643a28a`. It mends the findings of review 3436 but C10, which is round
3417's. Each was tried against the code first, and all held.

- **C01.** The text that told two pages' default colour spaces apart followed every reference by every way. An object is read once
  now and its digest stands for it, within a count of values
  ([ADR 10509](../adr/10509-a-form-without-resources-keeps-the-default-colour-spaces-of-its-page.md), corrected in place). `named_spaces.rs` has no
  such place: it compares by identity and follows nothing.
- **C02.** The profile written in place of one the archive does not admit is a new object, for the catalog's intents and a page's, and
  the producer's stays for whatever else names it
  ([ADR 10694](../adr/10694-a-profile-written-in-an-intent-s-place-is-an-object-of-its-own.md)).
- **C03, C04.** A copy counts what it is as written, the walks for all sets share one allowance, and the annotations of every page are
  noted, so one that pages of two sets list is refused as ADR 10509 says.
- **C05.** A page's profile that an `ICCBased` space admits becomes the default colour space of the pages it drew, wherever no other page
  reads the same dictionaries
  ([ADR 10695](../adr/10695-a-page-s-rejected-profile-is-that-page-s-default-colour-space.md)).
- **C06, C07.** The loss is asked of the pages the profile drew. The operator's profile is taken where its family fits, and the report
  names the one written either way.
- **C08.** An object reference held as an object of its own, or in an array of its own, has the page of the element around it.
- **C09.** A round of a self-invoking stream is compared by its colour spaces, tints and sources too
  ([ADR 10506](../adr/10506-a-stream-that-invokes-itself-as-it-was-begun-is-cut-where-it-closes.md), corrected).
- **C11.** Tests for the annotation of two sets, the bytes of the copies, the silent profile and the pieces that share a count of rounds. The
  refusal of a form through a Type 3 font's one dictionary was not reached: both fixtures written for it convert with every
  colour kept, and stay as that.
- **Found beside them.** A page's profile no reader can read, short of a colorant say, was asked for a loss that does not happen where the
  shipped one draws as the page was drawn.
- **Found, older, not mended.** `default_rgb.rs` writes one `/DefaultRGB` into every page under a CMYK document intent, also into a page whose
  own RGB intent coloured it; and a grey catalog profile replaced by a named RGB one moves `DeviceRGB` untold.
- **Question.** None. Q2931 is unused, and so are ADRs 10696 and 10697.

**Gates.** Run in the checking slot on the difference from `5f643a28a`, not on a train, each suite by name filters and none whole. On the
base the new tests fail as they should: 10 of `archive`'s and one of `closed_chains` (an eleventh of `archive`'s expected a refusal that does
not come, and was corrected). With the change: `archive` 281 passed and 10 failed, each of `default_rgb_page_intent` for a veraPDF
witness the slot does not hold; `syntax_suite` 95, `drawn_while_read` 5, `profiles` 11, the two crates' unit tests 34 and 185 passed. After a last
renaming clippy asked for, `archive` 81 passed with the same 10 failing. Clippy on the three crates touched exit 0, with
`unfulfilled_lint_expectations` allowed for one line of `pdf-transform` this round did not write. Not run, and owed to the round that lands this:
`archive` whole with the witness, the raster golden walk, the corpus walks, the conformance gate against the standard's text, and the counted rows
of `launch_path` and `turn_path`.
