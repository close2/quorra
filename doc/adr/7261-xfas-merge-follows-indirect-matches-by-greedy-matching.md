# 7261 — XFA's merge follows indirect matches by greedy matching

Session 2882. Status: **accepted**, built in `crates/xfa-form/src/merge.rs` (`Merge::instance`, `Task::Trial`,
`Merge::take_back`, `Data::taken`). Closes the left item of ADR 7190. Context: XFA 3.3 pages 185, 193, 341–349;
ADRs 3917, 7181, 7190. Tests: `xfa-form` `merge::tests::example_9_6_greedy_matching_fills_both_spouses`,
`example_9_9_greedy_matching_devours_the_applicants_name`, `a_global_drags_in_no_instance`,
`a_transparent_subform_is_made_for_its_contents_matches`, `a_discarded_trial_counts_against_the_budget`, and
`tests/occur_defaults.rs`.

## Context

The merge made an instance of a repeatable container past its `min` only where the container itself found data of its
name, and declined out loud where more could have come from its contents' matches. Page 338's Example 9.4 therefore
bound nothing under either `occur` reading (ADR 7190), and page 342's Example 9.6 stopped at one `employer`.

## What the pages state

Page 346 (greedy matching): once a varying container is in the Form DOM, the binding process tries to match the full
permitted number of siblings to the data, and some of those matches may be indirect. Pages 346–347's Example 9.9 says
what that means: a second `sponsor` is made because its `last` field scope-matches the applicant's `last` value, which
the applicant's own field then misses — the page calls this surprising and states it as the result. Page 342's figure
fills three `employer`s under each of two `spouse`s from flat data the same way. Page 185 orders the matches a field
inside such an instance finds: direct, then ancestor, nearer scopes first. Page 348 makes globals passive: no subform
is dragged in because a field inside it matches a global. Page 349: a container with an explicit reference whose data
is already bound is not dragged in, and the referenced data is then treated like a global.

## Decision

1. **Past the minimum, an instance is tried.** Where the container finds no data of its own and `max` permits another,
   it is made bound to nothing and its contents merged as any instance's are; whether its contents match is known only
   then. `Task::Trial` settles it: kept if something inside it took a data node no other node held, taken back
   otherwise — nodes, declines and the data it took. A container stating `dataRef` is not tried (page 349). A global
   or a shared explicit reference takes nothing, so it keeps no trial (pages 348–349).
2. **Bounded.** A kept trial has taken a data node, so a run of trials ends with the data. Every node made, a discarded
   one included, counts against `MAX_FORM_NODES`, so the work and not only what is kept is bounded.
3. **The decline is gone**: nothing is left that it named.

## What it shows of ADR 7190

`tests/occur_defaults.rs` now shows the two `occur` readings part. Under ADR 3917's reading the optional section of
Example 9.4 reads `max` 0 and is never made; under page 338's maximum of one, a trial instance is made for its field's
direct match and the delivery instructions bind. ADR 3917's reading stands (ADR 7190's argument is unchanged: page 786
is the attribute's definition), and its cost is now visible: that example's instructions do not bind.

## Cost

A varying container is tried once more per parent instance in a merge with data, and a trial that binds nothing is built
and taken back. Measured with `examples/xfa_merge_cost` before and after, release builds, over the 57 XFA documents of
`doc/todo/78` section 1 this machine holds (the set fetched from `doc/pdf.js/test/pdfs/xfa_*.link` that section describes, and pdf.js's two held `xfa_*.pdf`), the least of two runs each, on a machine
shared with three other lanes: the merge alone (`FormDom::merge` over what `Resource::read` read) has a median of
0.245 ms before and 0.265 ms after over the 50 with a `datasets` packet; the worst is `xfa_bug1718740`, 632 nodes,
1.0 ms before and 2.1 ms after (least of six). No Form DOM changed: every one of the nine forms that declined the
construction tried it and kept nothing, their data being bound already, and their decline is gone. The cost is a
millisecond on one form in a stage that runs beside the bring-up (ADR 3918), so it is taken without an optimisation; a
cheaper test before a trial (a scope with an unbound child, or an explicit reference inside) would be a measured
optimisation of its own.
