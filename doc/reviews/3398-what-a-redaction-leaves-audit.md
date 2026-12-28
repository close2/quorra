# Review 3398 — What a redaction leaves

2026-12-27. A read-only audit of round 3380 (`b16ff4e67`; ADRs 10450 to 10456): objects a page draws more than once, the report's word
on what is kept, arrays that are not all numbers, the measuring of Type 3 glyphs, and what comes with an inserted page. It was worked in
the worktree `pdf-viewer-audit3398` at `b16ff4e67`. Nothing was built or run: the findings rest on the code read, and each names the
test a fix round writes first.

Findings: [findings.json](3398-what-a-redaction-leaves-audit/findings.json). **3 high, 5 medium, 2 low.**

| id | severity | what | group |
|---|---|---|---|
| 3398-C01 | high | A form also held by a clear tiling cell or Type 3 font is kept whole, and is no longer named | G1 |
| 3398-C02 | high | A placement at alpha 0, in a hidden group or in a mask's group counts as shown, so the kept original is unsaid | G1 |
| 3398-C03 | high | A placement covered by a later mark counts as shown, so the kept original is unsaid | G1 |
| 3398-C04 | medium | Two placements cut differently: the report says the marked samples stayed, and they went | G1 |
| 3398-C05 | medium | What was marked at one placement stays in the copy of another that nobody sees, unsaid | G1 |
| 3398-C06 | medium | A form with a hidden section of its own counts as shown whole | G1 |
| 3398-C07 | medium | Hashing and decoding grow with placements times samples and are charged to nothing | G1 |
| 3398-C08 | medium | A glyph is measured again for every line width, charged to nothing | G1 |
| 3398-C09 | low | A second set of array readers; its /Decode and shading /BBox halves have no test | G2 |
| 3398-C10 | low | A link's /SD brings the structure tree in with an inserted page | G3 |

**The patch should not be gated as it stands.** Cutting each placement for itself is right, and the cuts were found sound. What is
wrong is the word on the original that stays. C01 to C04 are to be mended first.

## The three that matter most

All three end the same way: the redaction reports success, and what a person marked is whole in the written file. §12.5.6.23 asks
to "remove all traces of the specified content". ADR 10450 keeps an original for the placement the region missed, on the ground that a
reader still sees it there. The report may be silent only where that is certain.

**3398-C01** is a regression. A form reached from a cell or a glyph no walk enters was named before this commit. It is now cut as a
placement's copy, which the report skips, and the note that would name it is made for images only.

**3398-C02** asks too little before it calls a placement shown. The alpha in force is never asked, and inside a transparency group
the state outside has been reset.

**3398-C03** is the gap round 3380 reported. A white rectangle over a picture is a common way to hide it. Before the commit the samples
under it were cleared with the others; now they stay, and only an ADR says so. Nothing need be measured to mend it: a later paint whose
box meets the kept placement makes it uncertain, and what is uncertain is named.

## Whether the tests are red with their fix taken out

Read, not run. The tests of images, masks, shadings and forms drawn twice, of layers, of the clipping modes and of left-out pages would be
red. The gaps:

- The two tests of placements cut differently do not read the warnings, which hides C04.
- The cell and the glyph are tried with an image alone, which hides C01.
- No test has an alpha, a soft mask or a later mark over the kept placement.
- No test reads a /Decode or a shading's /BBox that is not all numbers (C09).
- The test of the glyph's measuring declares no `d1` box, and holds that a new width measures again (C08).

## What was attacked and held

- **The marked samples in other places.** The page's thumbnail, /Alternates, /Metadata, an earlier revision, and the masks of a picture
  go with it. Object streams are written anew.
- **Other pages and appearances.** An image or form another page or an annotation draws is copied, and its original is named, truly.
- **A cell that would need a copy** is refused by name. Nothing is written, so nothing stays.
- **Two sets of samples with one hash** share a copy cleared under both: more is lost, never less.
- **Masks** follow the picture that names them, also where two pictures name one.
- **Inline images** are cut in the stream's own edit; shadings and patterns that stay are named.
- **The clipping modes** follow §9.3.6: a glyph that is empty adds nothing to the clip.
- **The key of the glyph's box** leaves out nothing the answer depends on within a walk.
- **ADR 10456's sentence** is true for a placement the region missed and that lies on a layer.
- **Lost rather than kept.** A cell or a glyph without /Resources that names an image by the page's may lose marks nobody chose. ADR
  10450 says so.

## Read, and not read

Under `crates/pdf-transform/src/`. Whole: `redact/{placements,forms,frames,certain,stated,tiling,undrawn,selected,marked,
graphics_state,text,type3,shading,painting}.rs` and `verify.rs`. In part: `redact.rs` (the plan, the walk, the writing and the report),
`redact/images.rs` to line 640, `redact/located.rs` to line 819, `redact/traces.rs` (the search for survivors), `redact/mesh.rs` (its
/Decode), `update.rs` (the carry). Of the tests, the new ones. The seven ADRs and the readers in `pdf-model` and `pdf-colour` that C09
names.

Not read: the rest of those files, `redact/{inline,deep,overlay,annotations,parent_tree,paths,xfa}.rs`, and the change to the
conformance ledger, whose quotations were not checked.
