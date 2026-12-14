# 7349 — What a hidden appearance stream would have held

Session 2893. Status: **accepted** (built in session 2893). Context: ISO 32000-2 §8.11.3.3, Table 93, §12.5.5,
§14.7.5.2 (Table 357), §14.7.5.3; ADRs 3285, 7213, 7286. Code: `crates/pdf-model/src/content/skipped.rs`,
`crates/pdf-model/src/content/annotations.rs`.

## The question

ADR 7286 built the skipped-form walk from `draw_xobject`'s two hidden branches and left one case by name: a form an
annotation's appearance stream invokes, where §8.11 hides the appearance. An element whose `/Stm` names such a form,
or whose bare `/MCID` lives only in it, kept its place in the accessibility tree over content nobody is shown.

## The argument

1. **An appearance stream is a form.** §12.5.5 makes every appearance stream a form `XObject`, so Table 93's `/OC` on
   it skips it "as if there were no Do operator to invoke it", and ADR 7286's points 1 and 2 hold of it unchanged: what
   it would have invoked is not drawn through it, and its bytes say what it names without any graphics state.
2. **§14.7.5.3 names this case outright**: an `XObject` "directly or indirectly referenced by a page description or
   an annotation" may be a structure element's content.
3. **The annotation's own `/OC` hides it whole.** §8.11.3.3: an annotation with an `OC` entry "shall be visible for
   screen or print only if ... the group or membership dictionary indicates it shall be visible". Nothing of it is
   drawn, so the appearance stream it would have drawn is hidden as well, and is stated hidden with it — a marked-content
   reference's `/Stm` may name that stream (§14.7.5.2), and until now the page did not meet it at all.

## The construction

- **Its own `/OC` off** (`appearance_skipped`): the stream is already met hidden; it is now walked as a skipped form
  (`walk_skipped_appearance`). Its `/Subtype` is not asked, since §12.5.5 says what it is.
- **The annotation's `/OC` off** (`draw_one_annotation`'s §8.11.3.3 branch): which appearance it would have drawn is
  asked of `crate::annotation::decide`, the decision a shown annotation takes, and only a stored stream is met hidden
  and walked (`walk_hidden_annotation`): a constructed appearance is no object an element can name. A hide action that
  names the annotation is honoured first, as the draw path honours it.
- **The same conditions as ADR 7286.** Only where the structure tree is kept, and deferred like §14.9's element reads
  (ADR 3285): a reading that draws first leaves the walk and sets `structure_deferred`. The decision is the costly part
  of the second route, so it is taken only on a reading that walks, and only for an annotation stating `/AP` — which is
  why a draw-first reading states the annotation hidden but not its appearance stream.
- `walk_skipped_form` and both new entries share `walk_wanted` and `read_skipped_forms`; an invoked object is now
  asked whether it is a form before it is queued, and the root only where a `Do` named it.

## Cost

`crates/pdf-model/examples/skipped_form_cost.rs` over the corpus (1 681 paths), release, least of five, two runs:
199 documents with a structure tree, 5 937 tagged pages, and the same 2 pages that skip an object whole as ADR 7286
measured, each with the same 2 hidden objects — so no tagged page of the corpus hides an annotation or an appearance
stream, neither new route met anything, and every page takes the path it took before. The two pages read 1.27 / 1.06
and 7.02 / 6.35 ms (ADR 7286's after: 0.90 / 0.84 and 11.64 / 8.20, the difference the machine's load). The price where
a route fires is ADR 7286's walk plus, for the §8.11.3.3 route, one `decide`, on a structure reading only; `launch_path`
and `turn_path` pay nothing.

## Tests

`pdf-model` `hidden_objects` (in `text_suite`): both routes, the forms the appearances invoke and the identifiers they
carry; a form the page also draws is in neither record; untagged reads nothing; a draw-first reading defers. The
first test now states the hidden annotation's appearance stream too. `viewer-core` `headless`: an element naming a
form each route's appearance invokes leaves the tree and comes back with the layer.
