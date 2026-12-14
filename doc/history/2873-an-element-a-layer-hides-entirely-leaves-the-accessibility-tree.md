# 2873 — An element a layer hides entirely leaves the accessibility tree, and page 338 held under `occur`'s defaults

Lane 3, in `pdf-viewer-lane3` (`main` at `5599aae60`). A clause round on ADR 7149's recorded cost and finding 2318-X12.

**The reading.** §8.11.3.1 lets an interactive processor "choose whether to use the document's current state of optional
content groups" for its features; §14.8.2.4's `shall` says what tagged *content* is, which the readback still holds; §14.7.1
keeps the structure apart from the visible content, and it is not edited; §14.9.3/§14.9.4 aim `/Alt` and replacement text at
what a person sees. No clause decides, so ADR 7189 chooses: an element optional content hides entirely is **left out** of
the published tree with its descendants. Keeping it unnamed would announce a bare role.

**The construction.** `pdf-model` records `MarkedSpan::presence`: hidden where the sequence opened inside, or was, a section
whose `/OC` is off. `viewer-core`'s `withhold_hidden` drops an element whose every content item is a sequence recorded on the
page and hidden, through `prune`, now generic over its predicate. An object reference, an unrecorded sequence, an element
with no item, and a sequence that hides only part of itself keep it. Tree before: `Chapter | Shown | A hidden map | Hidden
part | Secret | Half`; after: `Chapter | Shown | Half`; `SetGroup` on restores all six. Hosts follow unchanged. The limit: an
object reference to, or a sequence inside, a hidden `XObject` is never recorded, so its element stays.

**X12.** `xfa-form` `template::page_338s_optional_section_reads_a_maximum_of_its_minimum` and `tests/occur_defaults.rs` hold
Example 9.4. Under ADR 3917 the section reads `max` 0 and makes no template dynamic. In the merge it binds nothing under
either reading: it is nameless, and past its minimum only an indirect match (pages 346–347) could bring it in, which the
merge declines out loud when `max` is 1. The reading stands (ADR 7190). **2318-X12 closed**: page 338's example tested where
the two readings part, and the Form DOM shown to be the same under both.

**Ledger.** 14.8.2.4 and K.2 stay `implemented`; 14.8.2.4 takes the new test and ADR 7189, K.2 the three tests and ADR 7190.
Teaching: the selection walk's whole walk and stages 1–4 and the page walk's stage 3 re-read; stage 2 (a `MarkedSpan`'s
presence) and stage 3 (elements withheld) corrected; all six stamped.

**Gates.** `final.sh` over the three crates and their 30 reverse dependencies, one stamp: fmt, clippy, bins, windows,
nextest (9175 of 9175), doc, fuzz, `pdf-model` corpus, raster_golden, drawn_while_read 0; conformance 100, its one
failure this paragraph's placeholder. `audit-diff` failed 0, expected 0. Rerun on this record: conformance 0.

**Left, in order.** A presence for §14.7.5.3's object items and for sequences inside a hidden form `XObject` (ADR 7189's
limit). Following indirect matches in the merge would make page 338's reading visible (ADR 7190).
