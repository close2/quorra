# 9246 — A show's readback helpers are inlined on request, since the refused font also calls them

Session 3131. Status: **accepted** (2026-12-21). Amends nothing; answers the three `frame_kinstructions`
rows of `doc/checks/launch-path.toml` that main's launch walk read above their bands. Code:
`crates/pdf-model/src/content/text/show.rs` (`place_in_text_layer`),
`crates/pdf-model/src/content/text/readback.rs` (`read_back`, `separate_text`, `space`,
`append_reversed`). The same construction, for the same cause, as ADR 1317 section 9 and ADR 1861.

## The question

Main's walk read `PDF20_AN001-BPC.pdf` at 9985.9 thousand instructions against a band ending at
9962, `xfa_filled_imm1344e.pdf` at 3294.7 against 3260, `opt_demo.pdf` at 2942.5 against 2918. A
counted row is not the machine's: which commit added the instructions, and what are they?

## Where it moved

The rows' history in the gate logs read 9944.0 to 9944.5 on the first row from 2026-12-16 to
2026-12-18 (in band), the last of them round 3044's merge check, whose tree is `be54f9c13`; then
9985.7. Both ends were built in release from `git` checkouts and their first frames counted by the
walk's own command (callgrind, cleared environment, rayon at one thread, this program's object):

| row | `be54f9c13` | `6c8c7b458` (main) | main + this ADR | band |
|---|---|---|---|---|
| `PDF20_AN001-BPC` | 9945.5 | 9985.9 | 9951.9 | 9764 .. 9962 |
| `xfa_filled_imm1344e` | 3255.0 | 3294.8 | 3259.3 | 3194 .. 3260 |
| `opt_demo` | 2909.3 | 2942.7 | 2913.2 | 2860 .. 2918 |

The two profiles diffed by function name the whole change on every row: `show_text`'s own count fell
(by 143.6, 92.2 and 77.3 thousand) and five functions that had no entry at `be54f9c13`, because the
compiler had folded them into it, appeared with more than that between them —
`place_in_text_layer` (80.9, 93.4, 77.5), `read_back` (30.2, 35.0, 29.0), `separate_text`,
`space` and `append_reversed`. Net +40.4, +39.8 and +33.5 thousand: the cost of calling them out of
line from the glyph loop. No other function moved by more than 1.2 thousand on any row.

**The commit is `88afcb2e6` (round 3064, ADR 8709).** Its `advance_through_a_refused_font` reads a
refused font's codes back through §9.10.2's `/ToUnicode` and places them in the text layer, and to
do it calls the same five helpers `show_text` calls: each went from one call site to two. A private
function with one caller is folded in at almost any size; with two it is weighed like any other
call, and these lost. The readback the clause asks for is not what the rows count: no function of
the refused path appears in their profiles. What moved them is where the compiler put the code.
The commit is named by the call sites, which no other commit of the range changed for these five,
and the attribution is confirmed by the decision below returning the figures; `88afcb2e6` and its
parent were not built on their own (two release builds, forty minutes under the day's load).

## The decision

`#[inline(always)]` on the five, each under `#[expect(clippy::inline_always)]` with the measured
reason, the documentation of `place_in_text_layer` carrying the argument. A plain `#[inline]` was
not tried: it is a hint, and ADR 1317 section 9 found it left the call where it was in the same
situation. The cost is code size: `read_back` is also inlined into its three callers outside the
show (`printed.rs`, `text.rs`), and the refused-font path carries copies of all five.

What remains above `be54f9c13` after it, +6.4 thousand on the first row, is `separate_text`'s own
callees (`ShowRun::advance`, `text_space_step`) now called out of line inside it; on the other two
rows +3.8 and +3.1 thousand inside `show_text` itself, from the range's other edits of `show.rs`.
Both are inside the bands, and no band moves. `xfa_filled_imm1344e` sits 0.7 thousand under its
ceiling, against a figure that repeats to about 0.01 %.

## Reopening

A third caller of any of the five, or a launch row's `frame_kinstructions` in `show_text`'s family
leaving its band again: diff the first frame's profile by function against the commit that last
held it, as above.
