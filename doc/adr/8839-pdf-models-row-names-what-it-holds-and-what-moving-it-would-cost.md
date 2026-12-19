# 8839 — `pdf-model`'s row names what it holds, and what moving the largest out would cost

Session 3080. Status: **accepted** (the restatement, built); the move is **proposed**, not taken.
Context: CLAUDE.md principle 4 (each crate with one stated responsibility); review 2312 finding A03.
Files: `doc/crate-map.md` (`pdf-model`'s row), `crates/pdf-model/src/lib.rs` (*What this crate
holds*). Test: `conformance` `crate_map::a_crates_row_names_every_large_subtree`.

## Context

The row stated the page — page tree, interpreter, annotations, optional content, Type 3, image
decode — and named none of `xfa/`, `pdfua/`, `media/` or `submission.rs`, the first two each over
one part in twenty of the crate's lines (`find crates/pdf-model/src -name '*.rs' | xargs wc -l`
counts them). A student opening the map for "where does XFA's PDF half live" did not find it.

## Decision

The row's responsibility names the document-level readings beside the page, and its prose gives each
of the four subtrees a sentence; the crate doc carries the same list. The gate reads the row against
the crate's tree: every top-level module over one part in twenty is named as a word. It holds for
`pdf-model` alone. The same reading finds other rows silent on a large module
(`pdf-render`'s, review 2312's A04, among them; `xfa-form`'s `merge`; `pdf-archive`'s `table`); each
joins `ROWS_THAT_NAME_THEIR_SUBTREES` when its row is restated, which is its own round's work.

## The move, priced

`xfa/` reaches ten sibling modules (`action`, `annotation`, `forms_data`, `page`, `repair`,
`restriction`, `rich_text`, `submission`, `variable_text`, `view`) and eleven crates name
`pdf_model::xfa`; `media/` reaches eight and is named by eight crates; `pdfua/` reaches ten and is
named by five; `submission.rs` reaches twelve. (`grep -oE 'crate::[a-z_]+'` over each subtree and
`grep -rlE 'pdf_model::<m>\b'` over the workspace count them.) None is a leaf: each sits on
`view`'s state or on the annotation and forms readings, so a crate of its own would either depend on
`pdf-model` — and `pdf-model`'s own callers of it (`view`, `submission`, the PDF/UA checks over XFA)
would have to move with it or invert through a trait — or take those modules with it. `xfa-form`
already holds the half of XFA that needs no PDF (ADR 4277). The cheapest real cut is therefore
`pdfua/` beside `pdf-archive`, the other conformance reader, at the cost of re-exporting it from
`pdf-model` for its five callers; `xfa/` and `media/` stay until `view` is split, because moving
them first would add a dependency cycle broken only by a seam nobody needs yet. No move is taken in
this ADR; the owner decides whether `pdfua/` moves.
