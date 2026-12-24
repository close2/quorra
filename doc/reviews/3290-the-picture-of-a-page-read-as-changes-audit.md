# Review 3290 — The picture of a page, read as changes

2026-12-24. A read-only audit of round 3274 (`2ab2b8e78`, ADRs 9977 to 9984), of round 3283's hunks in the redrawn fonts (`ed24b1758`)
and of what round 3280 (`3f7972f73`, ADRs 10009 to 10011) added to its draft. It was worked in the worktree `pdf-viewer-audit3290`.
Nothing was built or run: the findings rest on the code read, and each names the test a fix round writes first.

Findings: [findings.json](3290-the-picture-of-a-page-read-as-changes-audit/findings.json). **2 high, 9 medium, 2 low.**

| id | severity | what | group |
|---|---|---|---|
| 3290-C01 | high | A pictured page can lack glyphs of an embedded font, and nothing says so | G1 |
| 3290-C02 | high | Past 512 MiB every decision draws all pictures again, up to nine times over | G3 |
| 3290-C03 | medium | An `/ActualText` of more than 256 units is written where no reader takes it; 2u refuses the document | G2 |
| 3290-C04 | medium | An `/ActualText` over a drawn letter or an image is lost, and the report says the text is there | G2 |
| 3290-C05 | medium | Codes in a hidden layer or under an `/ActualText` count as text without a character; 2u refuses | G2 |
| 3290-C06 | medium | At 2u any report about a font refuses the picture as text without a character | G1 |
| 3290-C07 | medium | Vertical text comes back one character to a line, so no word of it is found | G2 |
| 3290-C08 | medium | Text off the page or clipped away is written under the picture | G2 |
| 3290-C09 | medium | The pictures are kept for one pass and not for the document; each trial of a font draws them again | G3 |
| 3290-C10 | medium | Embedded PDFs spend the document's own count of decisions, and it can be refused for that | G4 |
| 3290-C11 | medium | A check box with a fault in the state not shown loses that state, and the report says it is in the picture | G5 |
| 3290-C12 | low | After a restart over a changed file, what the new file asks for is withheld as asked before | G6 |
| 3290-C13 | low | The test for seams passes on a white page | G3 |

## The two that matter most

**3290-C01.** `picture-incomplete` exists so that a page drawn in part never passes for a whole one (ADR 9980). The gate sets every
report about a font aside, because the font row answers for fonts. That row holds only the fonts a requirement failed for. A sound
embedded font in which this reader refuses the outline of three glyphs is not among them, and the page may be pictured for quite
another fault. The picture lacks the glyphs, the font program goes with the content, and no place names it.

**3290-C02.** ADR 9977 says a page is drawn once for a document. Past the bound on bytes that does not hold: each decision asks for
300 dots to the inch first, the pictures held are of the lower resolution the last decision settled on, and drawing the pages again
clears them. ADR 9979 measured one such search at 62 minutes for 600 pages. A conversion decides several times, and may 96 times.
C09 is its smaller neighbour, and one fix round should hold both.

## What was attacked and held

- **The page as the window shows it.** The parts of a large picture overlap and round so that no pixel is left out or painted twice;
  a quarter turn, `/UserUnit`, a box off the origin and a fractional size go through one transform for picture and text alike.
- **An annotation drawn into the picture** is not drawn a second time, and those painted under it go with it.
- **The text's place.** Spacing, scaling, rise, slant and turned lines are laid where the glyphs stood. Characters this reader assumed
  are left out, and the interpreter's list of them follows the text when provisional spaces are taken back.
- **The limits of part 2 lifted at part 4** (ADR 9982). Each is asked through the table that states the part. The text of ISO 19005 is
  not held in the tree, so this was judged against what the tables and earlier decision records quote of it.
- **Private Use characters** laid at part 4: the tables bind no rule on them there.
- **Rounds 3274 and 3283 as one.** A font with a code that has no character is declined by itself at Levels U and A, and its page goes
  on to the picture. A placeholder value is written neither in a redrawn font nor under a picture.
- **Round 3280.** An edit made again goes at the levels it was let through at; the drag that chose its text goes at the levels of the
  drag; the edit nobody answered is judged by the levels of now, the document's departures included. An embedded document's password
  leaves the container's as it was, answered or closed. The two functions of the C interface tell two files in one tab apart, and the
  Windows application holds the number across its file picker. What is held for §12.11.6's answer goes with its document.

## Doubts not filed

- `holds_one` walks each staying annotation's resources by themselves; only the number of annotations is bounded. Nobody measured it
  with many annotations that share a large graph.
- A page loses its `/Group` with its picture. An annotation that stays and blends in that group's colour space may then look
  different. Whether that is older than the round was not settled.

## What was read, and what was not

Read whole, as changes: ADRs 9977 to 9984 and 10009 to 10011; the converter's code hunks of 3274 with `the_picture_is_always_had.rs`;
the code hunks of 3283; of 3280 `kept_edits.rs`, `open_file.rs`, `native_window.rs`, `viewer-core`, the C interface and the two
confined windows. Read around them: `redrawn.rs`, `lib.rs`, `settle.rs`, `fenced.rs`, and the interpreter's text layer.

Read in part: the profile files, by the paragraphs on pictures; ADR 9995.

Not read: the other changed tests of the three rounds beyond their names and assertions in passing; `edits_made_again.rs` and the
tests of the GTK and Qt windows; the ledger rows; `doc/pdfa-remedies.md`; the C sharp code beyond the file picker; the part of 3280
that review 3276's findings and draft 3278 already held.

## Fix groups

In this order. No two share a file, but for the tests: C13 changes `the_picture_is_always_had.rs`, where G1, G2 and G5 add theirs.

1. **G1, what the picture lacks** (C01, C06): `fonts/photographed.rs`. Round 3282's second item works on characters at Level U and
   meets C05 and C06.
2. **G3, what the pictures cost** (C02, C09, C13): `fonts/photographed/pictures.rs`, `lib.rs`, `settle.rs`, `redrawn.rs`. The open
   findings of review 3262's group G1 are in `lib.rs` too.
3. **G2, the text under the picture** (C03, C04, C05, C07, C08): `fonts/photographed/text_layer.rs`, `to_unicode.rs`, and in
   `pdf-model` `content/text/show.rs` and `readback.rs`. A marked-content sequence with its own `/ActualText` answers C03, and may
   answer C04 and C07.
4. **G4, one count of decisions** (C10): `decisions.rs`, `derived.rs`, `remedies.rs`.
5. **G5, annotations that stay** (C11): `fenced/staying.rs`, `fenced.rs`.
6. **G6, the kept edits** (C12): `viewer-host` `kept_edits.rs`, with the open findings 3263-C08 to C11.
