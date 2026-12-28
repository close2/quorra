# 3437 — A judgement is given a copy's numbers whole

2026-12-27, `pdf-viewer-audit3437`, `round-3437` at `379541838`. A reading-and-fixing round over
[review 3434](../reviews/3434-a-maps-readable-part-audit.md), its groups G1 and G3.

- **3434-C01.** A judgement of a source that is written whole is given the copy's numbers in the places, in the lists the repairs read and in
  the words, by one function (`Judgement::renumbered`). A place at an object the copy does not hold is kept apart, and a row that failed only
  at such objects is met by writing the file whole. ADR 10691; ADR 10388 corrected in place.
- **3434-C06.** A place whose words speak of an object holds the object as data.
- **3434-C04.** What looks like an object's header in a string or a comment is told from one by reading every object of the updates. It counts only
  where the entry leads as near to it as to the object found. ADR 10499 corrected in place.
- **Question.** None. ADRs 10692 and 10693 and Q2930 are unused.

**Gates.** None ran, because the brief gives this round one compile slot and no gate. What ran by name, and what a build round has to run, is
in the round's draft notes.
On the tree that joins the waiting trains (round 3456): clippy over the workspace with warnings as errors exit 0, the Windows
lint exit 0, the fuzz targets exit 0; the tests of eighteen crates, 13 956 run, three red ones mended there and green, and the 226 of GTK that want a
display green under one. No walk ran there.
