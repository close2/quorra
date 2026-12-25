# 3328 — Words past a bound, and dates a document does not state

2026-12-25, `pdf-viewer-lane3`, `round-3328` off `f3b07bc67`. ADRs 10218 to 10225.

- **Korean words are read again** (ADR 10218). ADR 8799 stopped a `bfrange` where the clause stops defining it, and two corpus files lost words.
  The code is still one the file states no character for; a reader of text chooses the character the range counts on to. The checker and the
  converter hold to the clause. `text_extraction` had been red on `main` since that change, because no round's gates ran it.
- **Both word-box floors are what is counted.** Thirteen documents joined the judged set and none left, found by comparing the two lists by name.
- **A glyph made of itself is no loss** (ADR 10222). `recursiveCompositGlyf.pdf` was refused where nothing is to be lost, for eight codes whose one
  glyph contains itself. No reader has a shape for it. The font is redrawn and the report, the history and the page of statements count such glyphs.
- **A glyph nothing reads is said, whatever its code reads as** (ADR 10223): under a map that calls it a space, and inside a Type 3 glyph.
- **The base that went, and the fonts of the unknown characters, are named** (ADR 10224), which 3317 had left.
- **Review 3330's four findings are mended.** One byte-order mark no longer takes a replacement text out from under a picture (ADR 10219). A range split
  around a placeholder defines nothing the clause leaves undefined, and at Level A a private-use value waits for its replacement (ADR 10220).
  A machine's face that cannot be given its `cmap` gives way to the shipped one (ADR 10221).
- **A file kept at 4f or 4e is dated by the file system where the document states no date** (ADR 10225). The six mitigations thought of stand in the ADR.
  Creation dates and the instant of the conversion were not taken: each states of the document what is not known.
- **Each new test was seen red**: with the ten changed places put back one by one, or switched off, the tests that hold them fail and no other does.

**Gates.** fmt, clippy with every target, bins, the Windows lint, the engine run, rustdoc, fuzz, `text_extraction`, `drawn_while_read`, the corpus walk,
`archive_corpus`, `pdf-archive`'s corpus and both `pdf_ua_claim` walks: exit 0. Nextest over the thirty-three crates: 11851 passed, 245 failed; 244 of
them are device tests refused by the marker the day's card reset left. The other was this round's, a date the printed report did not say; it is mended,
and nextest of the converter and the crates above it then exits 0. `archive_held_face_corpus` exit 101 on the condition this round gave it, which read
refusals over metadata as the face's; it now asks a font's requirement alone, and exits 0 with 200 of 200 fonts given the face. `raster_golden` exit 101
for one page, `recursiveCompositGlyf.pdf`, whose report alone moved (ADR 10223); its line is written again and the gate exits 0. Against 3317's walk
`archive_corpus` writes one file more at each of the two targets under `no-data-loss` and under `state-every-loss`, and loses none. Conformance exit 100:
teaching stages other rounds' files left stale, and a record of round 3303; `records` alone exits 0. Owed for the marker: the 244 device tests,
`turn_path` and `launch_path`, with their release builds.
