# 9351 — The open labels its page by one descent of the number tree

Session 3144. Status: **accepted** (2026-12-21). Answers review 2309's P09 (audit queue Q064). Code:
`crates/pdf-syntax/src/tree.rs` (`number_floor`, `Floor`), `crates/pdf-model/src/page_label.rs`
(`PageLabels::label_of_one`), `crates/viewer-core/src/open.rs` (`Open::opening_label`, the
`Preparation`'s fourth part), `crates/viewer-core/src/open/deferred.rs` (`Open::label`).

## The question

The open read §12.4.2's whole `/PageLabels` number tree to name one page — the page it opens at —
in its announcement. A file may state a labelling range a page, so the open was linear in the
document's pages for a label of one of them, against CLAUDE.md's "a 500-page document must reach
its first page no slower than a 5-page one". The other labels are wanted only when another page is
labelled: a turn, the page panel, a label typed into the page field.

## The decision

The open asks `PageLabels::label_of_one`, which descends the tree once to the greatest key not
above the page's index (`pdf_syntax::tree::number_floor`) and resolves that one range. §7.9.7 makes
the descent sound — keys "shall be sorted in ascending numerical order", and each kid's `/Limits`
gives its least and greatest — but only where the file keeps those promises. So the descent checks
every kid's limits against its elder sibling's at each node it visits, and every key of the leaf it
reaches; a path that does not state its order answers `Floor::Unsaid`, and the label is then the
whole read's (`PageLabels::read`). The two therefore agree on every file; the tests over a
range-a-page tree and an out-of-order leaf hold that.

The whole read moves off the open: a `OnceLock` on `Open`, filled by the `Preparation`'s new fourth
part (after the outline, the page tree and the sections, and stopped by the same flag) or by the
first label asked of another page.

## What it costs

What only the whole read records — a range numbered past its style's bound
(`model/page-label-past-a-bound`), a bound reached walking the tree — is recorded when it runs, as
the outline's findings already are, rather than at the open. Labelling the opening page records an
unusable `/St` or prefix of that page's range only.

On ISO 32000-2, five ranges in one node, the descent saves almost nothing: the read's 1.62 million
instructions were `get_key` resolving `/PageLabels` out of its object stream, which the descent
pays too. The change is for the document the clause allows and the reader did not price.

## Reopening

A host that labels every page at the open, or a document class whose trees state no `/Limits`
(the descent then reads them whole, as before).
