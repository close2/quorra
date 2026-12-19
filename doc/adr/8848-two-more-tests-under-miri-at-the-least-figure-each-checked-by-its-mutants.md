# 8848 — Two more tests at the least figure that states them, each held to the defects it exists to catch

Session 3081. Status: **accepted, built** (`pdf-render`'s `shading.rs` and `paint.rs`, their tests).
Applies ADR 8821's method; ADRs 1632 (the uniform run), 1457 and 0228 (the column sums), 0450,
2024, 6061 (the Miri job and its ceiling).

## The finding

In the last healthy `miri (pdf-render)` run the two longest tests left after ADR 8821 were
`shading::tests::a_uniform_run_is_the_run_every_middle_would_have_made`, 15 minutes, and
`paint::resampling::a_row_of_column_sums_is_the_per_block_arithmetic`, 9.5. Natively, without
optimisation, the first spent its time in both `simplify` and its every-middle reference, each cubic
in a run's length, over 40 lengths and 200 draws of each; the second spent 43 ms checking cells, 26
reducing and 10 building a 151 by 129 grid, six reductions of it in all.

## The decision

Each figure is the least that states the claim, and "states" is checked rather than argued: each
test is run against the defects it exists to find, written into the code it tests, and every one
must fail it at the new figure as it did at the old.

1. **The uniform run** draws a colour that holds until the next is drawn, where it fell back to the
   first colour after every draw, and asks every length below twelve, a hundred draws each. Against
   four defects — the shortcut taken over a non-finite channel, over a non-finite position, without
   the span test, and one stop early — the old figures fail on each, the rarest (the non-finite
   channel) in 14 cases of 8 000, never below length 12: a run of the infinite colour needed two
   draws of it in a row. Drawn to hold, every colour forms runs at short lengths, and at the new
   figures each defect still fails the test. A fifth defect, a uniform run not reset at a new
   anchor, passes the old test and the new alike, so it does not bear on the figures.
2. **The column sums** reduce a 47 by 41 grid by two, three and fifteen by twenty: bands of one and
   two samples, two and three, and eleven to fourteen, uneven on both axes at each factor, which is
   what the claim names. Three defects — the rounding term dropped, a non-opaque block read off the
   sums, a reciprocal floored rather than ceiled — fail it at both sizes; the floored reciprocal
   fails it only at the factor of three, at both sizes.
3. The paragraph that says why `the_divided_reduction_answers_what_the_serial_one_does` declines
   Miri had been attached above the column-sums test's own comment; it is the divided test's
   comment again.

Natively, without optimisation, the uniform run goes from about 205 ms to 25 and the column sums
from about 130 to 30, process start included. The Miri figures are in the round's record.

## Not done

Raising the ceiling, or `cfg_attr(miri, ignore)` on either: both tests check this tree's arithmetic,
which is what the job is for (ADR 0450).
