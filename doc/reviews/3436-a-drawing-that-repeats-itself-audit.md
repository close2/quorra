# Review 3436 — A drawing that repeats itself smaller, read by somebody else

2026-12-27. A read-only audit of round 3422 (`f301aec93`; ADRs 10506 to 10510 as corrected), which answers review 3421: streams that
invoke themselves, forms in tiling cells, a form's page colours in the PDF/A converter, a page's own destination profile, and the PDF/UA
check. It was worked in `pdf-viewer-audit3436` at `f301aec93`. Nothing was built or run: the findings rest on the code and the clauses
read, and each names the test a fix round writes first.

Findings: [findings.json](3436-a-drawing-that-repeats-itself-audit/findings.json). **2 high, 3 medium, 6 low.**

**The patch should not be gated as it stands.** C01 and C02 are both new with it, both in the converter, and both small to mend. The part in
`pdf-model` can go as it is.

| id | severity | what | group |
|---|---|---|---|
| 3436-C01 | high | Telling two default colour spaces apart follows every reference with no budget: a file of 1 KB never ends | G1 |
| 3436-C02 | high | A page's profile is replaced in its own object, so ICC colours that name the object move, told as no loss | G2 |
| 3436-C03 | medium | The 32 MiB of copies do not count tables: 1.2 MB of input can ask for 1.1 GB | G1 |
| 3436-C04 | medium | An annotation on pages of two sets is not refused; the first page is recoloured in silence | G1 |
| 3436-C05 | medium | A page's scanner profile is replaced at a loss where the document's is kept as a default colour space | G2 |
| 3436-C06 | low | Whether a replaced profile moves colours is asked of the whole document | G2 |
| 3436-C07 | low | The profile named with `--output-intent-profile` is not used for a page, and nothing says so | G2 |
| 3436-C08 | low | An object reference held as an object of its own does not follow its page's copy | G3 |
| 3436-C09 | low | Two states with one RGB colour in two colour spaces count as one, and a round is lost | G4 |
| 3436-C10 | low | Text in a tiling cell is recorded as hidden where only the first tile hides it (older) | G5 |
| 3436-C11 | low | Four refusals and bounds, and the count over a divided page, have no test | G1 |

## The two that matter most

**3436-C01.** `resolved` writes a default colour space out as text and follows each reference anew, twelve deep. Ten references to ten
references, eleven times over, are 10^11 visits and their text in memory. The base compared the dictionaries as they were written.

**3436-C02.** ISO 32000-2 §8.6.5.5 admits a scanner's profile in an `ICCBased` space, and ISO 19005-4 section 6.2.3 does not admit it in an
output intent. Where a page uses one stream for both, the replacement is written over the stream and the page's ICC colours change with
it. Only device colours are asked about, so the row costs nothing and every profile writes the file. The replacement belongs in an object of
its own. The document's profile is replaced the same way (ADR 9816, older) and wants the same mend.

## The questions of the brief

1. **What pages draw.** The rule is right: §8.7.3.1 replicates the cell, and only clips the cell made travel with it. Traced and
   holding: a cell its `/BBox` cuts, one turned or skewed (the bound is the rectangle around the clip, never too small), a cell in a cell
   (the inner region replaces the outer and is put back), a stroke (the region is the clip in force, which may be none), text painted with a
   pattern, steps smaller than the box, optional content, and a mask's group, whose clips never meet the cell's region and which is then
   read. An error here reads a form for nothing and draws nothing wrong. Not one case was found where a mark is drawn that §8.7.3
   does not want. Still lost is only the record of C10. The golden line of `issue19800.pdf` is again the one at `05c8b43e7`, all three digests.
2. **The whole state.** Taken as equal though the picture differs: C09. Taken as different though it is the same: a transfer
   function, black generation or an uncoloured pattern's tint selected again in each round. Such a form forks to the count and is then
   named. No honest page reaches the count without forking, since each stream begun outside a round brings 64. A drawing that forks and
   shrinks for ever is stopped depth first, so its first corner is finished to nothing and its later ones stay empty. The page says so.
   Nothing here hangs: at most 8 192 rounds and 64 for each stream begun outside, each the cost of its stream, with 64 comparisons of at
   most 512 steps. A form of a million operators that forks asks for some 8 × 10^9; that is less than the fan-out of different
   forms ADR 1809 leaves to the person, and nobody watching has ADR 10507's allowance.
3. **Page colours.** C01, C03, C04. A form of a form, an annotation and a page, a mask and a pattern hold; a glyph is refused where one
   dictionary was written for two sets. Appearance states that are not shown and masks are in the survey, so none loses its page's
   colours. What a copy's rewrites count is counted again for the copy, as ADR 2523's are: the places written, not the faults found.
4. **A page's profile.** C02, C05 to C07. The loss is in all five profile files; `as-shown`, `at-least-a-scan` and `state-every-loss` take
   it and the strict ones do not, which is what each is for. What they do not say is C05's other way.
5. **`ContentUnread`.** Right. See doubt 5.
6. **The merge with `40aea24ea`.** Checked by merging the two trees without a checkout. The notes are right for the code: one place in
   `decision.rs`, three in `prepare.rs`, both sides kept. The ledger conflicts in four rows, as the notes say. In rows 8.6.5.6 and
   14.11.5 `code`, `test` and `note` conflict together, so each list is joined and not chosen. The type-check of the tree is still owed.
7. **Tests.** C11. C08's test does not compile on the base; it fails when the line that pushes `ContentUnread` is taken out.

## The doubts of the draft

1. Forms in tiling cells: right by the clause; the golden walk is still owed.
2. A forking chain: bounded, in the numbers above.
3. A copy's `/StructParent`: right. The entry of the parent tree is one element for all the copies, as it was for the one object, and the
   element names each copy on its page. C08 is where it does not.
4. More than 256 forms, or nested ones, that name resources: refused by name, as ADR 10509 says. Not a finding of this change.
5. A page past `MAX_SHOWN_BYTES`: its fonts are judged by no rule, so the claim is not known and the answer is right. Sixteen MiB of
   different strings on one page is no ordinary file. The sentence says that the content was not read to its end, which is not
   true of that case; it is worth a word when the file is next open.
6. Two supplied documents importing each other: the depth bound ends them, and the ADR says so.
7. `drawn_twice.rs` and `quorra-draw`: still without a test, as review 3421 has it (C11 there).
8. `note_clipped_text`: a finding, C10.

## For the rounds beside this one

- **3417 (fonts).** C10 is in `content/text/show.rs`. A Type 3 font can now be written twice, its copy made from the source's object by
  `copy_in_colours`: what a plan holds under the font's number is applied to the copy by `rewrite`, and what it holds in `added` is not.
- **3437 (`numbered.rs`).** Two sentences name objects by the source's number: a page's replaced profile (`sites.rs`,
  `PageProfiles::answer`) and the document's (`rejected_destination.rs`, `sentence`). After C02 is mended, a replacement is an object of
  its own.

## What was read, and what was not

Read whole: the commit's diff of the sources and tests of `pdf-model` and the converter, the profiles, the two mitigation documents;
`closed_chain.rs`, `page_colours.rs`, `closed_chains.rs`, `a_pages_own_colours_kept.rs`, `pattern/repeat.rs`, `pattern/tiling.rs`,
ADRs 10509 and 10510, review 3421, the draft and the message. In part, around the changes: `run.rs` 40–240, `pattern/cell.rs` 60–324,
`pattern.rs` 180–560, `xobject.rs` 215–520, `markless.rs` 380–560, `marked.rs` 425–560, `content.rs` 215–365, `show.rs` 200–290,
`display_list.rs` 1842–1897, `pdfua/content.rs` 40–150, `survey/xobjects.rs` 1–260, `survey/pages.rs` 60–330, `rewrite.rs` 3195–3300
and 3535–3860, `sites.rs` 3520–3740, `destination.rs` 100–243, `rejected_destination.rs`, `prepare.rs` 900–990 and 4085–4215,
`prepare/colour_and_graphics.rs` 461–580, `rewrite/streams.rs` 45–90, `rewrite/values.rs` 452–500 and 1325–1375, ADR 10506 from its
options on. Clauses: ISO 32000-2 §8.6.5.5, §8.6.5.6, §8.6.6.3, §8.7.3.1, §8.10.1, §12.5.2, §14.7.5.2 and §14.7.5.3 with Tables 357 and 358.

Not read: the text of ISO 19005 itself, which is not in `doc/md/` (its section 6.2.3 is taken from the rows and the ADRs); `divide.rs`
beyond its diff; `soft_mask.rs` beyond its opening and its calls of `run`; the ledger's rows beyond their conflicts; the teaching stamps;
what `added` holds under a source number for the kinds of object that are now copied; `raster_golden.tsv` beyond its one line.

## Doubts not filed

- Between a page and a form, an object that `added` replaces under its own number would be copied as the source has it. No kind that
  stands there was found among them, and not every preparation was followed.
- A copy's number is reserved and written even where no default is written in the end; nothing names it then.

## Fix groups

1. **G1, the copies for a page's colours** (C01, C03, C04, C11): `page_colours.rs`, `a_pages_own_colours_kept.rs`, ADR 10509.
2. **G2, a page's profile replaced** (C02, C05, C06, C07): `destination.rs`, `sites.rs`, `decision.rs`, `prepare.rs`, `rewrite/streams.rs`,
   `rewrite/values.rs`, the profiles, ADR 10510.
3. **G3, content items held elsewhere** (C08): `rewrite/reader_resources.rs`.
4. **G4, the state compared** (C09): `closed_chain.rs`, `closed_chains.rs`, ADR 10506.
5. **G5, text clipped in a cell** (C10): `content/text/show.rs`, `replaced_text_ledger.rs`; after round 3417.

G1, G2 and G3 share the test file `a_pages_own_colours_kept.rs`. Before the gate: C01 and C02; C03 and C04 are in C01's file.
