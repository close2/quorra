# 3317 — What a file states of its characters is read in one order

2026-12-25, `pdf-viewer-lane3`, `round-3317` off `f0187d97f`. Two parts. The first is one commit, 3282's work joined with 3293's base (ADR
10172). The second is the draft of rounds 3300 and 3311 with the findings of reviews 3296, 3309 and 3319 mended over it, uncommitted. ADRs
10098 to 10101, 10103, 10104 and 10150 to 10152 are the draft's, 10172 to 10175 this round's.

- **One order for a character** (ADR 10098). A placeholder in the producer's map no longer hides what the font's program states. A U+FFFD is
  the file's own word only where the file holds it, and a table Adobe publishes is not in the file, by whichever way it is reached.
- **A map with a base is one statement** (ADRs 10099, 10100, 10174). The checker and the converter read it whole. What was not read is said to
  be not read. A base past the depth of the chain stays the base of the map written; one no reader can read goes, and the report says so.
- **A dingbat's name is a character in a Dingbats font alone** (ADR 10151), and there whatever encoding stands under it.
- **A code shown only under a replacement text loses nothing** (ADR 10150), where the text stands under `Span` or `Artifact`.
- **The text under a picture is what the file states** (ADR 10173). A placeholder lay there where the file names the letter. The report names
  the fonts of the codes without a character, says whether U+FFFD lies there for them, and says when text was not read.
- **The face an operator names goes in without a descriptor** (ADR 10101), and a face kept out by its licence is named as that.
- **The machine's face is judged over real files** with a face held in the tree (ADR 10103), and `tools/state.sh` runs that walk.
- **That walk's first run found a refusal** (ADR 10175). A symbolic TrueType font that states an encoding was kept from the machine's face,
  and the file refused, where the shipped face goes in. It takes the same route now, its `cmap` written for the codes. A face whose `cmap` is
  written keeps none of the names its licence may reserve.
- **An envelope says which of two files without a page arrived** (ADR 10104).
- **Shown red with the fix taken out**: each mend of review 3319, the text under a picture, its report and its statement page, and four tests the
  draft had only seen green (the operator's face without a glyph, both tests of the licence, a base's placeholder in the checker).
- **A name that spells U+FFFD hid the program on a second route**, a TrueType font whose encoding goes. Found by the test for the first.
- **A map read with its base named characters its font has no glyph for.** `issue5010.pdf` is a subset over one of Adobe's maps. The kept
  page was set in it, showed `.notdef`, and the file was refused. A page is set in a document's own font now only where every character
  has a glyph there. It was the one conversion the second part lost over the corpora.
- **The new order cost a reader of text instructions, and most were won back.** The first build put 146 000 on page 101 of ISO 32000-2 and
  79 000 on `issue19802.pdf`, both past their ceilings, because two small calls were no longer compiled into the question asked of every code.
- **Left.** A rewrite for a placeholder drops a base nobody publishes without a line of its own where no shown code is left without a
  character. The page of statements counts the codes without a character and does not name their fonts.

**Gates.** On the first build of the second part: the whole workspace's nextest 12001 passed, the engine run, the Windows lint, fuzz, the programs'
builds, `drawn_while_read`, the corpus walk, `pdf-archive`'s corpus and both `pdf_ua_claim` walks, each exit 0. The mends after it touch
`pdf-font` and the converter, and on the final tree: fmt, clippy and rustdoc of the four crates exit 0; nextest of the seven crates they
reach 8812 passed; `archive_held_face_corpus` exit 0, 200 of 200 fonts given the face; `raster_golden` exit 0, nothing moved; `archive_corpus`
exit 0, no file lost or gained against the first part. `turn_path` exit 0 with page 101 at 19 084.6, 19 080.2 and 19 137.6 thousand
instructions on the base, the join and the end; it and `launch_path` ran before the last mend, which is the converter's alone. `launch_path`
exit 101: `opt_demo.pdf`'s open at 313.038 against 313.000. `text_extraction` exit 101, with the same three failures and the same
figures on the first part's commit. Conformance exit 100: teaching stages other rounds' files left stale, a record of round 3303, and this
paragraph, which was not written yet; `records` alone exits 0 since.
