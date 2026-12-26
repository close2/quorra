# Review 3361 — A value put back where it stands

2026-12-26. A read-only audit of round 3358 (ADRs 10362 to 10366), one commit, at `7809b31fc` in the worktree `pdf-viewer-audit3361`. Nothing was
built, and no test or gate ran. One finding was also seen with a transform binary built earlier; the others rest on the code read. Each names the test a
fix round writes first, and no such test has been seen red.

Findings: [findings.json](3361-a-value-put-back-where-it-stands-audit/findings.json). **0 high, 2 medium, 2 low.**

| id | severity | what | since | group |
|---|---|---|---|---|
| 3361-C01 | medium | Taking a file out frees its objects although a formula, a page or a second key of the tree still names them, and nothing is said | older; rewritten here | G1 |
| 3361-C02 | medium | The window cannot take out a listed file whose key is written in UTF-16BE, and accepts a second file of the same name | older | G1 |
| 3361-C03 | low | Two files under one key: once the name is taken out, the guard refuses every save | this commit | G1 |
| 3361-C04 | low | Two places still compare the reference as written with one that leads through another object | the last of 3353-C01 | G2 |

**The danger the commit was read for was not found.** For every object that is not only a reference, `place_of(id)` answers `id` itself, and so it does for
a missing, free or null object, a cycle and a chain past the bound. In an ordinary file the name and the place are therefore one, and a set filled by one and asked by the
other still finds everything. A mix can lose something only in a file with a chain. No redaction was found that takes less than before.

**C01 is the one to mend first.** Of the 8 documents of the pdf.js corpus with a tree of embedded files, 4 are papers made by LaTeX in which every file in the tree is also
a formula's. Removing one there leaves a null in the formula's `/AF`. Both writers were built to say when another object still names the file, and ask two
places of the eight §14.13 lists. It is medium because the person asked for that file to go and its bytes stay in the earlier revision. In the case of two keys, a
file nobody named is lost as well; no such document was found.

## 1. `place_of` and `value_of`

| case | answer | right |
|---|---|---|
| An ordinary object | the object itself, after one lookup | yes |
| A chain | the last object and its value; the bound is the one `resolve` has, so the two agree on every chain | yes |
| A cycle, a chain past the bound, a missing or free object | the name asked for, and null | yes: a writer that puts a value there replaces nothing |
| Another generation | the whole identifier is the key; a wrong generation is missing | yes |
| In an object stream, or encrypted | read through `Document::get`, as every other object | yes |
| A supplemented document, or an update being gathered | the free function takes the lookup, and `Update::stated` hands it the update's own copy first | yes |

## 2. Sets and comparisons of objects

"Same" means that both sides use the name, or both the place. Where they differ, only a file with a chain loses anything.

| where | filled by | asked by | same |
|---|---|---|---|
| `pdf-model` `view/writing.rs` `Update::put`, `current`, `writes` | place | place | yes |
| `writing.rs:1597` the kept `/Annots` | the name listed on the page | the same list | yes |
| `writing.rs:3301-3330` and `structure/owners.rs:331`, object references | name | name in `/Obj` | **no**: C04 (a) |
| `writing.rs:694` fields that inherit a value | name in `/Parent` | name in `/Kids` | no: at worst a field is given the value it had already |
| `writing.rs:1820` fonts of an appearance | place | name | no: only this save's own objects are looked up, which are no chains |
| `view/writing/unheld.rs` marks listed; objects written | name; place | name; place | yes |
| `pdfua/filing.rs:482` the sibling a new element follows | name in the parent tree | name in `/K` | no: the element goes last instead of after its sibling |
| `attachment/filing.rs` streams of a file | place | place | yes, but too few places are asked: C01 |
| `merge.rs`, `split.rs` pages, fields, elements, pruned fields | place, with the links that led there beside it | place or link | yes |
| `merge.rs`, copies of a page's annotations placed twice | name | name | yes |
| `structure/hierarchy.rs`, `keys.rs`, `write.rs` | place | place | yes |
| `update/structure.rs` elements, victim, order | place | place | yes |
| `update.rs` `take_out` | name in `/Parent` | name in `/Kids` | **no**: C04 (b) |
| `redact.rs`, `redact/traces.rs` removed annotations | name and place | either | yes |
| `redact.rs` replaced objects, pages, fields, elements | place | place | yes |
| `redact/traces.rs` `files_of_the_whole`, the document part of a page | name | name | yes; a part behind a chain goes unnamed in a warning |
| `redact.rs` fonts only the region used | name | name | yes; behind a chain the font is kept, and the report says so |

## 3. The transforms, by hand

One tagged file with a form, notes and an outline, taken through each verb.

- **Merge and split.** Pages, form, kept elements, parent tree and outline come out as before. A `/K` that is an array object of its own is now read as an array.
- **Optimise.** The copy starts from the same root and keeps the same edits.
- **Redact.** The page object, its annotations and their windows, the fields' values, the elements and the packet are found as before. Page, annotation and form
  dictionary are now replaced where they stand, so a page behind a chain no longer crosses unredacted by another way to it.
- **Insert and delete.** Elements of a deleted page go, elements with an `/ID` stay, and the parent tree keeps its positions. C04 (b) is the exception.

## 4. The structure tree and the PDF/UA claim

A healthy save keeps the claim. `Unshown::PagesCarriedUntagged` is set only where a page of form data was really placed; annotations, fields and files do not set it. A
file that claims nothing is answered as such. An imported annotation gets a key and an element of its own, and `/StructParent` is left out both ways. In C01 the
claim stays although a formula lost its file; the comment in the transform that says why rests on the check that asks too little.

## 5. The guard

Followed and not refused: a note moved, resized, retyped or answered anew; one of these and then deleted; an annotation the person added, then moved; a file taken out and another
attached under its name; a file taken out of a deep tree, of a direct tree, or as the only one. Refused without need: C03. `Unplaced` is asked after the writer's own
refusals and only where pages were found by searching.

## 6. The cost

No loop over all objects of a file gained a second read of one: each `place_of` is one more lookup among objects already read. The most added lookups are in a merge or split of a large tagged file, some
for each element, page and parent-tree entry, beside a walk that already reads each of them. The search for a free number is run once a document, as before. Nothing was measured.

## Fix groups

1. **G1, the attached files** (C01, C02, C03): `attachment/filing.rs`, `view/attachments.rs`, `view/writing.rs` (`write_filings`) and `view/writing/unheld.rs` in
   `pdf-model`; `attachments.rs` in `pdf-transform`.
2. **G2, the last raw names** (C04): `view/writing.rs` (`write_rearrangements`, `unreferenced_in_structure`), `structure/owners.rs`; `update.rs` in `pdf-transform`.
   It shares `view/writing.rs` with G1 and follows it.

`3251-L04`, open in the queue, looks mended in this tree: `view/attachments.rs` asks `Tree.cut` before a file is attached or taken out.

## What was read

**Whole:** the commit's changes to every source file under `crates/*/src`; `document/objects.rs`; `view/writing/found_pages.rs`; `redact/parent_tree.rs`; `redact/annotations.rs` but its tests; `update/structure.rs`; in
`pdf-transform`, `structure.rs` with `hierarchy.rs`, `keys.rs`, `reconcile.rs` and `write.rs`, `merge/appearances.rs`, and `form_subset.rs` from the walk on.

**In part, the changed functions and those around them:** `document/numbering.rs`, `tree.rs`, `view/writing.rs` (about 1 800 of its lines), `view/writing/unheld.rs`,
`view/writing/template_widgets.rs`, `view/pages/supplied.rs`, `view/attachments.rs`, `view/comments.rs`, `attachment.rs`, `attachment/filing.rs`, `pdfua.rs`, `pdfua/filing.rs`,
`structure/owners.rs`, `page_tree_edit.rs`; `merge.rs`, `split.rs`, `optimize.rs`, `update.rs`, `page_tree.rs`, `attachments.rs`, `redact.rs`, `redact/traces.rs`, `redact/xfa.rs`.

**Not read:** the rest of those files; `redact/undrawn.rs`, `redact/verify.rs` and `redact/traces/split.rs`, searched for object identities only; the window's own code beyond what is cited; most of the commit's tests and its ledger rows.
Rounds 3335, 3345, 3346, 3347 and 3357 were left alone; no finding was matched against their unfinished work.
