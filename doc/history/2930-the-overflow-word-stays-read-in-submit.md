# 2930 — The compute lane's overflow word stays read inside submit, by measurement

2026-12-15, `pdf-viewer-lane3`, branch `round-2930` on `main` `49b846314`. ADR 7645; ADRs 7646 to 7652 and
Q2431 are unused. Review 2327's H06, the one perf slot.

- **Measured first** (`frame_budget` with a probe kept out of the tree, 1600 × 1000, five rounds, load 28–35):
  - one compute frame (ISO 32000-2 page 101, `step`): the in-submit overflow wait 0.86–2.66 ms, phase 4's wait
    after it 0.004 ms. `Device::render` runs submit and complete back to back, so moving the read gains
    **zero by construction**;
  - `personwithdog.pdf`'s step: its two frames are `finish::draw_once` → `Device::render`, one after the other
    (ADR 3701), never `submit`/`collect`. `own_space.rs`'s pair probe printed nothing in three runs. **The
    overlap is zero today, and H06's change alone keeps it zero.** Upper bound for any overlap there: the page
    frame's device tail, an overflow wait of 0.72–1.65 ms plus the copy's device share, against a black walk
    of 15.9–22.0 ms in a 133–155 ms step. That is **≤ ~1–2 %**, and only after `finish` is restructured.
- **Read, and written down** (ADR 7645): `Device::submit` also completes every compute frame whose chain
  stamped the device's one set of compute queries, so the stamps' read would have to move as well. A re-run
  at the collect is unsafe after the black frame's encode, because `settle_atlas` may reset the allocator
  after the chromatic submit. A correct construction settles a held frame before the device's state next
  moves, and the device keeps the frame's encode, damage plan, viewport, streams and texture.
- **Decided: not built.** A millisecond or two on a route no gate row draws through, against held re-run
  state, a settle point at every entry, and a wrong picture if one is missed. `submit_encoded`'s comment now
  carries the figures and points at ADR 7645. No band moves; the A/B was not built, so there is no forced
  overflow test on a held frame (the existing `capacity_growth` suite covers the re-run on `render`).
- **Teaching**: `how-a-page-lands-on-the-screen.md` Stage 5 re-read whole against `render.rs`. Nothing it
  says changed; re-stamped.
- **Queue**: 2327-H06 marked DECLINED r2930 (ADR 7645) in `audit-queue.md`.
- **Left**: if a gate row ever draws through `Device::submit`, or `finish` becomes submit, walk, collect, then
  build the held-frame settle with a forced-overflow test on a held pair. ADR 3702's single device frame for
  both planes would remove personwithdog's second frame altogether.

**Gates.** `final.sh` (`-p` raster-gpu and its 7 reverse dependencies; no public type changed, so no fuzz;
the turn walk; no launch walk, as the first frame's path is unchanged). Stamps were equal at start and end:
fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (1557 run, 1557 passed; audit-diff: 0 failed, 0 expected),
doc 0, programs 0. conf 100: this paragraph's placeholder alone (`every_record_since_the_rule_states_its_gates`).
turn_path 101: `22060_A1_01_Plans.pdf` turn 269.61 and seventh 260.02 ms, above 216.30 and 216.20. Its three
children read 175.5, 269.6 and 439.8 ms turn at loads 22.8 to 24.5, with turn interpretation alone at 207.6 ms.
Every other judged row was inside its band. The round's only source change is a comment, so the compiled
program is `main`'s. With this paragraph written, conf was rerun on the final source: conf 0 (540 of 540).
