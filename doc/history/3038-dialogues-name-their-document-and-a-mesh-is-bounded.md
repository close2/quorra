# 3038 — Dialogues name their document, and a mesh's paint is bounded

Audit round, lane 6: Q049 (review 2473 W02, W03; 2474 G01-G03; 2478 E02). All six held on main 75b197e26.

- **W02** (ADR 8509). The GTK free text editor keeps the `DocumentId` that was in front when it was put up. It sets
  the text only while that document is still in front, and otherwise refuses by name. Test
  `viewer-gtk` `host::chrome_tests::a_free_text_accepted_after_the_focus_moved_is_refused_and_edits_neither`.
  The chooser's half was ADR 8417's.
- **W03** (ADR 8510). `quorra` puts ADR 4219's offer on its question card (`Pending::FreshCopy { document }`).
  "Go ahead" sends `SaveFreshCopy { document, Carried }`, the copy is written beside that document's file, and
  `Written` follows. Test `viewer-ui` `window::headless::a_refused_update_offers_the_fresh_copy_on_the_card_and_its_yes_writes_it`.
- **G01, G02** (ADR 8513). `bands.py` keeps a split taken by hand, with its comment, and says so. Over the machine's
  own directory it names a band whose upper bound rises, and it writes nothing without `--widen`
  (`tools/bands.sh retake|write ... --widen`). Tests: `conformance` `bands::a_retake_keeps_the_clock_level_split_its_file_states`
  (over the RX 580's own file) and `a_retake_names_a_band_whose_upper_bound_rises`.
- **G03** (ADR 8511). The survey's `reached` holds each entry once per parent (a `BTreeSet`), and `clear_leading`
  walks from a record only as it clears it. `note_reached` clears a stream reached in a parent whose record is
  already clear. Test `pdf-archive` `survey::tests::revisits_under_other_leadings_clear_each_record_once`; Y19's test
  still passes. The owner's `annex_q_audit_tests.rs` builds a `Walk` field by field, so no field was added.
- **E02** (ADR 8512). `mesh_demand` sums the boxes `Triangle::paint` loops over, plus a visit of each triangle per
  band. Past `MAX_MESH_POINT_TESTS` = 2^32 (about 15 s on 32 threads, measured), `MeshRaster` and `ShadingRaster`
  answer `BackendError::MeshTooCostly`, and render-cpu, render-gpu and render-raster carry it. Test
  `pdf-render` `shading::tests::a_mesh_whose_boxes_pass_the_budget_is_refused_before_it_is_painted`. A drawn mesh's
  bytes are the same loop's.
- Ledger: §7.5.6, §8.7.4.5.5-§8.7.4.5.8, §8.10.1, §9.3.5 and §12.5.6.6 stay `implemented`.

**Gates.** `final.sh` over thirteen crates: the eight touched (conformance on its own stage) and the hosts and lanes
that carry `MeshTooCostly`; the rest of pdf-render's 42 reverse dependencies are left to the train. fmt 0, bins 0,
windows 0, doc 0, fuzz 0, the `gates` model stage (corpus, raster_golden, drawn_while_read) 0, convert 0. nextest 0:
4146 passed, 31 skipped (audit-diff: failed 0, expected 0). clippy 101: rustc and clippy-driver exited with status 2
on two dependencies (`event-listener-strategy`, `xfa-form`), with no lint reported. Rerun alone on the same source: 0.
conformance 100: ADR 8510's Status line held `Pending::FreshCopy`, which the Status rule reads as pending, and this
paragraph was still unwritten. Rerun after both were fixed, with this paragraph as it stands: 0 (561 passed). Stamps at start and end equal (90fba5f9cc9588be).

**Left.** The Qt window's `Host::free_text` (W02); the `<name>` placeholder in `fresh_copy_question`, whose callers
include lane 3's files; `quorra-confined`'s printed offer (W03); a corpus census of mesh demand to size ADR 8512's
bound as `group_cost`'s was.
