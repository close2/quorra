# Review 3440 — What a redaction covered is nowhere else

2026-12-27. A read-only audit of `73fa4580c` (round 3431, which mends review 3428; 28 files, all code in `pdf-transform`) in the worktree
`pdf-viewer-audit3440`, by a reader who did not write it. Nothing was built and no test was run: every finding rests on the code read, and
names the test a fix round writes first.

Findings: [findings.json](3440-what-a-redaction-covered-audit/findings.json). **2 high, 4 medium, 8 low.**

| id | severity | what | group |
|---|---|---|---|
| 3440-C01 | high | The search asks for the whole marked stretch and misses its words | G1 |
| 3440-C02 | high | One bar code printed twice, one above the other, is taken for a table | G2 |
| 3440-C03 | medium | A text attachment that spells its letters otherwise counts as searched | G1 |
| 3440-C04 | medium | The search costs every string times every marked stretch, now in every content stream | G1 |
| 3440-C05 | medium | Cutting a picture is not charged, and a page may have any number of them | G3 |
| 3440-C06 | medium | Whether a picture is plain is asked by decoding it again at every Do | G3 |
| 3440-C07 | low | A picture that asks for smoothing changes all over, and no line says so | G3 |
| 3440-C08 | low | Tag names, resource names and what an inline picture's dictionary adds are not read | G1 |
| 3440-C09 | low | A stand-in drawn by a Type 3 glyph keeps its entry, and the line does not say what it leads to | G2 |
| 3440-C10 | low | The other separations of a marked page are not named | G2 |
| 3440-C11 | low | A captured or templated document gives the same sentence for every page | G2 |
| 3440-C12 | low | A form that lies under a region and loses no mark keeps its point data | G3 |
| 3440-C13 | low | Bytes past the samples a picture states are written again | G3 |
| 3440-C14 | low | Tests that pass with their rule taken out | G4 |

**The patch should not land before C02 is mended**: it is the patch's own, it takes away a line the base gave, and the mend is one condition.
C01 is older. It should go in the same round, because two of the patch's new rules rest on it and ADR 10679 states more than the code does.
C05 and C06 are the patch's own costs and small mends. The rest may follow.

## The findings

**3440-C01, high. The search asks for the whole marked stretch and misses its words.** `removed_runs` makes one run of all that was taken in a row on a line, and `holds` answers yes only where a text contains the whole run. A person who marks `SECRET.` with its full stop has the run `SECRET.`, and a bookmark `SECRET` does not contain it. Mark the heading `3.2 Contract with SECRET` and the bookmark `Contract with SECRET` gives no line. Marking a whole line is the usual way to redact, and bookmarks usually repeat a part of a heading. The patch builds two new things on the same question. In a stream it writes, `/Span << /ActualText (SECRET) >> DP` and `(SECRET) foo` go only where `words_hold` says yes, so beside a marked `The SECRET plan` they stay in that very stream, and `still_says` asks the same question and is silent. ADR 10679 decision 2 says they lose "the strings that hold a removed word", which the code does not do.

*Rule:* ISO 32000-2 §12.5.6.23 ("they shall remove all traces of the specified content"); ISO 32000-2 §12.5.6.23 ("shall also be diligent in their consideration of all content that can exist in a PDF document"); ADR 10679 decision 2.
*Where:* crates/pdf-transform/src/redact/traces.rs:2393-2424 (`removed_runs`), 2432-2442 (`holds`), 2472-2477 (`words_hold`); crates/pdf-transform/src/redact/unread.rs:249-283.
*Against it:* Tried to refute from ADR 3725: it decides "the readback of each run of removed codes, one run per line", searched "as whole words". It gives no reason for refusing a text that is a part of the run, and does not list the cost. The search among bookmarks is older than this patch; the two rules for the stream that is written are new. Mend: also say yes where the text, trimmed of punctuation, stands as whole words inside a run. To keep it quiet, ask that of a text with a letter in it and at least four letters or digits, and for left-over strings of a written stream ask nothing at all but that it shares such a word.
*Test first:* crates/pdf-transform/tests/redaction_says_what_stays.rs: the page shows `(Contract with SECRET.) Tj` under the region. Rows: an outline item titled `SECRET`, an outline item titled `Contract with SECRET`, `/Dests << /SECRET .. >>`, and in the content `/Span << /ActualText (SECRET) >> DP`. For the first three a line names the place; for the last the output does not hold SECRET.

**3440-C02, high. One bar code printed twice, one above the other, is taken for a table.** `is_table` is new. It drops the count of rectangles where every column of them meets every row in one. A bar code has one row, but the same code printed on two labels, one above the other, has two rows of the same columns: 12 bars make 24 places, 12 columns times 2 rows. So do bars each written as an upper and a lower piece. Every bar can be read back from the clips or picture places that stay, and the report says nothing. On the base the same page gave the line "the places of 24 rectangles". ADR 10636 argues that a drawing "leaves some of them out, which is what draws it". That is true of a drawing made of equal cells and false of bars, whose widths and gaps are the drawing.

*Rule:* ISO 32000-2 §12.5.6.23 ("they shall remove all traces of the specified content"); ADR 10538 ("There is silence only where what was marked is nowhere in the written file").
*Where:* crates/pdf-transform/src/redact/kept.rs:128-142 (`is_table`, `says_nothing`), 160-172 (`rectangles`).
*Against it:* Tried to refute through `is_grid`: it asks that the places fill the box round them, which bars do not. `is_table` never asks about the gaps. Nor does `clip_filled` leave them out: each clip is filled from side to side. Such pages are rare; the finding is high because what was covered can be read back, no line says so, and this patch took the line away. Mend: ask that neighbouring columns touch, or that all gaps between them are alike, and the same of rows. The table of the test keeps its silence.
*Test first:* crates/pdf-transform/tests/redaction_says_what_stays.rs: the twelve clips of `a_drawing_made_of_rectangles_is_named`, once at y 15 with height 30 and once at y 55, all under REGION: one line with "the places of 24 rectangles". A second row with one-sample pictures instead of clips.

**3440-C03, medium. A text attachment that spells its letters otherwise counts as searched.** `reads_as_text` answers yes for any data without control characters, and then the report is silent if the words are not found byte for byte. Many text formats spell words in another way: a mail message in base64 or quoted-printable, with whole documents inside it; RTF; HTML and XML with character references; JSON with `\u00fc`; an EPS or SVG file with encoded data. A mail attached to a PDF portfolio is an ordinary case. The silence then says that the file was searched and holds nothing, which is what review 3428-C05 was about.

*Rule:* ISO 32000-2 §12.5.6.23 ("shall also be diligent in their consideration of all content that can exist in a PDF document"); ADR 10682 decision 1.
*Where:* crates/pdf-transform/src/redact/traces.rs:2446-2469 (`readings`), 2639-2663 (`searched`), 2689-2696 (`reads_as_text`).
*Against it:* Tried to refute through `readings`: it knows five character encodings and no escapes. `referred` reads character references, but only for rich text values. Mend without a reader for each format: a text counts as searched only where it holds no sign of another spelling (a MIME header `Content-Transfer-Encoding`, `{\rtf`, `%!PS`, `;base64,`, a character reference, a `\u` escape); otherwise its name joins the line.
*Test first:* crates/pdf-transform/tests/redaction_says_what_stays.rs: beside the rows of `an_attachment_nothing_can_be_read_in_is_named`, `mail.eml` with `Content-Transfer-Encoding: base64` and the body `U0VDUkVU`, and `a.html` with `&#83;ECRET`: each is named as not searched. Plain text without the word still gives no line.

**3440-C04, medium. The search costs every string times every marked stretch, now in every content stream.** `words_hold` builds five readings of a string and asks each about each run, and `holds` puts both text and run in small letters again every time. The patch asks this of every loose string, comment and property-list string of every content stream in the file (`searched`), and once more of each page it wrote, always with the runs of all pages (`look_outside`). 1 000 pages with 100 regions give up to 100 000 runs. With 50 such strings a page, which `/Lang` in marked content gives, that is 1 000 x 50 x 5 x 100 000 = 25 thousand million questions, each with two new strings: by arithmetic, not measured, of the order of an hour or more. Nothing counts this work and nothing stops it.

*Rule:* CLAUDE.md principle 3 ("Explicit memory and time budgets"); principle 2.
*Where:* crates/pdf-transform/src/redact/traces.rs:2432-2477, 2639-2663; crates/pdf-transform/src/redact.rs:5184-5232 (`look_outside`); crates/pdf-transform/src/redact/unread.rs:249-283.
*Against it:* Tried to refute through the walk's bound: `MAX_WALKED` counts one page's walk and ends before the search. The product is older than the patch for bookmarks and structure elements; the content streams are new. Mend: one search object made once from all runs, small letters done once, that looks for all of them in one pass (a map from first word to runs is enough); each page it wrote is asked about its own runs only where that says the same.
*Test first:* A unit test in crates/pdf-transform/src/redact/traces.rs that counts how often a run is compared: 1 000 strings and 1 000 runs that share no word, fewer than 10 000 comparisons.

**3440-C05, medium. Cutting a picture is not charged, and a page may have any number of them.** A cut picture is written with up to 2^20 samples, whatever its own size. The walk is charged for the picture as it was and for the block of samples under the region, and not for the grid that is written. A picture of one sample, placed 2 048 points a side so that it reaches the full 2^20, with a small region costs a few units of 268 million. Copies of one picture are held to 64, but different pictures are not counted. 10 000 pictures of one sample, a file of about 2 MB, ask for ten thousand million samples to be written and compressed; at 32 components of 16 bits the same file asks for 64 MB each. When all that is done, the read-back does charge the whole written grid, and from about 4 096 full-size grey pictures on it refuses the whole file and not the page.

*Rule:* CLAUDE.md principle 3 ("Explicit memory and time budgets guard against decompression bombs"); ADR 10539.
*Where:* crates/pdf-transform/src/redact/images.rs:176-190 (`clears_here`); crates/pdf-transform/src/redact/split.rs:64-86 (`cut`), 187-213 (`split_for`); crates/pdf-transform/src/redact.rs:1503-1557 (`clear_images`); crates/pdf-transform/src/redact/inline.rs:115-135.
*Against it:* Tried to refute through `MAX_WRITTEN` and `MAX_COPIES`: the first bounds one picture, the second the copies on one page. `MAX_WRITTEN` counts samples and not bytes. Mend: charge the bytes of the grid that is written, in `clears_here` and in `spliced_inline_image`, so that the page is refused by name before the work and by the same count that the read-back uses.
*Test first:* crates/pdf-transform/tests/redaction_says_what_stays.rs: a page of different pictures of one sample, each placed 2 048 points a side, as many as pass `MAX_WALKED` / 2^16, one region of 10 points: the page is refused by name (`redact/walked-content`) and no other page is. As a unit test: the charge of one cut picture is at least the bytes of its written grid.

**3440-C06, medium. Whether a picture is plain is asked by decoding it again at every Do.** `clear_image` now asks `is_plain` at every `Do` under a region, also where the placement was seen before and its clears are shared. For a picture without a codec that calls `image_stream`, which runs the whole filter chain. The memo behind it holds 4 MiB, so any larger picture is decoded anew each time: a grey page at 300 dpi has 8 MB. An ordinary scan is decoded once more in each walk and in the read-back. A page that draws one large, well compressed picture a thousand times in one place asks for a thousand decodes, and none is charged. ADR 10539 had one image read once. For a picture of more than 65 536 samples the answer is no without any data.

*Rule:* CLAUDE.md principle 2 and principle 3; ADR 10539.
*Where:* crates/pdf-transform/src/redact/images.rs:58-66 (`clear_image`), 101-111 (`is_plain`); crates/pdf-syntax/src/document.rs:92 (`DECODED_BUDGET`).
*Against it:* Tried to refute through the memo: it is there and is too small for the pictures that matter. The bound on samples is asked in `split::is_plain`, after the decode. Mend: ask the grid first, and keep the answer in `Read` beside the clears.
*Test first:* A test that reads `Document::decoded_streams` before and after a redaction of a page that draws a picture of 3000 by 3000 samples fifty times at one place: the number of misses does not grow with the number of `Do`.

**3440-C07, low. A picture that asks for smoothing changes all over, and no line says so.** A picture with `/Interpolate true` is smoothed between its samples. Written with each sample as many, it is smoothed only between the small pieces. A gradient made of two by two samples behind a page, a known trick, turns into four flat fields on the whole page, also far from the mark. ADR 10680 writes that down as a cost. The person who redacts is not told: `is_spilled` is about samples lost.

*Rule:* ISO 32000-2 §8.9.5.3 ("an attempt to produce a smooth transition between adjacent sample values"); principle 5: what the annotation did not identify is not its to change.
*Where:* crates/pdf-transform/src/redact/split.rs:241-249 (`cut_samples`); crates/pdf-transform/src/redact.rs:618-628 (the line).
*Against it:* Tried to refute from the clause: smoothing "is only a hint, and a PDF processor may ignore it". So the file stays right, which is why this is low. But this program does follow the hint when it draws, so its own page changes. Mend: one line where a picture with the entry was cut.
*Test first:* crates/pdf-transform/tests/redaction_says_what_stays.rs: a DeviceGray picture of 2 by 2 samples with `/Interpolate true` over the page, a small region: a line says that the picture is less smooth. The same without the entry gives none.

**3440-C08, low. Tag names, resource names and what an inline picture's dictionary adds are not read.** `settle` passes over every name before `BMC`, `BDC`, `DP` and `MP`, so `/SECRET BMC` stays in a stream that was cut, and a resource called `/SECRET` stays in the resources and in its `Do`. `skip_image` steps over a whole inline picture, so `BI /W 1 .. /Note (SECRET) ID` is not read either; where the picture is cut, `build_inline_image` copies the entry. No line says any of this. The draft names the first two as a doubt.

*Rule:* ISO 32000-2 §12.5.6.23 ("they shall remove all traces of the specified content"); ISO 32000-2 §7.8.2.
*Where:* crates/pdf-transform/src/redact/unread.rs:158-159, 184-189; crates/pdf-transform/src/redact.rs:4576-4615 (`build_inline_image`).
*Against it:* Tried to refute through `strings_hold`: it reads strings and the names of destinations, and no other name or key. Producers name tags and resources by kind and number, so it is rare. Mend: ask names with `words_hold` for the line alone, and leave them; drop from a cut inline picture what Table 91 does not list.
*Test first:* crates/pdf-transform/tests/redaction_says_what_stays.rs, rows of `words_nothing_shows_go_too`: `/SECRET BMC EMC`, `/XObject << /SECRET 7 0 R >>` with `/SECRET Do` clear of the region, `BI /W 1 /H 1 /BPC 8 /CS /G /Note (SECRET) ID x EI`: each is gone or a line names page 1.

**3440-C09, low. A stand-in drawn by a Type 3 glyph keeps its entry, and the line does not say what it leads to.** A Type 3 glyph's description may draw a form with `/Ref`. The removal takes the code and does not rewrite the description, and the line on glyphs says that the drawing stays. It does not say that the form in it leads to a page of another file, which may be embedded here: `cut` lists the forms and pictures the page wrote again and those of annotations, and none that a glyph draws.

*Rule:* ISO 32000-2 §8.10.4; §12.5.6.23; ADR 10678 decision 2.
*Where:* crates/pdf-transform/src/redact/proxies.rs:47-64 (`cut`); crates/pdf-transform/src/redact/kept.rs:222-234 (`glyph_taken`).
*Against it:* The other half of the draft's doubt 3 is refuted: `cell_draws` refuses the page for any form drawn by a tiling cell under a region ("its cell draws a form"), a nested cell included. The rest is a drawing no producer is known to make. Mend: add what the taken descriptions reach to `cut`.
*Test first:* crates/pdf-transform/tests/redaction_says_what_stays.rs: a Type 3 font whose glyph draws a form with `/Ref` to an embedded file, the glyph under the region: a line names the file.

**3440-C10, low. The other separations of a marked page are not named.** In a preseparated file one page of a document is several page objects, one for each ink, and `/SeparationInfo` names them all. A word printed in black and in a spot colour, marked on one plate, stays on the others. ADR 10678 says that the entry "is not read here"; the report does not.

*Rule:* ISO 32000-2 §14.11.4 ("the separations for a page shall be described as separate page objects"); ISO 32000-2 §12.5.6.23 ("shall also be diligent in their consideration of all content that can exist in a PDF document").
*Where:* crates/pdf-transform/src/redact/proxies.rs:128-159 (`sources_of_the_page`).
*Against it:* Tried to refute: the plates are pages that everybody sees, and a person who redacts the file pages through it. So it is low. Mend: a line that names the plates that have no mark.
*Test first:* crates/pdf-transform/tests/redaction_says_what_stays.rs: two pages with `/SeparationInfo << /Pages [3 0 R 9 0 R] /DeviceColorant /Black >>`, a region on the first: a line names page 2. With a region on both, none.

**3440-C11, low. A captured or templated document gives the same sentence for every page.** `sources_of_the_page` is asked for each redacted page and says a whole sentence each time. A form filled from a template on 100 pages, or a captured site, gives 100 lines that differ in a number, before the lines that need an answer. ADR 10538 has what is true of many pages said once, and `kept::pages` writes `3 to 7` for that.

*Rule:* ADR 10538 ("What a redaction keeps is always named, once and in few words").
*Where:* crates/pdf-transform/src/redact/proxies.rs:128-159; crates/pdf-transform/src/redact.rs:597-601, 797.
*Against it:* Tried to refute through a later join: `stays.extend(sources..)` takes them as they are.
*Test first:* crates/pdf-transform/tests/redaction_says_what_stays.rs: three redacted pages with one `/TemplateInstantiated /form`: one line that names pages 1 to 3.

**3440-C12, low. A form that lies under a region and loses no mark keeps its point data.** A viewport loses its `/PtData` where its box meets a region. A form loses it only where it is written again, which asks that one of its marks was cut. A form whose box meets the region, with the place under the region empty, keeps the values of the points there. The same patch cuts a stand-in by its box for the same reason.

*Rule:* ISO 32000-2 §12.10.5 ("extended data associated with points in the 2D space"); §12.5.6.23; ADR 10683.
*Where:* crates/pdf-transform/src/redact/frames.rs:218-228; crates/pdf-transform/src/redact.rs:347-348 (`STALE_FORM_ENTRIES`).
*Against it:* Tried to refute: `is_proxy` asks for `/Ref` and `/OPI` alone. ADR 10683 decision 1 says "A form that is cut", so the code does what it says; decision 2 gives the reason why that is too little.
*Test first:* crates/pdf-transform/tests/redaction_says_what_stays.rs, in `the_data_of_points_go`: the form with content `150 150 9 9 re f`: 40.125 is gone.

**3440-C13, low. Bytes past the samples a picture states are written again.** `image_grid` asks that there are enough samples and takes all the bytes there are. A picture whose `/Height` was lowered to crop it still has the rows below, and the cleared picture is written with them. The new cut drops them, so whether they stay depends on how large the samples are. An inline picture is the same.

*Rule:* ISO 32000-2 §12.5.6.23 ("they shall remove all traces of the specified content").
*Where:* crates/pdf-transform/src/redact.rs:4044-4122 (`image_grid`); crates/pdf-transform/src/redact/inline.rs:91-125.
*Against it:* Tried to refute: nobody sees those rows, so they were not under the mark, and a picture never marked keeps them too. That is why this is low. Mend: shorten the samples to rows times row bytes before they are cleared.
*Test first:* crates/pdf-transform/tests/redaction_says_what_stays.rs: a picture of 8 by 1 samples whose data are `LLLLRRRRSECRET`, partly under the region: the output does not hold SECRET.

**3440-C14, low. Tests that pass with their rule taken out.** Read, not run. (a) No test reaches the line for a picture that lost more than was marked: neither a JPEG 2000 picture nor one past 2^20 samples. (b) The row of two placements in `a_large_sample_is_cut_and_not_lost` asserts that one picture was cleared; pictures are counted by their object, so it is 1 whether or not there are two copies, and whatever is in them. (c) Nothing asks that a read-back finding a stand-in refuses the file (ADR 10678 decision 4). (d) A string before a word that is no operator is tested only with no words removed; the half that removes it has no test. (e) Cutting is tested at 1, 8 and 16 bits, and not at 2 and 4, nor with a `/Mask` picture on a grid of its own.

*Rule:* A test must fail with its rule taken out.
*Where:* crates/pdf-transform/tests/redaction_says_what_stays.rs (`a_large_sample_is_cut_and_not_lost`, `words_nothing_shows_go_too`); crates/pdf-transform/src/redact/split.rs:266-280; crates/pdf-transform/src/redact/unread.rs:310-343.
*Against it:* Each was looked for by word in the redaction tests. The two older tests of tiling cells were judged as well: they are stricter now, since every written sample is asked by its place, those the region only touches must be gone, and no piece may be wider than two points.
*Test first:* crates/pdf-transform/tests/redaction_says_what_stays.rs: (a) a signed or 24-bit JPXDecode picture of one sample over the page: the line; (b) read both pictures and ask (15, 15) and (150, 150) of each; (d) `(SECRET) foo` beside the marked word: gone; (e) rows of 2 and 4 bits, and a picture of 1 sample with a `/Mask` of 2 by 2.

## The draft's doubts

1. **`/Interpolate true` looks blockier.** Upheld, C07: the file is right and the person is not told. The picture's `/Measure` is no
   concern: a geospatial one gives its points in a unit square (Table 269), and nothing in Table 87 ties a scale to the count of samples.
2. **Cut to two points, and pictures only named.** Held as a choice. That the line has no test is C14.
3. **A stand-in in a tiling cell or a glyph.** The cell: refuted, the page is refused. The glyph: upheld, C09.
4. **Strings of an unknown operator go only where they hold a removed word.** The choice is held. The test for "hold" is not: C01.
5. **Not searched: separations, tag names, resource names.** Upheld, C08 and C10, both low.
6. **XFA is asked only for widgets that are objects.** Held: a direct widget's value is among the words looked for, and a packet that
   holds it is named by the search.
7. **Colour spaces of inline pictures in streams only searched.** Held: `scan` finds the end by `/L`, by arithmetic or by searching for `EI`,
   so at worst a line too many. No way to a missing line was found.
8. **One line more for each file with a binary attachment.** Held. One line for the file, with at most eight names, is what it takes.
9. **A plain picture past 65 536 samples gets no line.** Held: a bar one inch high at 600 dots an inch has some 7 000.

## The questions of the brief

- **Pieces of a picture.** There are none to have seams: it stays one picture on one unit square, with more samples. `/Decode`, a colour key,
  Indexed and Separation spaces and `/Intent` read values and are carried. A mask is cut on its own grid, and a pair with `/Matte` gets one
  size, also where two pictures share the mask, since each picture has its own copy of it. Turned and skewed placements are asked along
  their own sides. A picture placed twice with one placement covered keeps the producer's for the other.
- **What goes beyond the region.** Up to two points of a large sample; the better version of a stand-in for all of its area; all point data of a
  viewport. The report says the last two.
- **Operands.** The walk and the reader both take the last operands, so writing `()` for one nobody takes changes nothing that is drawn.
- **Growth.** One picture: 2^20 samples. A page: no bound, C05.
- **Gone with the rewrite, asked again:** earlier revisions, object streams, objects nothing leads to. Page labels, bookmarks, name trees and
  the strings of file specifications are searched, within C01.

## Read, and not read

**Read whole**: the commit's diff of all code and of the tests; `proxies.rs`, `split.rs`, `unread.rs`, `viewports.rs`, `frames.rs`, `tiling.rs`,
`verify.rs`, `marked.rs`, `type3.rs`; ADRs 3725, 10636 and 10678 to 10683; review 3428, the draft and its message.
**In part**: `redact.rs` (the diff, and lines 332 to 350, 480 to 680, 895 to 930, 1385 to 1557, 1960 to 2030, 3300 to 3650, 4040 to 4130, 4248 to
4470, 4576 to 4646, 4745 to 5160, 6640 to 6800); `traces.rs` (the diff, and 1200 to 1700, 2330 to 2850); `images.rs` (the diff, and 100 to 410);
`kept.rs` (the diff, and 85 to 240, 300 to 560, 660 to 720, 1165 to 1212); `placements.rs` (40 to 299); `forms.rs` (to 130); `named.rs` (100 to 206);
`inline.rs` (the diff); `grammar.rs` of `pdf-model` (to 420); `inline_image.rs` (139 to 289).
**Not read**: `mesh.rs`, `located.rs`, `paths.rs`, `paths_again.rs`, `painting.rs`, `shading.rs`, `selected.rs`, `certain.rs`, `deep.rs`, `overlay.rs`,
`parent_tree.rs`, `xfa.rs`, `annotations.rs`, `undrawn.rs`, `graphics_state.rs`, `stated.rs`, `straight.rs`, `regions.rs`, `traces/split.rs`; `text.rs`
beyond the diff; the older redaction tests but for the two that changed. The costs in C04 and C05 are arithmetic and were not measured.

## Fix groups

- **G1 the search for the words** (C01, C03, C04, C08): crates/pdf-transform/src/redact/traces.rs, crates/pdf-transform/src/redact/unread.rs, crates/pdf-transform/tests/redaction_says_what_stays.rs, doc/adr/3725, doc/adr/10679, doc/adr/10682.
- **G2 lines that are true and few** (C02, C09, C10, C11): crates/pdf-transform/src/redact/kept.rs, crates/pdf-transform/src/redact/proxies.rs, crates/pdf-transform/tests/redaction_says_what_stays.rs, doc/adr/10636, doc/adr/10678.
- **G3 pictures, their cost and what they carry** (C05, C06, C07, C12, C13): crates/pdf-transform/src/redact.rs (clear_images, image_grid), crates/pdf-transform/src/redact/split.rs, crates/pdf-transform/src/redact/images.rs, crates/pdf-transform/src/redact/inline.rs, crates/pdf-transform/src/redact/frames.rs, crates/pdf-transform/tests/redaction_says_what_stays.rs, doc/adr/10680, doc/adr/10683.
- **G4 tests** (C14): crates/pdf-transform/tests/redaction_says_what_stays.rs, crates/pdf-transform/src/redact/split.rs (its tests).

G1 to G3 share the test file, so one round takes them, C02 and C01 first.
