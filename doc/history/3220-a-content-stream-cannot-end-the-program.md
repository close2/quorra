# 3220 — A content stream cannot end the program, and a hidden layer leaves its mask whole

2026-12-22, `pdf-viewer-lane3`, branch `round-3220` on `land-O` `727b54134`. ADRs 9725 to 9732; Q2721. Review 3211's
I01 to I16 and review 3223's T01. Each test was run on the base's source and failed there, except a control named below.

- **I01** (ADR 9725): one nesting count for a property list's dictionaries and arrays; what is deeper is stepped over to its
  own closer. The base's child process dies of the stack. **T01**: `/Coords` is read as a fixed array or refused.
  Both are seeds of the `page` fuzz target (`fuzz/seed_self_containing.py`).
- **I02, I15** (ADR 9726): a soft mask's group is run as seen, whatever section its `gs` stands in; a group's `/CS` that
  yields no space is said.
- **I04** (ADR 9727): a resource category is resolved before it is added to. **I16** (ADR 9728): an automatic size counts
  the stated leading. **I11** (ADR 9729): a full field is
  measured by the layout that draws it. **I12, I13**: a space does not begin a rich text line, and a run past the
  bound is drawn up to it.
- **I03** (ADR 9730): inside a cell a `sh` without bounds is painted on Table 74's box.
- **I05** (ADR 9731): the divided read replaces a kept statement only by one the interpreter takes.
- **I06** (ADR 9732): a number is judged where it is narrowed. An annotation's `/BBox` and `/Matrix` were sound already: past
  the range they are refused as malformed, and the new test for them is a control, green on the base.
- **I07, I08, I14**: what a hide action hides answers no pointer; an open `ReversedChars` ends with its form; a
  reference `XObject` takes the unchanged file before another version.
- **I09**: painted boxes are compared by runs of 64 (`content/overlap.rs`), and at most 2^26 times. Under callgrind a text
  object of 20 000 separate translucent glyphs costs 65.5 M instructions there where every pair cost 1 784 M; a page
  of 90 000 is interpreted in 0.7 s where it took 7.8 s.
- **The draft.** The change was drafted without a compiler and built here. It failed to compile in one place, a missing
  import. Changed since: the clip's reach is a bound on the box's own coordinates, because the drafted one, scaled by the
  largest term of the matrix, cut a box a matrix stretches along one axis and shrinks along the other; the test that
  `/DR`'s referenced fonts are added passed on the base and now does not; two functions past clippy's length.
- **Held.** I10 (a wrapped line placed without its last space) moves one `raster_golden` line, `freetext_no_appearance.pdf`:
  its patch and the new digest wait in Q2721. Nothing else moved a page: I03 and I02 meet no tracked first page.
- **Cost.** A page read in pieces takes up to 7.3 % more instructions (ADR 9731); no banded page is one.
- **Left.** I17 (doc comments), and `ext_gstate.rs::note_unreadable_black_generation`, silent when its `gs` is hidden.

**Gates.** `final.sh` over `pdf-colour`, `pdf-model` and every reverse dependency (34 packages), on `land-O` `727b54134`, not
on `main`'s tip; the stamp equal at start and end: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (10486 of 10486),
rustdoc 0, conformance without `records` 100, `corpus` 0, `raster_golden` 0, `drawn_while_read` 0, `turn_path` 0, `launch_path`
101, fuzz 0. The one conformance red is `teaching`'s stamps, red on the base; three stages were re-read and stamped.
`launch_path` has five counted rows outside, the same five on the base, whose fifteen instruction figures are within
0.12 % of these. After the run only this record and ADR 9731's cost changed: conformance again, 100 for the same stamps.
Then `records` alone: exit 0.
