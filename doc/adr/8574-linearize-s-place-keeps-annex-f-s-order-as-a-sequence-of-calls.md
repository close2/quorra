# 8574 — `linearize`'s `place` keeps Annex F's order as a sequence of calls

Session 3046. Status: **accepted, built**. Rows: Annex F's rows that cite `linearize.rs`
(`implemented`, unchanged; the file they name is the file the code is in). Context: `doc/todo/74`
item 16, which names `linearize.rs::place` among the long functions; habit 93 (a split proved by the
multiset of its lines); ADR 6262 (the page walks' re-entry allowance).

## What it was

`place` assigned every object of a file being linearised to its part, F.3.5 to F.3.10, in one
function of 505 lines under `#[expect(clippy::too_many_lines)]`, whose reason was that the claims are
"one ordered sequence … each depending on what the ones before it took; splitting it would scatter
the order across functions that only make sense in this one".

## What it is

The reason is right about the order and wrong about where it has to live. The order is the sequence
of calls in `place`'s body, each step a function of its own that takes what the steps before it
fixed and the `claimed` flags they share:

- `page_tree_nodes` — §7.7.3.2's nodes, which F.3.7 excludes from every page and F.3.10 places last;
- `part_four` — F.3.5's catalog and its listed entries;
- `walk_pages` — F.3.7's walks, refused past ADR 6262's allowance, answering a `Walks`;
- part 6 stays in `place`, twelve lines, then `parts_seven_and_eight`, then the outline where F.3.7
  puts it;
- `part_nine` — F.3.10's list in its own order, calling `thumbnail_runs`, `thread_information`,
  `named_destinations`, `hierarchies` (the form, structure and renditions groups whose roots count
  as theirs), `embedded_file_groups` and `the_rest`.

Two structs carry what the steps share: `Boundaries` (the catalog, the pages, the page tree's nodes
and part 4, which the walks stop at) and `Walks` (each page's closure and contents, and which pages
reach each object). The closure `claim` became a function, and the default reservation — an
embedded file stream or a `DPart` node — became `Graph::reserved_by_default`, because six steps ask
it. Every function is under clippy's line limit and its argument limit, so no `expect` is left on
any of them; `Walks::others` carries one for `Option<Option<usize>>`, which is the type the local
always had and which a field may not hold without saying why.

## The proof that it is a move

**The text.** `place` before (`main` `fa082cc3e`, lines 1379 to 1890) against the new code and the
`Graph` method, as multisets of code tokens and comment words. Every removed code token is
accounted for: five `mut` of `&mut claimed` and `&mut seen` passed where the parameter is already
`&mut`; three guards
inverted to return early — `!thumbed.is_empty()`, `!thread_array.is_empty()`, and
`dests_in_catalog.is_some() || dests_in_names.is_some()` to `is_none() && is_none()`; the form,
structure and renditions groups pushing one `category` where each named its `Category` twice; and
the old `expect`. Three comment words differ, by a quotation's closing punctuation rewrapped. The
one computation repeated is `/Names` resolved in two steps, a read of the graph.

**The behaviour.** The order of every claim and every `Seen::next` is the order the calls run, so
the output is unchanged if the steps are; tests hold it, and a probe linearised the corpus through
`pdf_transform::apply` in both of F.3's shapes, built once against `main` and once against this
change, and compared the output's length and hash per document and shape over `doc/corpora`,
`doc/pdf.js/test/pdfs` and `doc/specs`: **3062 outputs from 1531 documents, and 120 refusals, every
line identical**.
