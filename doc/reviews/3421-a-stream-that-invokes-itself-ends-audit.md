# Review 3421 — A stream that invokes itself ends, read by somebody else

2026-12-27. A read-only audit of round 3392 (`3afdaa469`; ADRs 10506 to 10510): the cut of a content stream that invokes itself, the
allowances of readers nobody watches, JPEG 2000 images whose opacity has another depth, the default colour spaces of a form without
`/Resources`, and a page's own output intent at part 4. It was worked in `pdf-viewer-audit3421` at `3afdaa469`. Nothing was built or
run: the findings rest on the code and the clauses read, and each names the test a fix round writes first.

Findings: [findings.json](3421-a-stream-that-invokes-itself-ends-audit/findings.json). **1 high, 7 medium, 3 low.**

**The patch should not be gated as it stands.** C01 changes what the patch draws and C02 loses a file it used to archive; both are mended
first. C03 to C07 change the same functions and are cheaper before the gate than after it.

| id | severity | what | group |
|---|---|---|---|
| 3421-C01 | high | A form that draws itself moved or smaller loses every round after the first; the base drew them | G1 |
| 3421-C02 | medium | A page that lists a form and never draws it makes the whole document refused | G2 |
| 3421-C03 | medium | Forms are copied for each page and not for each set of colours; past 256 the document is refused | G2 |
| 3421-C04 | medium | A form in a form, or in an annotation, whose pages' defaults differ is refused with no way on | G2 |
| 3421-C05 | medium | One form with six patterns still invokes itself without end in the window | G1 |
| 3421-C06 | medium | A page's PDF/X intent is held to the validity asked of a PDF/A one | G3 |
| 3421-C07 | medium | A page's profile short of a tag refuses the document in every profile | G3 |
| 3421-C08 | medium | A PDF/UA claim is kept where the survey stopped at its allowance | G4 |
| 3421-C09 | low | A finite file whose patterns differ only at the third level is cut, and its page is blank | G1 |
| 3421-C10 | low | An Indexed image of 3, 5, 6 or 7 bits beside deeper opacity gets a wrong `/Decode`, and the proof holds | G5 |
| 3421-C11 | low | Three parts of the change have no test that fails without them | G6 |

## The two that matter most

**3421-C01.** ISO 32000-2 §8.10.1 has a form produce the same results each time, "subject only to the graphics state at the time it is
invoked". The matrix and the clip are part of that state, and the cut leaves both out of what it compares. ADR 10506 says that what is
left out cannot end a chain. The clip can: a form that draws a square, moves right and draws itself has ten squares inside its `/BBox`
and then nothing. All ten were drawn before, and one is now. The mend compares matrix and clip too, and gives rounds begun in another
state a count for each page, so that two self-invocations in a form still end quickly. The same count ends C05.

**3421-C02.** One function asks which pages *list* a form and the other which pages *draw* it. Where they differ, the form is taken out of
the first plan and never enters the second, and the output fails the requirement. The page that lists it need not draw anything with it.

## The golden line of issue19800.pdf

Two forms draw the same line of text and then each other, at half the size, moved by (25, 25). Nothing in the standard forbids that; ADR
0793 had read it so. By §8.10.1 steps b) to d) the page shows the line at 24, 12, 6, 3, 1.5 points and on, each inside the last, until
a round is smaller than a pixel. The clause leaves nothing open here, so there is no choice to state: only where a reader may stop is
its own to choose (Annex C). The new line shows three sizes. That number comes from the text size being 0 before the first `Tf`,
which makes the first round another state in the key; the same file without text would show one. The line should go back to the one at
`05c8b43e7`.

## The doubts of the brief

1. **An honest page drawn otherwise.** Yes: C01, and C09 for a file made to show it. Never cut: C05; it ends at a million streams where
   nobody watches, and not at all in the window. Resources are decided by the stream (a form without its own reads the page's, never its
   invoker's), a soft mask is run at its `gs` and not when a mark is painted, and optional content is compared. These hold.
2. **The golden line.** It should not have moved; see above.
3. **Allowances.** No ordinary document reaches a million streams on a page. The comparisons in the converter then answer "not
   compared", which is a sentence; the PDF/UA check says nothing (C08).
4. **JPEG 2000.** Colour of 8, 4 and 16 bits, opacity of 1, 8, 12 and 16, premultiplied opacity and channels of unequal depth hold. The
   proof reads the decoder's own integers and checks their field by the length. The `/Decode` beside them is not proved (C10).
5. **Default colour spaces.** C02, C03 and C04.
6. **Page-level output intents.** C06 and C07. The restated profile and an entry naming nothing hold.
7. **The joins.** Between `05c8b43e7` and the commit's parent no source file of this commit was touched. Only the ledger and the teaching
   stamps were, in other rows.
8. **Tests and cost.** C11. What every form pays is two short comparisons of a few words with the streams it stands inside, 64 at most;
   dictionaries are compared only where the same stream comes back under a Type 3 font read twice.

## Doubts not filed

- A copy of a form keeps its `/StructParents`, and an element's `/Stm` or `/OBJR` goes on naming the original, which the second page
  no longer draws. ADR 2523's copies already do so; this change makes more of them. It wants a finding of its own against that ADR.
- The key compares whether text shows even where no Type 3 font is in force, which costs one more round and decides nothing.
- `graphics/destination-profile-…`, the catalog's two rows, reach a PDF/X entry as C06's do. They are older and are mended with it.

## What was read, and what was not

Read whole: the diff of the commit's source and tests, `closed_chain.rs`, `tests/closed_chains.rs`, ADRs 10506 to 10510, the record, the
message and the queue notes of round 3392, and `issue19800.pdf`. In part, around the changes: `run.rs` 55–210, `markless.rs` 60–600 and
660–710, `xobject.rs` 255–520, `cell.rs` 55–330, `tiling.rs` 1–120, `type3.rs` 60–175, `remembered.rs` 1–140 and 345–380, `soft_mask.rs`
285–360, `jpx.rs` 177–440, `transcode.rs` 300–470, 561–640 and 690–1010, `reader_resources.rs` 338–900, `rewrite.rs` 3380–3470 and
3500–3860, `values.rs` 1225–1360, `reaching.rs` 25–220, `sites.rs` 3560–3680, `destination.rs` 87–181, `pdfua/content.rs` 1–140,
`survey/xobjects.rs` 30–215 and 265–300, and the output intent functions of `table/graphics.rs`. Clauses: ISO 32000-2 §8.10.1 and
§8.7.3.1 with Table 74, §7.8.3, §8.6.5.6; section 6.2.3 of ISO 19005-2 and 19005-4, and section 6.2.2 of the latter.

Not read: the rest of those files; the decoder in the confined worker, so subsampled and signed channels were followed only from the
raster it hands over; the ledger's changed rows beyond the sentences on ADR 10506; `quorra-draw` beyond its diff; `redact`'s own walk of
forms; the ICC editions' tag clauses; `pdf-archive`'s survey beyond what is named above. ADR 0793 was read but for its last lines.

## Fix groups

1. **G1, where a chain is cut** (C01, C05, C09): `closed_chain.rs`, `run.rs` and `markless.rs` of `pdf-model`, `closed_chains.rs`, the
   golden line, ADR 10506 and the ledger's rows that cite it.
2. **G2, a form's page colours** (C02, C03, C04): `reader_resources.rs`, `rewrite.rs`, `rewrite/reader_resources.rs` and `prepare.rs` of
   `pdf-archive-convert`.
3. **G3, a page's output intent** (C06, C07): `table/graphics.rs` of `pdf-archive`; `sites.rs`, `destination.rs` and
   `decision/colour_and_graphics.rs` of the converter. Its tests share `a_pages_own_colours_kept.rs` with G2.
4. **G4, a survey that stopped** (C08): `pdfua/content.rs` and `pdfua.rs` of `pdf-model`.
5. **G5, a JPEG 2000 index** (C10): `transcode.rs` and `deep_jpx.rs`.
6. **G6, tests alone** (C11): `photographed.rs`, and `deep_jpx.rs` with G5.
