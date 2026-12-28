# Review 3403 — What is said of what stays

2026-12-27. A read-only audit of round 3399 (`28dfdfb11`; ADRs 10538 and 10539, and 10450, 10452, 10454 and 10456 as corrected), which
mends review 3398: what a redaction's report names of the marked content that stays in the file, what reading it costs, and a go-to
action without its structure destination. It was worked in the worktree `pdf-viewer-audit3403` at `28dfdfb11`. Nothing was built or run:
the findings rest on the code read, and each names the test a fix round writes first.

Findings: [findings.json](3403-what-is-said-of-what-stays-audit/findings.json). **3 high, 4 medium, 3 low.**

| id | severity | what | group |
|---|---|---|---|
| 3403-C01 | high | A later glyph of width 0, or past its stated box, covers the kept picture, unsaid | G1 |
| 3403-C02 | high | An annotation drawn outside its /Rect covers the kept picture, unsaid | G1 |
| 3403-C03 | high | A hidden Type 3 code counts as showing its description | G1 |
| 3403-C04 | medium | A left-over operand before `BDC` hides a layer from the walk, and a sequence's /Alt | G1 |
| 3403-C05 | medium | A 600 dpi A4 scan with 121 marks is refused, and an A0 one with 7 | G2 |
| 3403-C06 | medium | A mark that a cell paints over itself stays, unsaid | G1 |
| 3403-C07 | low | Inline images are read outside the bound | G2 |
| 3403-C08 | low | One object gets a line for every page, and two sentences say more than is known | G1 |
| 3403-C09 | low | An action is said to go by a /D that is lost | G3 |
| 3403-C10 | low | Seven conditions of the list have no test | G1 |

**The patch should not be gated as it stands.** C01 to C03 are to be mended first. The turned question is right, and each of the three is
a place where a line of the list is answered by a box that is too small, or not asked at all. The mends are small and may only add lines
to the report. The patch is better than its base in every case read but C05, where a page that was written is now refused.

## The draft's doubts

1. **More is said than has to be.** Bounded: only objects that a region cut are named. What is excessive is the repetition, page by page (C08).
2. **The rates.** The rate for reading is sound for an honest page. The charge for testing is not, because the work itself is too large (C05).
3. **Text three times its box.** Refuted by an input: C01.
4. **A hidden Type 3 code.** Refuted by an input: C03.
5. **"May stay" without comparing.** True as said, since "may" claims nothing. With many pages it is the line of C08.
6. **"Another page or appearance" for a glyph's resources.** Confirmed, and harmless: C08.

## The list, line by line

1. **A picture, or named.** Holds for forms. A cell is a stream too, and is let off (C06).
2. **The picture's dictionary.** No hole found. /Alternates, /OPI, /OC, /SMaskInData, masks and /Decode are all outside the list.
3. **The streams between.** Holds, but for the operand before `BDC` (C04). Any layer, on or off, by an event or a usage, counts as hiding.
4. **Opaque under Normal.** No hole found. Transfer functions, halftones and black generation are not on the list and so are named.
5. **Upright, on the page, in the clip.** No hole found. /Rotate, /UserUnit and the crop box act on both placements alike, and a clip
   that is no rectangle, or is made of text, counts as hiding.
6. **No smaller.** Holds. A quarter turn swaps the sides and the pixels with them.
7. **Nothing after it.** Paths, shadings, pictures, inline images and patterns are met by boxes that enclose them. Text (C01) and
   annotations (C02) are not.

## What was attacked and held

- **Equal placements cut once.** A cut depends on the transform and the page's regions alone. The resources that name a colour space, and
  who owns the picture, are part of the key; clip, colour, soft mask and layer change no sample that is destroyed.
- **An unmarked picture losing samples.** None found. A placement the region missed keeps the producer's object in every plan.
- **Copies that lost different samples.** The comparison is by sample, over all versions, and takes a certain one for what it shows only.
- **Two pages.** An original kept for another page is named on the page that cut it.
- **The overlay.** A redaction's /RO makes every placement uncertain; /IC and /OverlayText are not drawn.
- **The quotations** the commit adds, of §12.5.6.23 and of a shading's /BBox, are verbatim.

## Read, and not read

Whole: the commit's changes to the code, `redact/{kept,certain,placements,forms,frames,graphics_state,tiling,marked,verify}.rs`,
`tests/redaction_says_what_stays.rs`, ADRs 10538 and 10539. In part: `redact.rs` (its lines 580 to 700, 890 to 1010, 1505 to 1610, 1640
to 1810, 2060 to 2110, 3186 to 3525 and 4130 to 4275, and the new unit tests), `redact/images.rs` to line 470, `redact/text.rs` from
line 345 and lines 100 to 130, `redact/painting.rs` to line 262, `redact/inline.rs` to line 80, `redact/shading.rs` lines 30 to 130,
`redact/undrawn.rs` but for its last search functions, `redact/overlay.rs` to line 110, `update.rs` (the carry), `merge.rs` and `split.rs`
(destinations). In `pdf-model`: how a glyph's box, a `BDC`, and an annotation without an appearance are read.

Not read: `redact/{located,mesh,deep,annotations,paths,paths_again,parent_tree,selected,straight,type3,xfa}.rs`, the rest of the files
above, the older redaction tests but one, and the ledger's notes beyond the lines the commit changed. No line count was taken on real files.
