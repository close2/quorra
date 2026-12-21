# 9519 — A sweep's claim is counted in the nodes it visits, not timed

Session 3165. Status: **accepted, built** (`pdf-render`'s `collapsed.rs`, its `mod tests`). Amends how
ADR 9190 is tested; ADRs 6061, 8821 and 9230 are its method.

## The finding

CI's `miri (pdf-render)` was cancelled at its 75-minute ceiling in runs 50796427065 and 50830889837.
The last test to end in 50830889837 is
`collapsed::tests::a_curve_flat_in_one_axis_collapses_too`, 73 minutes before the cancellation, and
the next in name order is
`collapsed::tests::a_grid_of_many_hairline_rules_is_one_fill_and_decided_in_a_sweep`, which commit
a15b2412a (ADR 9190) added. The same commit added
`the_sweep_agrees_with_comparing_every_pair`, which had not begun
when the job was cancelled and whose four thousand draws were the lesser cost of the two.

## Why it cost that

It does not hang: the sweep's loops are bounded and the test ends in under a second natively. Under
Miri, on its own clock, one rule cost 0.096 s, 2 rules 0.158 s, 8 rules 0.63 s, 16 rules 1.41 s and 32
rules 3.06 s — the `n log n` the sweep promises, at about a tenth of a second a rule. The test
planted 120 000 rules, which is hours. A draw of the pairwise test cost 0.22 s, so four
thousand are a quarter of an hour. It also held the claim to a wall clock of five seconds, which the
interpreter's clock could not have met, and which on a loaded machine measures the load.

## The decision

1. **The sweep's claim is a count.** Under `cfg(test)` a coverage tree counts the nodes a question or an
   addition visits. For sixteen rules under the even-odd rule the test asserts at least four descents
   a rule — asked against the areas, asked against the open rules, opened, closed — and at most
   `1 + 2 log2(slots)` nodes a descent. The lower bound fails where the sweep is replaced by a
   comparison of pairs, and the upper where a question walks its tree whole.
2. **The pairwise comparison keeps its four thousand draws natively and takes twenty-five under the
   interpreter**, as ADR 0463 sampled `lexer.rs`'s sweep: agreement with the pairwise answer is a claim
   about arithmetic, which every other gate makes in full, and what the interpreter adds is that the
   tree's code is sound, which the draws reach at that number too.

## What is given up

The five-second bound covered the whole of `clip_region`; the count covers the sweep. Splitting the
path and joining the marks are one pass each over its commands. ADR 9190's 20.8 s and 0.6 s stay the
measurement of the whole.

## Not done

**Raising the ceiling, or an ignore.** The ceiling is about twice a healthy run and did what it is for
(ADR 6061), and an ignore would hide a claim that sixteen rules state.
