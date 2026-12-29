# 11142 — A picture has as many dots as its largest place can show

Status: accepted and built. Session 3477. Builds `--images downsample=` and `grey` of point 7 of ADR 11056 with its point 6, and the walk ADR 10813 asks for. Answers what ADR 2138 refused by name.
Clauses: ISO 32000-2 §8.3.3, §8.9.5, §8.9.6, §8.6.6.3, §10.4.2.2, §11.6.5.2, §14.11.5.

## Context

How many dots an inch a picture has is said by the matrix it is drawn with and by nothing in the picture. That matrix is a product of the page, of forms, of a pattern or a letter, of an
annotation's box. ADR 11056 left open who multiplies it, what becomes of a picture whose use is not known, and what a mean may do to each kind of picture.

## Decision

1. **The interpreter is asked.** `pdf_model::content::place_pictures` reads a page as it is read to be drawn, notes the matrix at every `Do`, and decodes no picture. So a pattern, a Type 3
   letter, a mask's group and an appearance count where they are really drawn, and no second walk can disagree with the first. What a hidden layer holds counts as well: a person may show it. It
   rides on the ledger, as ADR 4685's survey does, and is no observer of the graphics state (`doc/questions/A61`).
2. **The largest use decides**, each side by itself; the poorer side is what is compared with `above`, one and a half times `downsample` where unstated.
3. **An unknown use keeps the picture, and is said**: it is named by a form, a glyph or an appearance that no page draws; it is a page's small picture or an alternate; a limit or damage
   ended the reading of a page it is on.
4. **The mean is taken of the samples**, not of colours made from them. `/Decode` is a straight line, so the mean of the samples is the sample of the mean, and the picture keeps its colour
   space, its `/Decode`, its intent and its masks. Each new sample is the exact mean of the part of the old grid it lies on.

| kind | what is done |
|---|---|
| a picture under a mask | each sample counts by how much of it is seen, or the black a mask hides is drawn along every edge |
| a soft mask | a picture with the size of its owner and dots of its own; always packed without loss |
| `/Matte` | picture and mask change together onto one grid, by plain means: c′ and α are both linear in what is seen, so the quotient is the mean by what is seen. Stays where the mask has another owner or grid |
| `Indexed` | looked up first, written in the table's own space |
| 2, 4 and 16 bits | brought to 8, end to end |
| one bit, a stencil, `CCITTFaxDecode`, `JBIG2Decode` | stays: no shades |
| a colour-key mask | stays: a mean is another colour than the one not drawn |
| `Separation`, `DeviceN`, `Lab`; a JPEG 2000 with its own profile or cover | stays |

5. **How it is written.** JPEG for one and three components, at the stated quality or 80; packed without loss for four, for masks, and wherever that is the smaller and the picture did not
   come as a JPEG. It replaces the producer's only where it is smaller. A stated quality is given to pictures without loss under `above` too, as before.
6. **`grey`** takes the colours this reader draws and §10.4.2.2's weights. It is written as `DeviceGray`, or as `CalGray` where the colours were stated without a device: an archive file may
   have no device's colours at all, and stays one.
7. **Press, archive and signed files.** ADR 11141 draws nothing in a file for a press, since a picture has a screen's colours. Here the picture keeps its colours, so fewer dots are given;
   only `grey` is refused. An archive file stays within its rules: no space, filter or key comes in that every part does not allow. A signed one is unsigned by the rewrite, and that is said, as before.
8. **The report**: how many have fewer dots, lost their colour, became a JPEG; how many stay for each reason; in JSON every picture. `--what` does the same work for four settings, or for the
   one `--images` states, and writes nothing.

**Measured**, 30 files of 1.5 to 20 MB from the web, the pages read by `pdfimages` to hold pictures, `downsample=150`: 14
of 29 had a picture above 225 dots, and those 14 went from 75.8 to 35.9 MB; the others lose nothing. `downsample=110,quality=70,grey` took 25 of 27 from 114.3 to 37.1 MB. The slowest file
took 19 s. `qpdf --check` accepts every output. (A run stopped by its clock at the 29th and the 27th file.)

## What it costs

- Every page is read once more, its letters too, since a form or a pattern may stand anywhere: some 16 s for the 1003 pages of ISO 32000-2 on a busy machine, beside 14 s for the rewrite.
- `--what` makes each picture up to four times. ISO 32000-2, 360 pictures: 35 s, where it took 2.
- A drawing with letters in it, stored as a picture, gets softer edges, visible under enlargement.

## Not chosen

- *A walk of our own for the matrices*: patterns, letters and appearances are where it would be wrong.
- *Pictures inside the content* (§8.9.7): they are small by the clause's own advice, and taking them out rewrites the page.
- *A sharper filter than the mean*: it rings at the edges of letters, and gains nothing at half as many dots again.
