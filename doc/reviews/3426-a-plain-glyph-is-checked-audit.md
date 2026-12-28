# Review 3426 — A plain glyph is checked by one loop, read as a change

2026-12-27. A read-only audit of round 3407 (`c9b40883c` on train AA; ADR 10578, and ADR 10425 which it amends): the loop that answers for
a plain CFF glyph before the walk is asked, and a program's own encoding read in one pass. It was worked in the worktree
`pdf-viewer-audit3426`. Nothing was built and no test was run: the findings rest on the code read, and each names the test a fix round writes first.

Findings: [findings.json](3426-a-plain-glyph-is-checked-audit/findings.json). **0 high, 1 medium, 3 low.**

| id | severity | what | new here | group |
|---|---|---|---|---|
| 3426-C01 | medium | The loop has no bound: a glyph's check costs its length, up to 1 GiB, where the walk stopped at a million | yes | G1 |
| 3426-C02 | low | A glyph that ends without `endchar` and leaves two or three numbers draws an accent from leftovers | no | G2 |
| 3426-C03 | low | `rlinecurve` with an odd count loses its curve, and `rrcurveto` with one to five numbers draws nothing, unsaid | no | G2 |
| 3426-C04 | low | The test of whose encoding is read in one pass compares nothing with nothing | yes | G3 |

**The patch draws and refuses what the tree before it did.** C01 should be mended before it lands: one comparison in front of the loop. The
other three can follow.

## 3426-C01, the one that matters

The comment on `plainly_sound` says that the walk "only ever stops sooner: at its operation budget". That is why the answer is right, and
also what was lost. `0 hmoveto` repeated is plain to the end, so the loop reads all of it. The INDEX reader lets offsets go up
and down, so half of 65 534 glyphs can each be the whole of one long charstring. The evaluator then refuses each at its million, as before.

## The two walks give one answer

Each byte value was followed through the loop, the walk and the evaluator, against Technical Note #5177.

| what | loop and walk | evaluator |
|---|---|---|
| 28, 32 to 246, 247 to 254, 255 | the lengths of Table 1: 3, 1, 2 and 5 bytes | the same |
| a number cut by the end | sound: no operator follows | an error, glyph refused |
| stems, masks, the implied `vstem` | half the operands held, an odd one left out; a bit for each stem, in whole bytes | the same |
| a mask cut by the end | sound | an error, glyph refused |
| the width | never counted apart; each count is asked as "at least", or allows for one more | taken at the first operator that clears |
| more than 48 operands, up to 513 | both pass | drawn: each number is one the file states (ADR 10425) |
| more than 513 | the walk stops without a defect; the loop goes on, and a `false` from it only asks the walk | an error, glyph refused |
| 10, 29, 12 and any escape | the loop leaves them to the walk | as before |
| 0, 2, 9, 13, 15, 16, 17 | the loop leaves them; the walk stops without a defect | clears the stack and goes on, as before |
| `endchar` with 0, 1, 4 or more | sound | ends, or draws the accent |
| `endchar` with 2 or 3 | the loop leaves it; the walk names it | not run |
| bytes after `endchar` or `return` | not read | not read |
| no `endchar` | sound | adds one of its own: C02 |

So the loop never answers for a glyph the walk refuses, and no refusal changes its name: a `false` always asks the walk from the start.
Nothing the loop lets through can make the evaluator panic, loop or hold more than its 513 numbers. Its arithmetic wraps, it stops at
a million, and a stack read past the top answers a number. In a model of its loops, no operator the check passes, with up to 48 operands, reads
a slot past those held.

## Which programs come to the loop

- **A bare CFF and an OpenType `CFF ` table** both do, through `defect_in`. The loop uses no subroutine and no width, so it matters to
  neither whose they are.
- **A CID-keyed program** resolves its Font DICT before the check and again refuses a glyph that selects none. Where the loop answers, the Local Subr
  INDEX is no longer read by the check. Without a call it decided nothing, and the evaluator still refuses the glyph where it does not read.
- **A Type 1 program** has its own walk and never comes here. **CFF2** is not opened by this route, and its table has another tag.
- **A face this program chose** is not asked, as before.

## The encoding in one pass

The same answers, read against `CustomEncoding::map` line by line: format 0 and format 1; a code named twice keeps its first glyph; of two
supplements for a code the first counts, before the table; a supplement whose name the charset lacks leaves the code to the
table; a range past code 255 numbers its glyphs on, and code 255 keeps the glyph of its own place; codes past the last glyph are numbered as
before. At most 255 ranges of 256 codes fit a `u16`. A table cut short, or an offset outside the file, is no table in either, and the
old route is then asked. A predefined encoding goes the old route. Both readers skip an entry that does not read, and the last one stands.

## The tests

Read, not run. The generated charstrings reach every arm of the loop but `return`, a call, an escape and a reserved byte; the damaged and
random ones reach those. A wrong length in the table, a stem miscounted, a mask not stepped over, a count not cleared, or an operator not asked would each be red.
What stays green:

- the loop without its `return` arm, which is harmless: it could only ask the walk more often;
- `defect_in` without the loop, and `stated_encoding` that answers nothing (C04): both are held by the counted rows alone;
- a loop of any length (C01): the longest charstring made has some hundreds of tokens.

## What is claimed

- The ADR's quotations and section numbers are right. Its counts were not made again, as this round runs nothing.
- "What is refused, and by which name, does not change" is so.
- The teaching stage's sentence that this crate's walks spend the evaluator's number leaves the loop out (C01).
- ADR 10425's note is right. Its sentence on an operator with a number too many is not true of `rlinecurve` (C03).
- **For the round that joins the train.** The hash of `crates/pdf-font/src/standard.rs` in `doc/teaching/stamps.tsv` is stale on this
  base in stage 1 and "The whole walk" of the glyph walk, and that of `content.rs` in stage 3. Other commits of the train changed both files.

## What was read, and what was not

Read whole: the commit; `embed/reach.rs`; `cff_encoding_tests.rs`; `upstream_defect.rs`; `cff.rs` 100–610; ADRs 10578 and 10425; the
record; `encoding.rs`, `index.rs` and `stack.rs` of read-fonts 0.44.0 without their tests, and of its `cs.rs` lines 74–1050. In part:
`cff.rs` 865–900 and 2495–2525, `upstream_defect/tests.rs` 455–530, 620–655 and 700–778, `loading/drawing.rs` 100–420, `cff_budget_tests.rs` 1–140,
`hostile_programs.rs` 60–175, read-fonts' `font.rs` 20–470 and 575–720, `dict.rs` around `entries`; Technical Note #5177 sections 3.1 to
4.2 and Appendix C, #5176 section 12.

Not read: the rest of those files, the Type 1 walk, `charstring_points.rs`, the subset writer's use of the walk, `launch_path`'s rows, and the rest of the teaching walk.

## Fix groups

1. **G1, the loop's bound** (C01): `embed/reach.rs`, the teaching stage with its stamps, a sentence in ADR 10578. Before the patch lands.
2. **G2, what is asked of a glyph** (C02, C03): `upstream_defect.rs`, `upstream_defect/tests.rs`, `embed/reach.rs`, the upstream draft. After
   G1, which shares `embed/reach.rs`.
3. **G3, the encoding's tests** (C04): `cff_encoding_tests.rs`.

No owner question: Q2921 is unused.
