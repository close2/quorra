# 2888 — What a skipped form would have held, built

Lane 3, in `pdf-viewer-lane3` (`main` at `73c3b68c1`). A clause round on ADR 7286's construction.

**Case one.** `crates/pdf-model/src/content/skipped.rs::walk_skipped_form`, from `draw_xobject`'s two hidden branches
on a tagged page: the skipped form is decoded by `NestedContent::of` and lexed by the interpreter's own `next_step`,
an inline image stepped over by its own `inline_image`; each object a `Do` names through the form's resources
(`resource_entry_unrecorded`: no ledger, no stream role) is met hidden, and each form among them read in turn, once a
page, under `MAX_FORM_DEPTH`. Its decode refusals and repairs stay on a dropped reader: nothing is reported.

**Case two.** The walk keeps each read form's `BDC` identifiers (inline or `/Properties`) in `MetObjects`, which
replaces the `met_objects` map and which a divided page's pieces absorb; `Interpretation::hidden_identifiers` states
them for the forms in `hidden_objects`. `viewer-core`'s `Sequence::only_in_a_skipped_form` withholds a sequence with no
`/Stm` whose one carrying stream is a skipped form, and `Sequence::of` answers nothing where an interpreted stream and a
skipped form both carry the identifier (ADR 7286 point 4). `marked` is untouched.

**Cost.** `examples/skipped_form_cost.rs` over 1 682 files, this source against its base in release, least of five, two
runs: 2 of 5 937 tagged pages skip an object whole; page 269 of `ISO_32000-2_sponsored_EC3.pdf` went 6.82 / 4.46 →
11.64 / 8.20 ms. So the walk is deferred like §14.9's element reads (ADR 3285): a draw-first reading leaves it and sets
`structure_deferred`, and launch and turn pay nothing.

**Tests.** `pdf-model` `hidden_objects`: both routes, nested forms and an image hidden, the inline image's `/Trap Do`
not met; identifiers by form; a form also drawn is in neither record; no report; untagged reads nothing; a draw-first
reading defers. `viewer-core` `headless`: the element two forms down and the one with no `/Stm` leave the tree and
come back after `SetGroup` (it fails with the walk disabled). `finished` lost its language step to `page_language`.

**Ledger.** 14.8.2.4 stays `implemented`, its sentence saying the two cases are built (ADR 7286, accepted). No owner
audit file was edited. **Teaching**, re-read whole and stamped: the text walk (Stages 2 and 3 corrected), the page walk's
2, 3 (a row for `skipped.rs`), 7 and whole, the form walk's 3, 5 and whole, the glyph walk's 3 and whole.

**Gates.** `final.sh` over `pdf-model`, `viewer-core` and their 30 other reverse dependencies, one stamp at both ends:
fmt, clippy, bins, windows, nextest (9089 of 9089), doc, fuzz, `pdf-model`'s corpus, raster_golden and drawn_while_read,
and `pdf-archive`'s corpus (ADR 7286's owed test) exited 0. conformance exited 100: this placeholder, a blockquote of
Table 93 cited to §8.11 rather than §8.10.2, and the resource fallback unmarked. After fixing those two comments in
`skipped.rs` and the page walk's Stage 3 stamp: fmt, clippy (`pdf-model`) and conformance rerun, each exited 0;
conformance exited 0 again on this record as written.

**Left, in order.** The same walk from `appearance_skipped` (a form a hidden appearance stream invokes); the XFA merge's
data nodes created by `dataRef` and attributes read as data values (XFA 3.3 pages 199, 202).
