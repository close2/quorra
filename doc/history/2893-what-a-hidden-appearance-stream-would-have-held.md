# 2893 — What a hidden appearance stream would have held

Lane 3, in `pdf-viewer-lane3` (`main` at `06dcd25fa`). A clause round on round 2888's left items.

**The reading** (ADR 7349). §12.5.5 makes an appearance stream a form `XObject`, so Table 93's `/OC` on it skips it
as a `Do`'s form is skipped, and §14.7.5.3 names an `XObject` "directly or indirectly referenced by a page description
or an annotation" as a content item. §8.11.3.3's `/OC` on the annotation hides the whole annotation, so the stream it
would have drawn is hidden too, and is now stated hidden with it.

**The construction.** `crates/pdf-model/src/content/skipped.rs`: `walk_skipped_appearance`, from `appearance_skipped`
where the stream's own `/OC` is off; `walk_hidden_annotation`, from `draw_one_annotation`'s §8.11.3.3 branch, which
asks `annotation::decide` which appearance would have been drawn (a hide action first), meets a stored stream hidden and
walks it. Both share ADR 7286's conditions through `walk_wanted` (tagged, not draw-first; the decision only for an
annotation stating `/AP`) and its loop, `read_skipped_forms`. `annotation_geometry` is `decide`'s geometry, factored out
of the draw path.

**Tests.** `pdf-model` `hidden_objects`: both routes' invoked forms and identifiers, a form the page also draws, untagged,
draw-first; the first test now also states the hidden annotation's appearance stream. `viewer-core` `headless`: an
element naming a form either route's appearance invokes leaves the tree and comes back with the layer.

**Cost.** `skipped_form_cost` over 1 681 paths, release, least of five, two runs: the same 2 of 5 937 tagged pages skip
an object whole as in ADR 7286, with the same hidden counts, so neither route fired on the corpus and every page takes
the path it took before; launch and turn pay nothing.

**The XFA merge's created data nodes** are planned, not built (ADR 7350): page 199's created node and page 202's
attribute both bind a node the packet's XML does not hold as an element, and `Data` borrows that tree, so a wider data
identity must be threaded through the whole of `Data` first. `doc/todo/78` §4a points at it.

**Ledger.** 14.8.2.4 stays `implemented`, its note naming the appearance case and two tests more. ADR 7286 carries the
amendment. No owner audit file was edited. **Teaching**, re-read whole and stamped: the page walk's Stage 3 (its
`skipped.rs` row names the appearance case) and the form walk's Stage 5 (unchanged).

**Gates.** `final.sh` over `pdf-model`, `viewer-core` and their 30 other reverse dependencies, one stamp at both ends:
fmt, clippy, bins, windows, nextest (9110 of 9110), doc, fuzz, `pdf-model`'s corpus, raster_golden and drawn_while_read,
and `pdf-archive`'s corpus exited 0; `audit-diff` failed 0, expected 0. conformance exited 100: this placeholder, and
ADR 7350's status `proposed` with no owner's question, now `deferred`. Rerun on this record as written: conformance exited 0.

**Left, in order.** ADR 7350's build (a data identity wider than an element, then pages 199 and 202); several records
under `xfa:data` (page 182).
