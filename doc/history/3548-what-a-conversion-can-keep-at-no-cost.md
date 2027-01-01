# 3548 — What a conversion can keep at no cost

2027-01-01, `pdf-viewer-lane5`, branch `round-3548` from b64430f62 (round 3545).

- **A transfer function goes into the colours it decides.** Where every mark under it is opaque and grey or RGB, the page keeps its text and lines and shows what it showed, under every profile ([ADR 11618](../adr/11618-a-transfer-function-is-written-into-the-colours-it-decides.md)). Until now such a page became a picture or stopped the document.
- **A file whose type nobody stated** is written with the type §14.13.2 gives for that, in the three profiles that stopped there ([ADR 11616](../adr/11616-a-file-whose-type-nobody-stated-is-written-as-plain-bytes.md)).
- **A PDF that is a folder of files** is said to be one, with what became of each file and what the folder said of those that left. Under a tagged cover the files' pages are appended outside the tags, where every file was thrown out before ([ADR 11617](../adr/11617-a-folder-of-files-is-said-to-be-one.md)).
- **The data of an XFA form** is kept in the place ISO 19005-2's Annex D names, whenever the form goes at part 2. A form nobody here lays out converts under `at-least-a-scan` and `state-every-loss` with its data on a page, and the report and the file's history say what that page is ([ADR 11619](../adr/11619-the-data-of-an-xfa-form-is-kept-where-annex-d-puts-it.md)).
- **Two findings held no longer.** Two definitions of one ink (3239-M08) was answered by ADR 10630. Cutting, clamping and rounding (3239-M10) was answered by ADR 10628: of the 96 sites `--remedy-sites` prints at 2b, those naming no loss are answered by another writing or the picture, and none of them by changing a value. Nothing was built for either.

**The corpus.** The files of the 3411 that hold what an item touches. 39 state a transfer function: the four whose marks are grey or RGB convert whole at `2b`, where `as-shown` stopped and `at-least-a-scan` made a picture; the CMYK ones are as they were. Of the two folders, the one with a tagged cover keeps both its files' pages at part 4 and lost both before. Of four files with an XFA form, the two dynamic ones convert at `2b` under the two profiles and stopped everywhere before.

**Left.** The pages of an XFA form laid out from its template (`doc/todo/78`). A transfer function over CMYK, patterns, shadings, inline images or transparency. A level A target still takes no page of an attached file into a tagged document.

Teaching walks. The PDF/A walk's stages whose files changed were read again, corrected and stamped.

**Gates.** The three crates whole: 2730 passed, none failed, 38 skipped; the archive tests of the crates that depend on them: 143 passed. This is round 3545's proof too. A first run failed on one file whose graphics state is named through a chain of references, which the new code wrote at the link; it writes where the state stands now. Formatting, clippy with warnings as errors, rustdoc and the Windows lint are clean. veraPDF passes the files converted for these items. Conformance whole: 613 of 613.
