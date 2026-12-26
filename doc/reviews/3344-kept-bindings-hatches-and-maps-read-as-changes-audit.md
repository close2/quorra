# Review 3344 — Kept bindings, hatches without their clips, and maps written again, read as changes

2026-12-26. A read-only audit of rounds 3336 (ADRs 10254 to 10257) and 3341 (ADRs 10278 to 10281), read at `1405eef1d` with the commits they
meet. It was worked in the worktree `pdf-viewer-audit3344`. Nothing was built or run: every finding rests on the code read, and each names
the test a fix round writes first. A test named here has not been seen red.

Findings: [findings.json](3344-kept-bindings-hatches-and-maps-read-as-changes-audit/findings.json). **0 high, 3 medium, 2 low.**

| id | severity | what | group |
|---|---|---|---|
| 3344-C01 | medium | At PDF/A-4 a font given a standard encoding reads as that encoding's characters at every code its rewritten map leaves out | F1 |
| 3344-C02 | medium | The map round 3339 writes beside such an encoding puts U+FFFD over a character this reader counted on to, and no loss is named | F1 |
| 3344-C03 | medium | A font redrawn from its outlines can lose counted characters with nothing said | F2 |
| 3344-C04 | low | A count is dropped where one bfchar replaces its first code, though a map can hold both | F2 |
| 3344-C05 | low | Carrying counts into a gathered map costs counts times codes, with no bound | F2 |

## Whether the train may carry it

Yes. Nothing read here makes a page or an archive worse than it was before the two commits. C02 is not in the train: it is what the next one
would do as round 3339's tree stands.

## The seam with round 3339

Round 3341 left a note that `map_beside` must write the entries of `counts_for`. That is half of it. The reading order is the map, then the
glyph name, then the program, and the count last. A count therefore works only at a code the new encoding gives no name. For each code from 0
to 255, whether a page shows it or not:

| the source states a character | the new encoding names the code | the source counts on to a character | what the map holds |
|---|---|---|---|
| yes | either | either | that character, as `map_beside` does now |
| no | no | yes | no entry; the count, from `counts_for` |
| no | no | no | no entry; the archive is as silent as the source |
| no | yes | no | U+FFFD where the code is shown, as now; no loss |
| no | yes | yes | U+FFFD where the code is shown, and `unknown-character` asked, with the font and the number of these codes |

- The counts come from `counts_for`, given the codes of the second row and the lengths of a one-byte codespace. The stream is written by
  `to_unicode_text` and not by `cmap_stream`, which has no place for a range.
- The private-use rule at Level A stays before the table: a value it refuses counts as not stated.
- In the last row "counts on to" means that this reader reads the count in the source. Where the source's font has a name for the code, assumed
  or not, or its program has one, the count was never read and nothing is lost.
- The early return may stay: where every shown code states the same before and after, the encoding names no code the file left open.
- A font whose `/ToUnicode` is written again takes the same table at PDF/A-4 (C01). At part 2 U+FFFD stands there already.

The last row is where Q2839 matters. If the owner lets an archive state a counted character under a loss of its own, that row writes the
character. No new question is needed.

## What was attacked and held

- **The kept binding.** Its key holds everything the binding was made of: the view, and the placement, filter, alpha and clip as bytes. The blend
  is the pipeline's. A resized window, a second window, a page left and returned to, an image released and a device made again each miss it or
  drop it. An abandoned frame leaves no uniform unwritten. The store is bounded.
- **The hatch.** Caps, skewed cells, dashes, lines of no width or no length, stroke adjustment, a mask, a chain of clips, winding and an emptied
  cell. What is refused is always said, and the rows that fit are whole rows.
- **"The code and the last byte move together, so nothing new is stated."** It holds for codes of one, two and three bytes, codespaces of mixed length,
  a run split more than once, surrogate pairs, sequences, overlapping ranges, a range over a bfchar, and a base map. Where the split cannot
  keep it, the proof refuses and the gathered map takes over.
- **A sixth writer.** `cmap_stream` has other callers. All but one write for a font that states no map, for new text, or for a font whose every
  shown code has a name. The one is `map_beside`.
- **The loss at part 4.** The report, the statement page and the history take it from one record, so it is said once in each with one number.
  The profiles' new words are true of what the code does.
- **The glyph lost to a repair** is said with the repair's reason and still counts against the page.

## Doubts not filed

- A uniform buffer refused for want of device memory leaves a kept binding that is not valid, so later frames of that placement fail where they
  once would have tried again. The image's own texture is kept in the same way, and the host hears the device's word for it.
- A part 4 map whose font does not load, or whose strings were not read, can lose a count that is not said. Round 3341 names this itself.
- A placeholder taken out lets a range below it speak for the code. Round 3341 names this too, and it is older.

## Fix groups

1. **F1, the map beside an encoding** (C01, C02): the converter's `to_unicode/beside_encoding.rs`, `sites.rs` and the call in `prepare.rs`. Round 3339
   has these files, so it is that round's join or follows it.
2. **F2, counts gathered again** (C03, C04, C05): the converter's `to_unicode/by_code.rs`, `redrawn.rs`, `redrawn/written.rs`. C04 changes what
   `counts_for` hands back, which F1 calls: F2 keeps its signature or goes second.

No two share a source file.

## The rest of the train

`f55d1c708` shares source with `e30928058` alone, in the joined hatch and the list budget. `1405eef1d` shares source with `681b5c3f7`,
`1c6e028a2` and `c117c651a`, in the converter's maps, `tounicode.rs` and `show.rs`. In their final form no function undoes what another
commit put there. The two audited commits share only the conformance ledger.

## What was read, and what was not

Read: the source diffs of both commits; the eight ADRs and 10202, 10272; the functions around each change in the raster device, the joined
sites, the pattern code, the list budget, `tounicode.rs`, `codes.rs`, `show.rs`, and the converter's `to_unicode`, `font_maps` and `redrawn`
modules; every caller of `cmap_stream`; in round 3339's tree `map_beside`, its caller and its tests.

Not read: the profiles beyond the lines changed; the rest of `report.rs`, `prepare.rs` and `lib.rs`; the other commits of the train beyond
the functions shared. The text of ISO 19005 is not in the tree, so what it asks was taken from the ADRs. No corpus file was converted, so
how many files C01 to C04 reach is not known.
