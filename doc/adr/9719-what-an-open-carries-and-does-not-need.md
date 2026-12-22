# 9719 — What an open carries and does not need

Status: accepted. Session 3216. Clauses: ISO 32000-2 §7.5.6, §9.9, §11.3.4. Follows ADRs 2666, 2944 and 9527.

## Context

`xfa_filled_imm1344e.pdf`, one page and large, opened in 174.1 thousand instructions of this program's own against a
band that ends at 173, and reached its first frame in 3262.8 against 3260. `opt_demo.pdf` opened in 313.5 against 313.
No one change had done it: each of several rounds added a little to every open. The profile, function by function
against `main`'s, named the reading of cross-reference trailers, the work kept for the unsaved mark, and one comparison
that was dear before any of them.

## Decision

1. **The newest section's trailer is taken whole**, its entries shared, instead of being merged entry by entry into an
   empty one. An older trailer's key is looked up in what is merged before it is compared with the twelve names that
   describe a section, since an update restates nearly every key.
2. **No work is held before there is any** (`ViewState`'s `in_file`, `UnsavedMark::opening`): both are absent until a
   save or a document's script makes one, and absent compares as none. An open made two empty copies and dropped them.
3. **Two compositing spaces are compared variant against variant.** Each solid paint asks whether its group's space is
   the page's, and the question built two ordering keys: 90 instructions each time, now 13. The cost is a second
   statement of what tells two spaces apart, which a test holds to the first over every pair of kinds.
4. **An sfnt's directory is read once a program**, and again only after a repair wrote a new one. The repairs each read
   it: 28 readings for the four programs of ISO 32000-2's first page, 176 thousand instructions, now 8 and 23.

| own instructions, thousands, one child each under callgrind | open | band | first frame | band |
|---|---|---|---|---|
| `xfa_filled_imm1344e.pdf` | 174.1 → 169.8 | 168..173 | 3262.8 → 3213.6 | 3194..3260 |
| `opt_demo.pdf` | 313.5 → 312.2 | 306..313 | 2917.6 → 2879.3 | 2860..2918 |
| `PDF20_AN001-BPC.pdf` | 1862.3 → 1856.6 | 1854..1892 | 9959.1 → 9910.2 | 9764..9962 |
| `ISO_32000-2_sponsored_EC3.pdf` | 18365.2 → 18359.6 | 18503..18878 | 87196.6 → 86985.6 | 86178..87919 |

The last document's open was below its band before this change and is no nearer to it.

## What was left

The guard against an object that loads itself hashes a thread's identity at each load, 146 instructions and some two to
five thousand of an open. Taking it out would put two rows below their bands' low edges, and a band is the owner's
to move.

Tests: `pdf-colour`'s `equality_agrees_with_the_order`; `viewer-core`'s `unsaved_mark`; `pdf-syntax`'s
`cross_references`; `launch_path`'s counted rows.
