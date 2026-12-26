# 3349 — A whole copy holds every page and every edit, or it is refused by name

2026-12-26, `pdf-viewer-audit3349`, `round-3349` at `c57bab522`. ADRs [10326](../adr/10326-a-copy-states-a-page-tree-over-the-pages-found.md) to
[10331](../adr/10331-the-flagships-confined-window-offers-the-copy.md). Mends `3348-C01`, `C02` and `C03` of
[review 3348](../reviews/3348-passwords-rebuilt-saves-and-one-reading-read-as-changes-audit.md).

- **C01.** Where a rebuilt file's catalog leads to no page, the offered copy states a page tree over the pages shown, and says that their order is this program's.
  A `/Root` that names no catalog gets one, which `poppler-742-0-fuzzed.pdf` was refused for.
- **The general rule.** The writer refuses a copy that would lack an edit, a page shown, an annotation added or a file attached, and names it. The
  unsaved mark stays on.
- **The same silence elsewhere.** `optimize` and `redact` wrote a file with no page for such a source and refuse it now. Split and merge take the pages
  from those shown. The converter already compares its file with them.
- **Found beside it.** An annotation on a page whose dictionary is cut was dropped at every save. It is written with the entries that were read.
- **C03.** A save the writer refuses fires `postSave`.
- **C02.** An undo leaves the focus on an annotation that is still on its page, and takes it off a field whose page went.
- **The save walked by hand** in quorra, GTK, Qt, the confined windows, .NET and the C interface. No window puts up a file chooser: the copy goes beside the original
  under a free name and never over it, and the window stays on the original. `quorra-confined` offered no copy and so lost the edits;
  it offers one on its card now. One finding is left, `3349-F01` in
  [review 3349](../reviews/3349-the-first-of-two-saves-in-flight-answers-for-the-second.md).
- **Code read for the walk.** `viewer-host` `saving.rs`, `native_window.rs`, `kept_edits.rs`; `quorra` and `quorra-confined`; `viewer-gtk`; `viewer-qt`; `viewer-ffi`; `hosts/windows`.

**Gates.** All ran in the shared compile slot. `clippy -D warnings` on the six crates with changed sources: exit 0. `check --tests` on ten crates: exit 0.
`viewer-core`'s `fresh_copy`, `script_form`, `marks_on_the_page_shown` and `one_way_to_ask_for_a_page`, `pdf-syntax`'s `fresh_copy` and `encryption_fixtures`, and `pdf-model`'s
`forms_suite` (584 passed): 0 failed. The slot has neither the standard, the committed documents nor a worker, so the tests that need one failed there on that alone and are the
clerk's, as is every corpus walk. Each new test was red on the base first, but for the two in `crates/pdf-syntax/tests/fresh_copy.rs`, which name an error the base does not have.
