# 2865 — Text on a layer that is off is not offered to a pointer

Lane 3, in `pdf-viewer-lane3` (`main` at `6548046f3`). A clause round for finding 2669-F01: a drag over the place
where text on an optional-content layer that is off would sit selected that text, as it selects mode 3 text,
because `Placed` did not record that §8.11 had hidden the code. ADR 7125; supersedes ADR 5557's last paragraph.

**The reading.** ADR 5557 said the specification says nothing about selection. That was a silence that had decayed.
§8.11.3.1 states: "[a]n interactive PDF processor may choose whether to use the document's current state of optional
content groups" for "searching and editing", and NOTE 2 (informative) sorts the features: cursor tracking honours
on-screen visibility, a full-text search engine processes all content. So the choice is written down as a permission
being exercised, not as a silence being filled.

**The field.** `pdf_model::content::Placed::presence: Presence` takes `Shown` or `HiddenByOptionalContent`, a type of
its own rather than a flag word. `show.rs` sets it from `is_hidden` and `readback.rs::append_reversed` sets it for
§14.8.2.5.3's reversed pieces. Mode 3 is `Shown`. Every code is still placed (ADR 5557).

**The window.** In `viewer-core/src/select.rs`, `reachable` keeps `position_at`, `over_text` and `quads_for` off hidden
codes. `Hidden` holds each hidden run together with the whitespace written for it, and `geometry.rs::selected` leaves
those bytes out of the text, borrowing as before where none are in range. `editing.rs::logical_selection` splits the
structure's pieces around the same bytes. For the find bar, `Order` carries `Hidden`, so no match begins on a hidden
character and the cursor compares past hidden ones: a phrase the screen shows whole is found. No host computes a
character, so every drag host (quorra, GTK and its confined window, Qt, the C ABI) follows without an edit of its own.
`lines_for` and the accessibility tree are unchanged (ADR 7125 point 5).

**Tests.** `select` unit tests: a pointer, highlight, copy and search over a hidden middle word, and mode 3 not hidden.
`headless::a_drag_selects_nothing_of_a_layer_that_is_off_and_all_of_it_once_it_is_on`: the text on either side, the
section alone, mode 3, and `SetGroup` on. `text_layer`'s off-layer and invisible tests assert each code's presence.
`redact::text_on_a_layer_that_is_off_is_removed_as_drawn_text_is` is untouched.

**Ledger.** §8.11.3.1 stays `implemented`; its code, tests and note take the permission and ADR 7125. Teaching:
`how-text-is-selected-and-copied.md` stages 1, 3, 4 and 5 corrected for presence, `reachable` and `Hidden`, and its
whole walk and stage 2 re-read unchanged; the glyph walk (whole, 1, 3, 4), the page walk (whole, 2, 3) and the
form-field walk (1, 2, 3, 5, 6) re-read whole, unchanged. All stamped.

**Gates.** `final.sh`, one stamp: fmt, clippy, bins, windows, nextest (9028 of 9028), doc, fuzz, `pdf-model` corpus,
raster_golden, drawn_while_read 0; conformance 100 (539 of 540, this paragraph's placeholder alone); `audit-diff`
failed 0, expected 0. Rerun on this record: conformance 0.

**Left, in order.** Whether a screen reader (`lines_for`, the tree) leaves out a switched-off section. 2669-F01 closed.
