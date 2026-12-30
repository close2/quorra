# 3517 — What was changed after a signature is drawn too

2026-12-30, `pdf-viewer-lane3`, branch `round-3517`, on `7ac23c4e5`.

- **Part two of finding what was changed after a signature: the pictures.** Both versions of a page are drawn by the processor, with what lies over the page and without. A dot counts where the lightness of a small area around it moved by an eighth, or its colour did in an area twice as wide
  ([ADR 11397](../adr/11397-a-difference-counts-where-an-area-moves-and-not-where-dots-do.md)). A scan stored again with loss is no place and is told as stored again; one digit changed in it is a place at the digit
  ([ADR 11398](../adr/11398-a-picture-stored-again-is-drawn-alone.md)). Each place says whether it is to be seen.
- **A later signer's box says whether it covers something that was drawn**, not only words ([ADR 11399](../adr/11399-a-box-covers-what-looks-another-way-because-of-it.md)).
- **Reports of the interpreter that hide nothing** no longer make a page *cannot say* ([ADR 11400](../adr/11400-a-report-that-leaves-every-mark-hides-nothing.md)).
- **Seven documents more** in the crate's tests: two boxes over a scan, a scan changed under a cover, two scans put through a JPEG's own arithmetic, two pages with an operator that does not exist.
- **Not here**: the locked worker with its time and memory (part three). Nothing calls the crate yet.

**Gates.** Tests of `pdf-difference`: 34 run, 34 passed; nothing in the workspace depends on it. Formatting, clippy of `pdf-difference` and `conformance` with every target and warnings as errors, rustdoc and the Windows lint: exit 0. Conformance: 609 of 609 without `records`, which ran after
this paragraph. The fuzz target `what_changed`, without the sanitiser: 241 runs in 421 seconds, no crash, 220 seeds from 48; the first 155 seconds or so went to the seeds alone. With the sanitiser it got through its seeds in 406 seconds and no further. Three stages of the teaching walks were read again for the
crate map's one changed row, and stamped. Not run: counted `launch_path`, for no crate of the launch path was touched, and every other walk.
