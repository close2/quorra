# 3269 — A changed signed file that read as unchanged

2026-12-24, `pdf-viewer-lane3`, `round-3269` at `38700c6b2`. Builds the written patches of 3268, 3271 and 3273, reads the census of signed files, and
answers review 3284's C01 to C11.

- **The census: 1345 files, 1654 signatures.** The answer moved for 187 signatures of 148 files with the patches alone, and two
  classes were honest files made worse. Both are mended by the clause: an archive that renews its store (34 signatures), and a
  number that was free when a widget's `/P` named it (`PDFBOX-4907-0`, `-1`) (ADR 9957).
- **What moved in the end, against the base: 227 signatures.** A script described every object that moved; the verdicts that turned
  against a file were opened by hand. 177 signatures in 148 files change kinds or counts and no verdict: an update's object streams, objects that nothing leads to,
  and the arrays, pages and catalogs that register a signature have names of their own now. The other 50, levels 1 to 3 (`?` cannot
  be ranked, `n` refused, `y` permitted):
  - `???` to `yyy`, 27, a store, a timestamp or a hidden seal taken for a page change: early, late, 2145727, MOZILLA-1239329-10 and -11, -1626805-2,
    -1654993-0, -1665588-0 and -1, pdf.js-12271-0, -8047-0, -8437-0, DSS-1442-3, -1523-0, -1541-2, -1594-0, -1687-0, -1696-0, -1734-0, -1912-0 (2), -1972-0 (2),
    -2149-8, -2244-0, -2246-6, openpdf-129-2. `n??` to `nyy`, 3: DSS-1442-3. `nn?` to `nny`, 1: MOZILLA-1549862-5.
  - `nnn` to `nyy`, 5, a later signature: PDFBOX-2858-2, DSS-1376-0, poppler-895-0 (2), -895-1. `nnn` to `yyy`, 1, timestamps only: DSS-1330-1.
  - `nnn` to `???`, 8, and to `n??`, 2, an update that also holds something no level names: 5958776 (2), DSS-1272-3, -1330-0, -1330-1 (2), -1529-2, -1696-1, -1696-2,
    MOZILLA-1431811-2.
- **Three go the other way, and each is right.** `poppler-17470-0`: the update writes field 570 at generation 2, so the form's `570 0 R` names
  nothing and the field is gone (§7.3.10). `GHOSTSCRIPT-702394-1`: the update adds `/SigFlags` alone, with no store and no timestamp, so
  level 1 has no exception for it. `MOZILLA-1040072-0`: a second signature that also rewrites the metadata and a font.
- **Cost.** Reading every unmoved object in both states grew with the file times its signatures. It is now one parse for all of them
  (ADR 9958). A page of links costs a redaction in proportion to their number: 0.16 s for a thousand. A thousand fields each in a layer
  of its own cost 1.7 thousand million instructions and two thousand 4.1, so a small part grows with the square: the map of the layers is copied
  for each interpretation. That stands.
- **The budget of changes** was measured in the confined worker: 20 MiB answers, 24 MiB loses it, and eight is the budget (ADR 9954).
- **Time-stamp fields**: 131, none with an entry outside the closed list (ADR 9970). **The metadata a save rewrites** is asked: Q2770 (171 signatures).
- **Review 3284.** C01, C02, C03, C06, C07 and C08 are ADR 9959; C04, C05, C09, C10 and C11 are ADR 9960. No line of the census moved for them. C11 is
  half done: the annotations share a font cache, and a tagged file's structure tree is still read for each.
- **Red.** The tests of C01 to C05, C07, C08 and C09 failed with the fix taken out, and C06's bound is held by a second one as well. An appearance filed
  as a certificate, and `/MK`, `/A` and `/AA` on a time-stamp's field, are permitted at level 1 by the base and refused here. A file of mode 0600
  whose file system refuses `chmod` could not be replaced by the base and can be here.
- **Not shown red**: the forged time. `a_time_signed_by_another_key_is_no_instant` fails on the base, but on its control, a genuine token
  under the other `/SubFilter`. The base does not show the made token's time either. ADR 9955 stands on the choice of certificate, held by its test.

**Gates.** Clippy, the Windows lint, the engine's suites, rustdoc, the fuzz targets and the program builds exit 0. Nextest over the touched crates passed 12 221
of 12 225. The other four were fixtures of older tests: two resets in `pdf-model` of a signature field, two notes in `viewer-core` on an annotation no page
holds. Mended, the unit tests of both crates passed (1427) and clippy again; the whole run was not repeated. Conformance has one red, the teaching
stages, left unstamped for the reading that restamps them. The walks exit 0: golden, drawn, both script walks, merge, pages, optimize, writer, split, foreign, corpus,
`turn_path` (12 witnesses), `launch_path` (49 figures), none outside. The redaction stage has no ignored walk and ran no test. No clock was asked for.
