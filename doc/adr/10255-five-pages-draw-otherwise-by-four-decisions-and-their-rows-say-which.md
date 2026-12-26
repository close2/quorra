# 10255 — Five pages draw otherwise by four decisions, and their rows say which

Session 3336. Status: **accepted**. Clauses: ISO 32000-2 §8.5.3.3.2, §10.3.2, §10.7.4, §12.5.4, §12.5.6.6 Table 177,
Table 228. Context: ADRs 0458, 0482, 5767, 6517, 7270, 8713, 9728; the owner's A2260, A2564 and A2721.
Rows: `doc/checks/fixed-documents.toml`. Test: `render-cpu`'s
`aliased_past_the_range::a_fill_whose_corners_are_past_any_page_paints_the_page_s_share_of_it`.

## Context

`fixed_documents` was green on 2026-11-29 (record 2347) and red in five of 73 rows on 2026-12-25. No merge ran it between,
so four commits each moved a page's ink and nobody was told. All four are on `main`. They were found by halving the
history between the two dates, each commit built and each page drawn. Every picture was compared, looked at, and judged by the clause.

## What moved each

| document | ink on 2026-11-29 | now | the change |
|---|---|---|---|
| `4605705.pdf` | 146.043 | 102.044 | `fa009a5a7`: 98.930, one white fill drawn. `96e5393b3`: 102.253, the press. `de3379847`: 102.044, that fill's edge pixels |
| `2883540.pdf` | 158.219 | 161.439 | `96e5393b3`: `DeviceCMYK`'s corners |
| `5589519.pdf` | 81.432 | 84.185 | the same |
| `2022430.pdf` | 45.380 | 46.353 | the same |
| `sumatrapdf-LINK-1618-0.pdf` | 11.988 | 12.044 | `bc16cdb7d`: a free text's text begins inside its border |

## The decision: all five pages are right now, and the rows follow

**`4605705.pdf`.** Its content streams are noise in places, and one of the marks they still state is a white nonzero
fill whose corners lie up to 2 × 10^15 points from the page. Until ADR 5767 that fill left nothing on the page. §8.5.3.3.2 decides it: a
point is outside only where the winding number is zero. The number was taken at every pixel centre in 60-digit
arithmetic by a script that shares no code with either rasteriser: it is not zero at 84 471 of the page's 199 456
pixels. Of the 66 894 pixels that changed by more than 30 levels, 66 015 are among those and the rest lie along the fill's
edges, where §10.7.4 has a pixel painted that the shape only touches. ADR 7270 brought those: 1 073 pixels, 0.209 of ink. The window shows the same picture: the graphics
device refuses a coordinate past 10^9 by name, and the processor draws the page.

It looks worse, and it is what the file says. The earlier picture is what its producer meant before the bytes were damaged, which no
clause lets a reader guess.

**The three CMYK pages.** §10.3.2 has a processor establish what `DeviceCMYK` means and names no press. The owner chose
the shipped one (A2260) and ADR 6517 took the sixteen corners from it. Its inks are darker than the
swatch values before them, so all three pages gain ink and no mark moves.

**`LINK-1618-0.pdf`.** Its free text annotations state no appearance, so their text is set by this program. The owner took
ADR 8713's reading (A2564): Table 177's inner rectangle holds both the text and the border, so the text begins where the
border ends. It wraps to a narrower measure and gains 0.056 of ink. `3995869e6` moved the same text once more at the same
ink: a right-justified line no longer ends a space short (ADR 9728, the owner's A2721).

## The rows

Each band keeps its width, two levels and for the last a fifth of one, about the new figure, and each row says what its
figure was and why it left. The defect each row was made for still falls outside its band.

`a_fill_whose_corners_are_past_any_page_…` holds the rule `4605705.pdf` showed, in both fill rules, with every pixel's
answer worked out by hand. On the commit before `fa009a5a7` it
is red: the whole fill is missing, because an extent past 2^31 pixels on both sides did not fit that converter's integers.

## So that it is not unseen again

`tools/batch.sh gates --merge` has run this gate all along (`t3-fixed_docs`), but a merge clerk runs a list of its own that left it
out. The list has it now, with its cost.
