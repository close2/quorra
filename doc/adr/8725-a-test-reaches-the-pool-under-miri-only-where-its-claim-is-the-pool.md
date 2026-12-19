# 8725 — A test reaches the pool under Miri only where its claim is the pool

Session 3066. Status: **accepted, built**. Context: ADR 0450 (each test that must not run under
the interpreter declines by itself, with its reason), ADR 1259 (the mesh raster's division), ADR
8512 (the mesh budget), ADR 8241 (the strip index), ADRs 4998 and 5070 (flaky is defect).

## The failure

CI's `miri (pdf-render)` failed in `shading::tests::a_mesh_whose_boxes_pass_the_budget_is_refused_before_it_is_painted`:
Stacked Borrows reported a retag inside crossbeam-epoch 0.9.20 (`internal.rs`, `Local::element_of`)
on a rayon pool thread. Not this tree's code, and scheduling-dependent — the test passed the
interpreter on earlier commits. Its claim is a refusal before painting; only its last step, a
thousand triangles drawn over a 1000 by 1000 target, was over `MESH_PARALLEL_FLOOR` and so divided
across the pool.

## The census

Every rayon call site in `pdf-render`'s library was marked and the library's tests run on one
thread: twenty tests reach a pool. Seventeen already decline under Miri; `group_cost`'s two reach
`display_list.rs`'s drop on the pool, which is `cfg(not(miri))`. Two did not decline: the shading
test above and `strips::tests::an_index_past_four_keys_a_command_is_dropped_and_the_costs_hold`.

## The decision

1. **The shading test is made serial and keeps running under Miri.** The refusal is asserted as a
   count — `demanded` equals the boxes' clipped areas plus one visit per triangle, which a build
   that painted first would have no reason to report — and the thousand are asserted within the
   budget over the full target by the same `mesh_demand`, then drawn on a 63 by 63 raster, under
   the floor. The division's own equivalence stays `both_arms_of_the_division_paint_the_same_bytes`'s
   claim. Its thirty-second wall-clock bound is removed: the count is the claim.
2. **The strips test declines under Miri with the same reason.** Its claim is a pool of seven
   threads (twenty-eight bands, so each page-spanning mark is twenty-eight keys); a serial reading
   would test another index.

## Not done

**Bumping crossbeam-epoch.** 0.9.21 (2026-09-05) is the newest; its changelog names `Shared::null`
made const, ThreadSanitizer compatibility and an MSRV policy, nothing on the retag. `doc/stack.md`
decides a bump when one does.
