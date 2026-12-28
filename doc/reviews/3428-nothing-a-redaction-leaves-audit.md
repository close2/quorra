# Review 3428 — Nothing a redaction leaves is unsaid

2026-12-27. A read-only audit of `5915f1250` (round 3420, which mends review 3418; 20 files, all code in `pdf-transform`) in the worktree
`pdf-viewer-audit3428`, by a reader who did not write it. Nothing was built and no test was run: every finding rests on the code read, and
names the test a fix round writes first.

Findings: [findings.json](3428-nothing-a-redaction-leaves-audit/findings.json). **1 high, 4 medium, 6 low.**

| id | severity | what | group |
|---|---|---|---|
| 3428-C01 | high | A cut proxy form keeps its /Ref, and the page it stands for stays whole | G1 |
| 3428-C02 | medium | Words that no operator shows stay in the content stream that was written anew, unsaid | G1 |
| 3428-C03 | medium | One large sample goes black far outside the region, and the report does not say so | G2 |
| 3428-C04 | medium | A 3D annotation's artwork, and what an annotation written in place attaches, stay unsaid | G1 |
| 3428-C05 | medium | A file that could not be searched is passed over as if it held nothing | G1 |
| 3428-C06 | low | Point data of a viewport and of a form stay | G1 |
| 3428-C07 | low | Words written as names are not searched | G1 |
| 3428-C08 | low | A shared look that draws nothing is said to hold what was marked | G3 |
| 3428-C09 | low | Four photographs, or four shaded cells of a table, are called a possible bar code | G3 |
| 3428-C10 | low | Copies are compared pair by pair, and the sample test runs to its end | G3 |
| 3428-C11 | low | Rules that a test would not miss | G2 |

**The patch should not land before C01 and C03 are mended.** C03 is the patch's own: where a mark had to cover the middle of such a picture, any mark on the page now clears it. C01 is older, but
it is a leak, and its first mend is one key in a list. The rest may follow. What the patch set out to mend is mended: no way was found
round its rule for forms, pictures, patterns, fonts and page content.

## The findings

**3428-C01, high. A cut proxy form keeps its /Ref, and the page it stands for stays whole.** A reference XObject is a form whose stream is a stand-in for a page of another PDF file, which may be in this file "as an embedded file stream". The removal cuts the stand-in and `build_form` copies every entry of the form that is not in `STALE_FORM_ENTRIES`: /PieceInfo, /LastModified, /Metadata and /AF. /Ref is not in the list. So the written form still names the target page, the embedded file is carried with it, and a reader that imports the page draws the covered content again over the cut. This project's own reader does so when it is given the target file (ADR 1101). No line says any of it: `marked` knows the form as cut and in place, and the search for words reads the embedded file's bytes, in which the page is compressed. A form whose stand-in draws nothing under the region is not cut at all, though the page it stands for may be drawn there. A form's /OPI (Table 93), which names the original file of a proxy, stays as well; an image's is dropped for that reason (ADR 3948).

*Rule:* ISO 32000-2 §12.5.6.23 ("they shall remove all traces of the specified content"); §8.10.4 ("Those PDF processors that do implement reference XObjects shall use the proxy in place of the imported content if the latter is unavailable").
*Where:* crates/pdf-transform/src/redact.rs:333-349 (the STALE lists), 6395-6445 (`build_form`); crates/pdf-transform/src/redact/frames.rs:120-245 (`run_form`).
*Against it:* Tried to refute by a refusal: no file of the redaction mentions /Ref; the page is interpreted without target files, so the importer is silent. By the clause: Table 93 makes the entry valid on any form. The case is rare in ordinary files and at home in print production. It is older than this patch.
*Test first:* crates/pdf-transform/tests/redaction_says_what_stays.rs: a form `/Ref << /F 9 0 R /Page 0 /ID [(a) (b)] >>` with content `20 20 40.125 9 re f` under the region, object 9 a file specification whose /EF is an uncompressed stream that holds SECRET; the output holds neither /Ref nor SECRET, and the report says that the entry went. A second row: the same stream named by /EmbeddedFiles too, where it stays and a line names it. A third: a stand-in with empty content whose /BBox meets the region.

**3428-C02, medium. Words that no operator shows stay in the content stream that was written anew, unsaid.** `(SECRET) (x) Tj` loses x and keeps (SECRET). So do a property list before `DP` or `MP`, a comment, a string before any other operator, and strings after the last operator. `survivors` reads a page's or a form's dictionary where the removal wrote it again, and never the stream it wrote; `is_text_data` leaves out what a path through /Contents or /XObject reaches. So the search that names an outline title with the same word is silent on the very stream that was cut. The round calls it low because such files are rare. I call it medium: the words are the ones the person marked, any tool that lists a stream's strings shows them, and the report's silence reads as a promise. Left-over operands before a stroking colour are even copied, since `record_colour` takes the bytes from the first operand on and a cut stroke is painted with them.

*Rule:* ISO 32000-2 §12.5.6.23 ("remove all traces of the specified content"); §7.8.2 ("operands shall not be left over when an operator finishes execution"); ADR 10538 ("There is silence only where what was marked is nowhere in the written file").
*Where:* crates/pdf-transform/src/redact.rs:3300-3385 (`run_stream_operators`), 5015-5042 (`look_outside`); crates/pdf-transform/src/redact/traces.rs:2460-2490 (`is_text_data`), 2574-2670 (`survivors`).
*Against it:* Tried to refute by the read-back in `verify`: it walks marks and not strings. By §7.2.4, "PDF writers do not need to preserve comments": so they may go, and nothing says they did not. Mend: in a stream the removal writes, leave out comments and the operands before an operator beyond those it takes; or at the least look for the removed runs in the strings and comments of each written stream, and name the page.
*Test first:* crates/pdf-transform/tests/redaction_says_what_stays.rs: one row each for `(SECRET) (x) Tj`, `/Span << /ActualText (SECRET) >> DP`, `% SECRET` on a line of its own, `(SECRET) 0 g` and `(SECRET)` at the end, on a page whose region takes the shown word SECRET and in a form; each is gone, or a line names the page.

**3428-C03, medium. One large sample goes black far outside the region, and the report does not say so.** A picture of one white sample drawn over the whole page is a valid way to paint a background; how many files do it was not measured. Before the patch it was cleared where the region held its middle; now any region on the page clears it. Zero is black in DeviceGray and DeviceRGB, so black text on that page can no longer be read anywhere, for one word marked. The count says one picture was cleared, and nothing says that what was lost lies outside the marks. ADR 10634 reads the clause rightly for what is covered: the value of the sample must go from that part. But the clause speaks of "that portion" only, and the rest of the cell is not in it. The ADR writes the cost down; the person who redacts does not read ADRs.

*Rule:* ISO 32000-2 §12.5.6.23 ("If a portion of an image is contained in a redaction region, that portion of the image data shall be destroyed"); CLAUDE.md principle 5: what the annotation did not identify is not its to remove (ADR 1126 section 3).
*Where:* crates/pdf-transform/src/redact.rs:4113-4242 (`clear_region`, `cleared_cells`, `SampleAxes`); crates/pdf-transform/src/redact/images.rs (`clear_image`); crates/pdf-transform/src/redact/inline.rs:91-150.
*Against it:* Tried to refute through a line in the report: `raised_images`, `raw_codestream_images` and `stale_image_entries` speak of other things. The ADR rejects cutting the sample for "every codec, mask and /Decode that goes with it". That is more than it needs: when samples are cleared the codec is undone already, a mask is a picture with a grid of its own, and /Decode reads values and not places. Writing each row and column of a coarse picture a whole number of times, where a cleared sample reaches further than a few points out of the region, gives the same picture where /Interpolate is not true, and the budget on samples bounds it. Least mend: a line that names the page and says that a picture lost more than was marked.
*Test first:* crates/pdf-transform/tests/redaction_says_what_stays.rs: a DeviceGray picture of one sample FF, `200 0 0 200 0 0 cm`, region 10 10 20 20: the place 150 150 of the written page is still white, or the report has a line that says the picture lost what lies outside the region. The smallest input for the line alone is the round's own row picture, region 5 5 95 30.

**3428-C04, medium. A 3D annotation's artwork, and what an annotation written in place attaches, stay unsaid.** The report asks after what a taken annotation carried by a list of five kinds, `PAYLOADS`. The list has no /3D with its /3DD, so where a second 3D annotation shares the artwork the stream stays whole and no line says so. Of a Screen annotation only /A is read, and not /AA, whose rendition actions play a clip as well (Table 190). And all of `carried_payloads`, `lost_files`, `field_values` and `removed_values` are given annotations by their object numbers alone: one written directly in /Annots is taken from the page (`Removed::direct`), but its /FS or /AF, kept by the /EmbeddedFiles name tree, gets no line, and a direct widget's field keeps its /V. For the looks ADR 10635 gave up such lists and asks the writer; the payloads were left behind.

*Rule:* ISO 32000-2 §12.5.6.23 ("shall also be diligent in their consideration of all content that can exist in a PDF document"); §13.6.3.3 ("More than one 3D annotation may be associated with the same 3D artwork"); ADR 10538.
*Where:* crates/pdf-transform/src/redact/traces.rs:505-575 (`PAYLOADS`, `carried_payloads`), 625-657, 817-870, 945-990; crates/pdf-transform/src/redact.rs:5134-5139 (`removed_annotations`).
*Against it:* Tried to refute through `kept::marked`: it follows /AP and /MK only, and a 3D stream is of no kind it knows. Through the search for words: it finds a field's text value where the widget's words were read, but no state of a button, and nothing in a compressed file. An annotation written directly breaks Table 31, which asks for references, but the removal takes such annotations on purpose. `named::taken` gives both kinds already.
*Test first:* crates/pdf-transform/tests/redaction_says_what_stays.rs: two /3D annotations with one /3DD stream that holds SECRET, one under the region: a line names the stream. A /FileAttachment written directly in /Annots under the region, its file in /EmbeddedFiles too: a line names the file. A Screen annotation with its rendition in /AA /PO.

**3428-C05, medium. A file that could not be searched is passed over as if it held nothing.** Every stream outside the page is searched for the removed words as raw bytes. An attached PDF, a word-processor file or an archive is compressed inside, so nothing is ever found in it, and the report is silent, as it is for a file that was read and held nothing. The source document attached to its own PDF, and a portfolio (§12.3.5), are such cases. A stream that does not decode is passed over in the same way. The search already says when it had no words to look for, and when a value lay too deep to be read; it does not say this. Files named by the document's /AF get a line, and those of the /EmbeddedFiles name tree get none.

*Rule:* ISO 32000-2 §12.5.6.23 ("diligent in their consideration of all content that can exist in a PDF document"); ADR 3725, which takes that diligence "as the duty to look".
*Where:* crates/pdf-transform/src/redact/traces.rs:2574-2670 (`survivors`: the stream arm), 2403-2425 (`readings`); crates/pdf-transform/src/redact.rs:596-611 (the line for words that read as none).
*Against it:* Tried to refute through `files_of_the_whole` and `carried_files`: the first reads /AF of the catalog and of document parts, the second what a cut object named. ADR 3725 leaves an embedded file unbound, so keeping it is right; only the silence is the finding. One line for the file with the names of the attachments is enough. Text that reads as text (XML, CSV) was searched and needs none.
*Test first:* crates/pdf-transform/tests/redaction_says_what_stays.rs: the word SECRET marked, and in /EmbeddedFiles a file `source.docx` whose data begin `PK`: a line names source.docx as not searched. A plain text attachment without the word gives no line. A /JS stream with a /Filter that fails gives one.

**3428-C06, low. Point data of a viewport and of a form stay.** Table 272's point data give values to places. An image that lost samples is written without its /PtData for that reason (2387-Y18). A form (Table 93) and a page's viewport (Table 265) may state the same, and both keep it, with the values of points the region covers. Words in it are found by the search; numbers, such as a height or a depth, are not.

*Rule:* §12.10.5 ("extended data associated with points in the 2D space"); ISO 32000-2 §12.5.6.23.
*Where:* crates/pdf-transform/src/redact.rs:333-349.
*Against it:* Tried to refute: no code of the redaction reads /VP, and `STALE_FORM_ENTRIES` has four keys.
*Test first:* crates/pdf-transform/tests/redaction_says_what_stays.rs: a page with /VP [<< /BBox .. /PtData << /Names [/LAT /LON /ALT] /XPTS [[1 2 40.125]] >> >>] and a cut form with the same entry: 40.125 is gone or named.

**3428-C07, low. Words written as names are not searched.** `strings_hold` reads strings and passes over names, as keys and as values. In the catalog's /Dests every destination's name is a key, and an outline item or a link says it as a name: /John-Smith beside a removed heading John-Smith is not found. The same name in a name tree is a string and is found.

*Rule:* §12.3.2.4 ("a destination may be referred to indirectly by means of a name object (PDF 1.1)"); ADR 3725.
*Where:* crates/pdf-transform/src/redact/traces.rs:2429-2450 (`strings_hold`), 2546-2560.
*Against it:* Tried to refute: `removed_values` leaves out a button's state names on purpose, for a reason that does not hold for destinations. Asking every name would report /Type and /Page; asking the keys of /Dests and the values of /Dest and /D is enough.
*Test first:* crates/pdf-transform/tests/redaction_says_what_stays.rs: `/Dests << /SECRET [3 0 R /Fit] >>` in the catalog and SECRET under the region: the report names the entry.

**3428-C08, low. A shared look that draws nothing is said to hold what was marked.** Since the patch every form a taken annotation's /AP names is asked about, and any that is still written is said to hold "what was marked". A producer may give all check boxes one empty stream for the state Off. A region over one row of a form then opens the report with a sentence that is not true, before every line that matters.

*Rule:* ADR 10538: what is named is "[a]n object that a region cut", and "[t]here is silence only where what was marked is nowhere in the written file".
*Where:* crates/pdf-transform/src/redact/kept.rs:334-364 (`drawing`), 447-454 (`marked`), 1005-1013.
*Against it:* Tried to refute: `drawing` judges a stream by its dictionary, and nobody reads its data. Leave out a stream that decodes whole to no operator at all, which proves nothing about what is seen and so keeps ADR 10538's rule. A shared look with a frame or a tick is rightly named under that rule.
*Test first:* crates/pdf-transform/tests/redaction_says_what_stays.rs: two check boxes, /AP << /N << /Yes 7 0 R /Off 8 0 R >> >> with 8 an empty form of both and 7 the first one's own, the first box under the region: no line names object 8.

**3428-C09, low. Four photographs, or four shaded cells of a table, are called a possible bar code.** The line on rectangles counts every picture that lost a sample and every upright clip that a fill covers. Photographs with gaps between them are no grid, so four of them give the line. So do four cells of a table where the producer clips each cell and fills it. Neither is a drawing made of rectangles.

*Rule:* ADR 10636, "What it costs".
*Where:* crates/pdf-transform/src/redact/kept.rs:87-140 (`is_grid`, `rectangles`), 160-179 (`clip_filled`, `picture_cut`).
*Against it:* The ADR says so of photographs; how often is unmeasured and I could not run it. A bound that costs little: a picture says something by its place only if it says little by its samples, so count only pictures of a few samples (a bar is one). For clips, leave out those that together fill a grid, as is done for pictures; `is_grid` is asked of the places alone.
*Test first:* crates/pdf-transform/tests/redaction_says_what_stays.rs: four pictures of 8 by 8 samples with gaps, and a table of two by three clipped and filled cells that touch, give no line; the twelve bars still do.

**3428-C10, low. Copies are compared pair by pair, and the sample test runs to its end.** `add` holds each page's version of an object against every version known. Where a form of a table's rules is on every page and each page marks another row, no two are equal, and 10 000 pages make fifty million comparisons, each of which lexes both streams anew. By arithmetic, for a stream of 5 KB, that is of the order of an hour; it was not measured. The pairs are older than the patch, which made each dearer: resources resolved, inline pictures scanned, and `drain` run once for every number of a TJ array. Beside it, `takes_any` goes on over the whole block after the first covered sample; it is asked once when a placement is planned and again in `clear_images`, while the walk is charged one pass.

*Rule:* CLAUDE.md principle 3 ("Explicit memory and time budgets"); principle 2.
*Where:* crates/pdf-transform/src/redact/kept.rs:548-641 (`compared`, `PartialEq`, `add`); crates/pdf-transform/src/redact.rs:1427, 4136-4170 (`takes_any`, `cleared_cells`); crates/pdf-transform/src/redact/images.rs (`clears_here`).
*Against it:* Tried to refute: equal bytes are found at once, so a letterhead marked alike on all pages is cheap. The arithmetic of a sample itself is two to four comparisons, and is no concern. Mend: make the compared form once for each version and look it up in a map; copy the kept pieces of an array in one pass; stop at the first covered sample.
*Test first:* A unit test in redact/kept.rs that counts the calls of `compared` for 200 pages with 200 different cuts of one form: 200 and not 39 800. One in redact.rs that counts the samples `takes_any` tests when the first is covered: 1.

**3428-C11, low. Rules that a test would not miss.** Read, not run. (a) The rounding of a 1024th: the one region that ends between two samples lies there exactly, so 0 would pass. (b) The singular picture that `candidate_block` now tests whole has no test. (c) A turned or skewed picture is asked only where it is missed; nothing asks which samples of it go. (d) The grid's allowance for smaller tiles at an edge: the strips of the test are all of one size. (e) The row `[1 2] 0 d` of the copies test: the copies differ in their `re f` too, so the base names them as well. No removal writes a number in an array but a TJ's, so no input can test that rule.

*Rule:* A test must fail with its rule taken out.
*Where:* crates/pdf-transform/tests/redaction_says_what_stays.rs:1425-1470, 1481-1515, 1565-1588.
*Against it:* Each was looked for by word in tests/red*.rs. Older tests of turned pictures in tests/redact.rs were searched by word and not read.
*Test first:* crates/pdf-transform/tests/redaction_says_what_stays.rs: (a) a region that ends 0.0005 past the line; (b) `80 0 0 0 10 20 cm` under the region; (c) eight samples turned by 45 degrees, the region over one corner, with the samples kept written out; (d) seven strips of 10 and one of 4.

## The draft's doubts

1. **A picture of large samples is cleared far past the region.** Upheld, C03. The clause is read rightly for the covered part and asks
   nothing of the rest; the page keeps more if the sample is cut in two.
2. **The rectangle line may be noise.** Upheld, C09, with a bound by the number of samples.
3. **Its known holes** (hatching, bars made of characters). Held as documented; no worse than before the patch.
4. **The cost of the sample test.** The test itself is cheap. That it does not stop, and the comparison of copies, are C10.
5. **A stream written as null.** Held. A stream goes only where every counted reference to it stands in what is taken. Asked and refuted: a
   page's content that a page not marked shares, or a template; a look that a second annotation, a name tree or a /Redact's /RO holds; a
   field above a widget; popups and replies; an annotation of two pages; objects nobody reaches, which only make the count higher. No mark
   of another page can go this way.
6. **Numbers in arrays that are not a TJ's.** No noise can come of it: the removal writes no such number, so two copies never differ there.

## Question 1, table by table

- **Removed or named:** page content, /Thumb, /PieceInfo, /Metadata; forms, pictures with masks and alternates, shadings, patterns, Type 3
  fonts; an annotation's /AP and /MK; field values and rich text; /ActualText, /Alt, /E, /Phoneme, /T and describing attributes; /OBJR
  and /Stm; property lists of `BDC`; associated files; XFA packets; signatures, dropped whole.
- **Searched for the words and named:** outlines, name trees, layers' names, articles, /TU and /Opt, XMP and /Info, web capture, a
  collection's fields.
- **Gone with the rewrite:** earlier revisions, hint tables, object streams.
- **Neither:** /Ref and a form's /OPI (C01), strings and comments in a written stream (C02), /3DD and what direct annotations hold (C04), attached
  files that cannot be read (C05), point data (C06), destinations by name (C07).

## Read, and not read

**Read whole**: the commit's diff of all code; `named.rs`, `kept.rs`, `undrawn.rs`, `marked.rs`, `annotations.rs` but for its test; the new
tests of `redaction_says_what_stays.rs` (lines 867 to 1840); ADRs 10538 and 10634 to 10637; ADR 1126; review 3418 and the round's draft.
**In part**: `redact.rs` (the diff, and lines 333 to 349, 556 to 712, 870 to 925, 1130 to 1250, 3300 to 3400, 4245 to 4300, 4643 to 5045, 5715
to 5830, 6395 to 6535); `traces.rs` (the diff, and lines 1 to 140, 505 to 1165, 2340 to 2670); `frames.rs` (all) and `forms.rs` (to 200).
**Not read**: `mesh.rs`, `located.rs`, `paths.rs`, `paths_again.rs`, `tiling.rs`, `text.rs`, `overlay.rs`, `parent_tree.rs`, `xfa.rs`, `split.rs`, `placements.rs`,
`certain.rs`, `deep.rs`, `selected.rs`, `straight.rs`, `type3.rs`; `images.rs`, `inline.rs`, `painting.rs`, `shading.rs` and `verify.rs` beyond the
diff; ADRs 10450, 10452 and 10456; the older redaction tests; how JBIG2 and JPEG 2000 samples are written again, which the patch does not
change. No line was counted on a real file.

## Fix groups

- **G1 what else in the file holds it** (C01, C02, C04, C05, C06, C07): crates/pdf-transform/src/redact.rs (the STALE lists, removed_annotations, look_outside), crates/pdf-transform/src/redact/traces.rs, crates/pdf-transform/src/redact/frames.rs, crates/pdf-transform/src/redact/marked.rs, crates/pdf-transform/tests/redaction_says_what_stays.rs, doc/adr/3725, doc/adr/10637.
- **G2 samples and what they cost** (C03, C11): crates/pdf-transform/src/redact.rs (cleared_cells, takes_any), crates/pdf-transform/src/redact/images.rs, crates/pdf-transform/src/redact/inline.rs, crates/pdf-transform/tests/redaction_says_what_stays.rs, doc/adr/10634.
- **G3 lines that are true and few** (C08, C09, C10): crates/pdf-transform/src/redact/kept.rs, crates/pdf-transform/src/redact.rs (takes_any, C10), crates/pdf-transform/tests/redaction_says_what_stays.rs, doc/adr/10538, doc/adr/10636.

All three share `redact.rs` and the test file, so one round takes them, C01 and C03 first.
