# 3460 — Digital signatures in other programs, and in ours

2026-12-28, `pdf-viewer-product3460`, `round-3460` from `9e51fdc97`. A reading round: no code of the program changed.

- **What others do** is in `doc/products/signing.md`, with every page read in `doc/products/signing-sources.md`: judging, several signatures, trust,
  company-wide roots, making, privacy, the published attacks, and a table case by case with ours.
- **Eighteen signed test documents** were made with a public signing library outside the repository, and shown to our own window, Firefox 162,
  LibreOffice 26.8.4 and Poppler's `pdfsig`. Acrobat and the other Windows programs were not seen running; their manuals speak.
- **Twenty-seven proposals**, ADRs 10900 to 10926, all `proposed` until the owner answers `doc/questions/Q2948`: the line over the page, several signatures, the results and their words, the panel,
  the mark, later changes, the signed version, certified documents, the signer's name, trust, sources, companies, withdrawal, old methods, time,
  damage, the report, and signing itself. ADRs 10927 to 10949 are unused.
- **Findings about our own judging** are outside the repository and not mended. The three that matter: a signature is called valid with the words *the
  document has not changed since it was signed* over a page whose text was replaced; the signer is named by what they typed and not by their
  certificate; a document time stamp is reported as a person's refused signature.
- **What ours does better**: forbidden changes, old methods, withdrawn certificates and removed signatures are caught where the free programs
  tried pass them; and nothing is sent anywhere before the person allows it.

**Gates.** Conformance under the bound, from a target directory of the round's own, because the shared one had read another round's tree: 610 of 612
passed, exit 100. `teaching`'s stamps are red as they were before this round, for the walk *how a page lands on the screen*; `records` asked for this
paragraph, and alone afterwards exits 0. No other gate was run: no source changed.
