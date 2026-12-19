# 8821 — A test under Miri states its claim at the least figure that states it

Session 3078. Status: **accepted, built** (`pdf-render`'s `shading.rs`, its `mod tests`). Amends ADR
8725's first decision; ADRs 0450, 0463, 2024, 6061, 8512.

## The finding

CI's `miri (pdf-render)` ran to its 75-minute ceiling on every run from 50429007169 to 50476063695.
The job's log stamps each line, so a test's interpreted time is the gap before its `ok`. Against
50166648811, the last healthy run (339 tests, 2 774 s of tests, 46 minutes of job), the timed-out
50476063695 had spent 1 211 s on its first 243 tests — no test slower than its healthy figure — and
then nothing for 53 minutes: the next test is
`shading::tests::a_mesh_whose_boxes_pass_the_budget_is_refused_before_it_is_painted`, which the
healthy run did not hold. In 50449244898, before ADR 8725, the same test took 29.5 minutes and failed.
Nothing hung and nothing else grew: one test was new, and it alone was longer than the ceiling's slack.

## Why it cost that

Every copy placed and every centre tested is interpreted. The test placed and counted `MAX_TRIANGLES`
(2^18) copies of one triangle twice, cloned them once more for the washed raster, and drew a thousand
on a 63 by 63 raster: four million centre tests, each a run of float arithmetic and borrow-checked
slice reads. Natively the drawn thousand alone were three quarters of its time.

## The decision

Each figure in the test is the least that states its claim, and the claim is kept whole:

1. **The refusal** is 256 copies over a 4096 by 4096 target: each box is 2^24 centres, so 256 pass
   `MAX_MESH_POINT_TESTS` (2^32) and 255 do not, and both are asserted — which says more than 2^18
   copies did, since a mesh a thousandth of the count bound is still refused by its boxes. `demanded`
   is still the boxes' count, through the mesh's own raster and the washed one.
2. **The admission** is a thousand copies over a 1000 by 1000 target, by `mesh_demand`, unchanged.
3. **The drawn thousand** are drawn on 4 by 4, under `MESH_PARALLEL_FLOOR`: sixteen thousand centre
   tests. That they paint is the claim; how many pixels they paint is not.

## Not done

**Raising the ceiling.** Seventy-five minutes is about twice the healthy run's 46 (ADR 6061); the
job reached it because one test was slower than the slack, which is what a ceiling is for.
