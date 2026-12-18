# 8645 — a show's once-per-operator decisions are three functions before its loop

Session 3056. Status: **accepted, built**. Rows: §9.3, §9.3.1, §9.4.4, §9.10.2 and §11.7.4.3 name
`content/text/show.rs`, where the code still is; the functions also cite §9.3.6, §9.4.3, §11.7.4,
§11.7.4.4 and §14.8.2.5.3. All are `implemented`, unchanged. Context: `doc/todo/74` item 16; ADRs 8574, 8589 and 8613, whose method this is; ADR 2320, which
split the loop's body by §9.4.4's steps; CLAUDE.md's rule that a change on a measured hot path is
justified by a benchmark.

## Why not `run_text_op`

Item 16 named `content/run.rs`'s `run_text_op`. It had already been split into Table 50's three
groups by ADR 2336 and moved to `run/text_ops.rs` by ADR 2406; the longest of the three is under
100 lines and reads as Table 103's rows. The text path's long function is the one every text-showing
operator reaches: `content/text/show.rs::show_text`, 185 lines under
`#[expect(clippy::too_many_lines)]`, whose reason was that "splitting the loop would split the pass".
Item 16's `BDC` arm is likewise already its own method, `begin_marked_properties` (ADR 2320); the
item now says both.

## What it is

The reason is right about the loop and wrong about the function: everything before the loop is
decided once per show-text operator, and each piece is one clause. So the loop stays whole and what
precedes it is three functions:

- `font_to_show` — §9.3.1 Table 103's "no initial value for either font or size": the font the show
  draws in, with the sentences ADRs 2550 and 2612 owe said, or `None`;
- `painting_of_show` — §9.3.6 Table 104's three operations and §11.7.4's overprinting: the
  `GlyphPainting`, the colourant notes of ADR 1311, and whether the glyphs sit in §11.7.4.4's
  first-bullet group;
- `ShowString::begin` — the string's constants and empty tallies: §14.8.2.5.3's reversal state and
  Table 120's extent.

`show_text`'s documentation, which sat above `survey_shown` and so documented the wrong item, is
back on `show_text`.

## What it costs

callgrind over `interpret` of ISO 32000-2's pages 101 to 110, three times (40 464 show-text calls),
in a probe built under the workspace's release profile from `git archive` of `main` and against the
change. Counts move by up to 0.18% between identical runs (hash seeds), so each arm ran five times.

| form | median instructions | against `main` |
|---|---|---|
| `main` | 914 274 742 (911.66M to 914.98M) | |
| `painting_of_show` returning `Option<GraphicsState>` | 920 339 740 (one run) | +0.66% |
| returning `FirstBullet`, the state built by the caller | **911 655 221** (909.34M to 913.76M) | **−0.29%** |

The first form moved a whole `GraphicsState` out of the function per operator: 3.2M instructions on
the call's line and 2.4M more in `memcpy`, ~140 per show. Returning the decision, a field-less enum, and
building the lifted state where it is used, as `main` did, removes the move; the figure is in
`painting_of_show`'s documentation. The two arms' ranges overlap, so the whole-run figure says only
that nothing was lost; `show_text`'s own inclusive count, which the hash seeds touch less, agrees in
both pairs of runs compared — 280 979 719 to 280 569 483, and 279 712 946 to 279 361 570, about ten
instructions fewer a call. No `#[inline]` was needed.

## The proof that it is a move

**The text.** `show.rs` before and after as multisets of code tokens and comment words: the code
tokens removed are the old expect's attribute and reason, and `let vertical =`, now the field
initialiser `vertical: font.is_vertical()`. Every comment moved unchanged but the three words of
`show_text`'s documentation that said Table 104's modes are "read that way below", which now name
`painting_of_show`; what was added is the three signatures, their documentation, the calls and the
struct literal's field names.

**The behaviour.** A probe hashed the `Debug` rendering of the whole `Interpretation` (display list,
reports, repairs) of every page up to the twentieth, built from `git archive` of `main` (at
`301dca40f`, which differs from the branch point only in `pdf-archive-convert`, outside the probe's
graph) and against the change, both handed one `pdf-sandbox-worker` by `PDF_SANDBOX_WORKER`. The
first walk ran without a worker, and every page a refused image touched differed: the refusal names
the running executable, and the two probes' names differ by a character. With the worker, **3 380
documents — all of `doc/corpora`, `doc/corpora-own`, `doc/pdf.js/test/pdfs` and `doc/specs` (1 495),
the openpreserve cache (293) and 1 592 of every twentieth SafeDocs file, where the walk was stopped
for time — 16 260 pages and 28 012 138 commands, are identical**, but for one SafeDocs page whose
hash differed once, at a load near 190, and was the `main` hash in three runs of each arm. Three more
documents reached the 120-second limit on different pages in the two arms and agree on every page
both reached.
