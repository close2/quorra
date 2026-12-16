# 7877 — The Type 3 inside Type 3 page is honestly this expensive

Session 2959, a perf round. Status: **accepted** for the reading; the corpus walk's release rule is
**proposed**, put to the owner as `doc/questions/Q2460`. Rows: §9.6.4, §8.7.3.1 and §8.5.3.3.2
(unchanged). Context: ADR 7061 (the load rows), ADR 2122 (the union of a stroke's pieces), ADR 0828
(`MAX_TILE_COPIES`), round 2953's `turn_path` run.

## The question

`ContentStreamNoCycleType3insideType3.pdf` (pdf.js corpus) took 45.8 s in `pdf-model`'s corpus walk at
loads of 35 to 74, past the walk's 30 s per-document detector, and passed alone; in the same gate run its
`turn_path` turn, seventh and step were outside their bands at the load ceiling. Was something on
`main` made slower, or is the page this expensive?

## The measurement

`examples/open_one` at scale 1 (open, page one, interpret, the CPU raster: the corpus walk's work), a
release build with line tables, `perf stat -e instructions:u`, alternated in one sitting:

| tree | user instructions | task-clock |
|---|---|---|
| `7ded17cd9` (nine commits before `main`) | 31 426 481 486 / 31 419 458 225 | 6.54 / 7.09 s |
| `main` `c36950895` | 31 430 455 766 / 31 417 176 861 | 6.67 / 8.29 s |

Equal to 0.05 %: **no regression.** Alone at a load of 25 the draw is 6.2 to 6.4 s of wall on 1.04
processors. The corpus walk times a document by the wall clock while every other document runs beside it
on the same cores, so a load of 35 to 74 stretched those six seconds to 45.8.

By symbol (callgrind, `main`, 32.53 G): the open is 0.3 ms and the interpretation 11 to 25 ms (12 224
commands); **91.1 % is `render_cpu::area::union::Union::settle_as`**, reached from
`stroke::draw_stroked_outline` 6 104 times: its edge-pair test `Pairs::compare` is 45.3 % (10.59 M chunk
pairs, about 1 735 a mark) and the sorts of its crossings about 17 %.

## What the page asks for (§9.6.4, §8.7.3.1)

The page shows two glyphs of a Type 3 font in render mode 2; the first glyph's description shows `ccc` in
a second Type 3 font, whose one glyph shows `ab` in Helvetica at 72 device pixels filled with a tiling
pattern, whose cell — a 55 × 32 step under a 0.9 matrix in that glyph's space, under two pixels by one —
shows `ba` stroked. §9.6.4 c) invokes every glyph description; §8.7.3.1 repeats the cell over the area
painted. Each of the 3 052 cells strokes two 1.4-pixel glyphs with a 0.36-pixel pen, which bends more
tightly than its half-width everywhere, so each is a union of convex pieces (ADR 1348) settled exactly
(ADR 2122): about 4.9 M instructions a mark, 6 104 marks.

## The decisions

1. **The page is named with its cost**: 31.4 G user instructions and 6.2 s alone for open and first
   draw on the CPU, 91 % of it the exact union of 6 104 stroked glyphs a pixel and a half high.
2. **No time budget is added under principle 3.** The work is already bounded in its own unit: a mark by
   `UNION_WORK` (2^25 pair tests, past which the mark is drawn by the older converter) and a page's copies
   by `MAX_TILE_COPIES` (65 536). A wall-clock bound would make what a page draws depend on the machine's
   load, and the oracle's comparison rests on a raster being a function of the bytes.
3. **`turn_path`: the document is under the owner's rule.** ADR 7061 names
   `ContentStreamNoCycleType3insideType3.pdf` p1's turn, seventh and step; a miss there with equal counts
   holds no merge.
4. **The corpus walk: it is not, and the rule is proposed** (Q2460). ADR 7061 covers `turn_path` rows
   only. Proposed: a `slow` entry of `pdf-model`'s corpus walk at a load over ten does not hold a merge
   when `examples/open_one`'s user instructions for that document, two runs an arm alternated, are within
   0.5 % of `main`'s, and the document is under the 30 s alone; any other `slow` entry holds. Until the
   owner answers, such an entry is read and reported, as round 2953's was.

## Left

The exact union's cost on marks a pixel or two across — 4.9 M instructions for a 1.4-pixel glyph — is the
page's whole cost. A cheaper construction for marks that small is a design question of its own (it has to
keep ADR 2122's exact area), left here and in the round's record, not started.
