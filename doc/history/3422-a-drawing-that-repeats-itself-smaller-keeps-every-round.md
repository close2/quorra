# 3422 — A drawing that repeats itself smaller keeps every round, and a page's own colours refuse nothing

2026-12-27, `pdf-viewer-audit3422`, a reading-and-fixing round at `8e47d445e`. It mends review 3421 of round 3392. Each finding was
tried against the code first, and ten of the eleven held.

- **C01, C05, C09.** The comparison that ended a chain left out matrix, clip and colours, so a form that drew itself a step to the
  right drew one square of ten. The whole state is compared now, and a page has a count of rounds for the chains that fork in
  ever new states ([ADR 10506](../adr/10506-a-stream-that-invokes-itself-as-it-was-begun-is-cut-where-it-closes.md), corrected in place).
  C01 was wider than filed: a colour, an alpha or a line width decides a round as a matrix does.
- **C02, C03, C04.** Which pages colour a form is asked of the content streams alone, pages are one set where their defaults say
  the same, and a form in several sets is written once for each with whatever stands between it and those pages
  ([ADR 10509](../adr/10509-a-form-without-resources-keeps-the-default-colour-spaces-of-its-page.md), corrected).
- **C06, C07.** A valid profile is asked where the clause asks it, the catalog's two rows included, and a page's profile no header
  makes valid is replaced at a named loss ([ADR 10510](../adr/10510-a-page-s-destination-profile-is-as-valid-as-the-catalog-s.md), corrected).
- **C08.** The PDF/UA check answers a page not read to its end with a finding
  ([ADR 10507](../adr/10507-a-reading-nobody-watches-states-its-allowance.md), corrected).
- **C10 did not hold.** The decoder hands an `Indexed` image's indices over as eight-bit integers without the opacity beside them,
  so no pair is widened ([ADR 10508](../adr/10508-the-samples-of-a-jpeg-2000-image-are-taken-from-their-own-field.md) says so now). The test written
  for it, at 3, 5, 6 and 7 bits, was green before anything changed, and stays as a control.
- **C11.** The tests that stayed green without their fix ask for it now.
- **The first doubt of the review held in part.** §14.7.5.2 forbids a form with content items of its own to be painted twice, so no
  `/Stm` of a sound file names a copied form. An object reference may (§14.7.5.3, NOTE 2: one for each page), and it follows its
  page's copy now, in ADR 2523's copies too.
- **Found beside them.** A form nested in a page's copied form read the shared dictionary's original and not the page's copy; the
  shared dictionary is given the page's entry too.
- **Found beside them, older than 3392.** A tiling cell is read once, at the first site the painted area reaches, and a form in it
  that this site shows nothing of was left unread and so lost from every tile. The cell's own clips are asked now, not the area's.
- **Documents whose outcome moves.** `issue19800.pdf` goes back to every size it draws, and its line of `raster_golden.tsv` to the one at
  `05c8b43e7`, written by hand: the walk belongs to the build round.
- **Question.** None. Q2917 is unused, and so are ADRs 10642 to 10649.

**Gates.** Run in the checking slot on the difference from `8e47d445e`, not on a train. `pdf-model`'s `closed_chains` 14 passed, its
`syntax_suite` without the hostile files 260 passed and 3 failed, each for a corpus document the slot does not hold; `archive` 1404
passed and 19 failed, each for a font or a witness the slot does not hold; `profiles` 19 passed; clippy on the four crates touched exit 0. Not run, and
owed to the round that lands this: the raster golden walk, the corpus walks, the conformance gate against the standard's text, and the counted
rows of `launch_path` and `turn_path`.
