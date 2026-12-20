# 3089 — A carried name said, a field's formatting sent, and an annotation named by its contents

2026-12-19, `pdf-viewer-lane6`, branch `round-3089` on `main` `c7ae6b6e1`. ADRs 8910 and 8911 (8912 to 8917
unused); no question. Lane 6, audit queues Q057 (2321-W11, W12, W16, W17, W18, W20) and Q058 (2325-Y05, Y08, Y09,
2327-H08, 2334-P06, 2335-J06, 2343-C06).

- **2321-W11, W12**: no longer held: the page walk teaches the three `Coverage` lanes and ADR 0016 (`cb06817d7`), the
  glyph walk `installed_wider` and its trigger (`8432abe7e`), each checked against the code. W16 to W20 as marked.
- **2335-J06**: held. `update.rs`'s `NOT_CARRIED` names the catalog's `/Dests` beside `/Names`, and both say that a
  carried link or action naming a destination is resolved among this document's names (§12.3.2.4's two homes are one
  namespace). Test `a_carried_link_s_name_is_said_to_resolve_among_this_document_s_names`: before, no warning named
  `/Dests`; after, one. Carrying or renaming the incoming names (merge's `free_key`) is not taken.
- **2343-C06** (ADR 8910): held. FDF writes Table 249's `/RV`, and XFDF writes `<value-richtext>` beside the single
  `<value>`, without a leading XML declaration. Each is written only where the `/RV` is well formed and states the
  value's characters (ADR 1635's comparison); otherwise `owed` says why it was left out. Test
  `a_rich_text_field_exports_its_rv` round-trips both formats through their importers: before, no `/RV` in
  `submission.rs` at all.
- **2325-Y08** (ADR 8911): held. An element with no text, `/Alt`, `/T` or field is named by the `/Contents` of an
  annotation it references, as this view shows it. Test `an_annotation_element_is_named_by_the_annotation_s_contents`:
  before `""`, after `Check the totals`.
- **2325-Y05, Y09**: held, not started. Each adds an `AccessibilityNode` field that must reach `viewer-confined`'s
  `panels.rs`, `viewer-ffi`'s ABI and `quorra.h`, and `viewer-accessibility`'s `tree.rs` (Y09 can take
  `encode_languages`' `(offset, tag)` shape); carried part way it drops as silently, so each wants a round.
- **2334-P06**: held, priced past half a round and stopped: `Document` keeps its open-time key, so `/EFOpen` needs a
  stream decrypted with a later key, a refusal typed apart from a filter error, and an ask at the host's policy point.
- **2327-H08**: not taken; for Q060's C02, they share render-cpu's knockout pixmaps. **Ledger**: §12.3.2.4,
  §12.7.8.3.2, §14.9.3 stay `implemented`. Owner audit files: none. **Left**: Y05, Y09, P06, H08.

**Teaching**: the text walk's Stage 3 was re-read whole and stamped, unchanged (`accessibility.rs` changed).

**Gates.** `final.sh` covered pdf-model, pdf-transform, viewer-core and their 29 other reverse dependencies, plus
the three pdf-model walks. Both stamps were equal. fmt 0, clippy 0, bins 0, Windows lint 0, doc 0, conf 0, corpus 0,
raster_golden 0 (974 held, 0 moved), audit_diff 0. nextest 100: 9 575 of 9 577 passed. The two failures,
render-raster's `a_turned_sub_pixel_rule_carries_its_area_on_both_backends` and viewer-device's
`a_window_opened_zoomed_steps_without_its_lines_after_the_idle_build`, both tripped `gpu_lock`'s hang marker. A
frame section on the shared card hung with an amdgpu GPU fault at 23:15, and no hardware section runs until a person
reads `journalctl -k` and removes `/run/lock/gpu.lock.pdf-viewer-hung` (ADRs 2665, 2740); neither test touches a file
this round changes. drawn_while_read 101 (`bug1771477`, the flake of rounds 3021 to 3051): rerun alone, 101, then 0
with `submission.rs` at `main`, then 0 with this source (2 of 2). `records` alone was run on this record: exit 0.
