# Review 3340 — Text past a range's bound, and the dates of kept files, read as changes

2026-12-26. A read-only audit of round 3328 (ADRs 10218 to 10225), read at `681b5c3f7` with the commits it joined. It was worked in the
worktree `pdf-viewer-audit3340`. Nothing was built or run: every finding rests on the code read, and each names the test a fix round
writes first. A test named here has not been seen red.

Findings: [findings.json](3340-text-past-a-range-and-dates-read-as-changes-audit/findings.json). **1 high, 3 medium, 3 low.**

| id | severity | what | group |
|---|---|---|---|
| 3340-C01 | high | At PDF/A-4 a map with an identity range is written again cut at code 0x00FF, and the text past it is lost with nothing said | F1 |
| 3340-C02 | medium | At Levels U and A a character this reader shows and finds is written as U+FFFD, and writing it at a loss of its own is not offered | F1, after Q2839 |
| 3340-C03 | medium | A kept file is dated by the file system, and the archive says the source states no date, where it states one this reader cannot take | F2 |
| 3340-C04 | medium | The file inside an envelope has no modification date, though the conversion now knows one | F2 |
| 3340-C05 | low | A glyph lost to a font's repair is still unsaid where its code reads as a space | F3 |
| 3340-C06 | low | The report blames a base map for the font's own map that did not decode | F1 |
| 3340-C07 | low | The range given as an example of passing 255 does not pass it | F3 |

## Whether the train may carry it

Not before C01 is mended. The commit makes archives of a common kind of map worse than they were before it, in every profile, and no gate
or report shows it. The mend is small: the last piece of a split range keeps the producer's own end.

## C01 in one example

The map says `<0000> <FFFF> <0000>`: each code is its own character. Code 0 would be U+0000, which PDF/A-4 refuses, so the range is split.
Before the commit the rest was written with a later end. Now it is `<0001> <00FF> <0001>`. §9.10.3 defines no more than that in the
source either, but this reader counts on from the source's range (ADR 10218), and in the archive there is no range left to count on from.
The page shows the same; a search for any character from U+0100 up finds nothing. Part 4 only recommends a character for each code, so
the converter goes on without a loss, a line or an entry.

## The joins

Nearly every file shared with another commit of trains W and X is shared with `1c6e028a2` and `c117c651a`. No join was found where one
commit undoes or assumes away another.

## What was attacked and held

- **The count past 255.** Its order after a stated value, a base, a single and an overlapping range; code lengths; the gap of the surrogates; its
  bounds in entries and bytes. An array of destinations keeps nothing to count from. The glyph's name and the collection come first.
- **The checker.** It asks for stated characters only, as A2586 has it.
- **A glyph nothing reads.** Hidden and invisible text never reaches the account. A composite made of itself is told from one that holds an outline.
- **Losses.** The machine's face that gives way to the shipped one ends its loop. The private-use rule at Level A asks each showing. The
  proof beside a split range is bounded.
- **The date's route.** The confined worker asks its broker for the time of the file it was given and can name no path. Both routes answer alike,
  to the second, and an instant before 1970 is no date on either.

## Doubts not filed

- A file store that sets every file's time to 1970 has that written as the source's date. The history says whose word it is, so it is true as said.
- A refused glyph drawn as a `.notdef` that is blank is counted under two lines of the report. This was so for letters and is now so for spaces.

## Fix groups

1. **F1, maps written again** (C01, C06, and C02 once Q2839 is answered): the converter's `to_unicode.rs`, `to_unicode/placeholders.rs`,
   `to_unicode/unknown.rs`. C01 goes first and alone, since a train waits for it.
2. **F2, dates of kept files** (C03, C04): the converter's `attach.rs`, `report/records.rs`, `envelope.rs`. Round 3334's brief names
   `envelope.rs`; F2 goes after it.
3. **F3, page accounts** (C05, C07): `pdf-model`'s `content/text/show.rs` and a comment in `pdf-font`'s `tounicode.rs`.

No two share a source file. F1 and F2 both add tests to the converter's archive tests, in different files.

## What was read, and what was not

Read: the diffs of the converter, the font and page crates, the transform and the host; ADRs 10218 to 10225 and 9487; Q2586 and its answer; the
functions around each change in `tounicode.rs`, `codes.rs`, `drawing.rs`, `show.rs`, `to_unicode.rs` and its two modules, `attach.rs`,
`envelope.rs`, `pieces.rs`, `text_layer.rs`, `redrawn.rs`, `truetype_cmap.rs` and the metadata writer.

Not read: the rest of `fonts.rs`, `report.rs`, `lib.rs` and `font_maps.rs`; the profiles whole; most new tests' bodies. Redaction, search,
selection and accessibility were searched by name only: all take their text from the page's reading, so they see the counted character.
No corpus file was converted, so how many files C01 reaches is not known.
