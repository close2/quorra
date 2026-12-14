# 2886 — A value no period answers is photographed, and a node with no Kids is declined

Lane 6, in `pdf-viewer-lane6` (`main` at `5050b67ce`). An audit round on queue Q026 (review 2320's L05 and L03).

**The SIGSEGV first** (trap 338). `quorra-confined`'s `a_launch_takes_each_media_level_and_obeys_it` launched four
hosts without `--cpu`, and each spawned the instance thread that `dlopen`s the Vulkan loader and the lvp driver. The test
ends in 0.04 s, and `exit`'s `_dl_fini` then waited on the loader lock a driver thread held inside `dlopen` and LLVM's
initialisers (`gdb` on a hung run): a SIGSEGV or a hang. Every test host is now made by `a_host_at` or `launched`, both
`--cpu` and asserting no instance thread, and `no_test_host_loads_the_graphics_driver` counts the constructor calls.
Before: the first of 30 runs hung. After: 100 of 100 runs of the test and 50 of 50 of the binary passed.

**L05** (ADR 7294). `file-structure/page-tree-node-kids-is-an-array` was `TheFence`, though `recovered-structure`
rebuilds such a source and four shipped profiles take it. It is now `Declined`, with a sentence naming the profile key;
`Site::answered_by_profile` carries that key into `--remedy-sites`, which counts the site built. The key stays a
profile's rather than a site's (ADR 2502). Catalogue entry and `doc/pdfa-remedies.md` mended. Test:
`recovered::an_intermediate_node_with_no_kids_is_declined_in_the_census_and_rebuilt_under_state_every_loss`. L05 closed.

**L03** (ADR 7293, under A1176 Option 1). The `q` nesting half was built by ADR 3996, and the six object rows stay
`NotThisTarget` (a photograph takes no object out). The open half was the content-stream values row. Its pages now come
from `integer_reals`' own walk, run before the photographs are chosen: a page is photographed only where a stream it
draws states a value no period answers. A page with only answerable integers keeps its text. The row's refusal at 2u and
2a is `LIMITS_IN_A_CONTENT_STREAM`. Tests: `content_stream_photographs::a_real_past_its_bound_…` (4×10^38 photographed
at 2b, refused at 2u and 2a, part 4 not failing) and `integer_reals::a_page_holding_only_integers_…`. Witness:
`quorra-transform archive --to 2b --profile as-if-printed` photographed page 1 for the row, and veraPDF says `PASS … 2b`
(`--passed` too); 2u exits 4. L03 closed.

**Ledger.** 7.7.3.2 stays `implemented`, with the new test added; 7.3.3 stays `implemented`. No owner audit file was
edited. Teaching: `how-a-document-becomes-pdfa.md` stages 1, 2, 3, 5 and the whole walk re-read; stage 2's `Declined`
sentence widened, the rest unchanged; all five stamped.

**Gates.** `final.sh` over `pdf-archive-convert`, `quorra-transform`, `viewer-ui` and every reverse dependency (15
crates), one stamp at both ends: fmt, clippy, bins, windows, nextest (3558 of 3558), doc, fuzz (a public struct gained a
field), `pdf-archive`'s corpus and `archive_corpus` exited 0. conformance exited 100, its one failure this paragraph's
placeholder. `audit-diff` failed 0, expected 0. Rerun on this record: conformance 0.

**Left, in order.** Q026's L04 (`metadata.rs`'s `HISTORY_IS_WHAT_HAPPENED`), next round. ADR 7293's cost note (a page
photographed for both this row and blended `DeviceCMYK`) has no corpus document yet.
