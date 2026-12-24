# 9890 — The looks pagination takes at page areas are bounded

Status: accepted, 2026-12-23; the built part is `crates/xfa-form/src/layout/paginate.rs` (`Pager::looks`, `walked`, `overlooked`).
Context: principle 3; `MAX_LAYOUT_LOOKS`, which bounds the looks a cut takes at the form's nodes.

## The question

The looks a cut takes at nodes and lines are counted. Those taken to choose the page were not: a break names
its page area by an expression looked for among all of them, a page set in order goes through its members
for each page, and a list of overflow leaders is gone through for each page that overflows. A template
bounded only by its bytes holds some hundred thousand areas and as many breaks, and their product is hours.

## Decision

The pager keeps a count of its own, of the same kind and under the same bound as the galley's. Each walk of
page areas, content areas, page sets and leader lists adds what it goes through, before it goes through it.
Past the bound the layout ends as `LayoutError` names it, as it does for the galley's.

Three walks were quadratic with no reason and are not any more: nested page sets were copied for each
level, a padded page set was cloned whole for each page, and a repeated reference to a prototype was looked
for among all the declines.

## Not chosen

One count for both: the galley is borrowed where the pager is asked, and one form's many cuts would then
shorten its choice of pages. An index of areas by name: expressions are relative to where they are written,
so the index is a cache of answers and its worst case is unchanged.

## Consequences

A real form has some tens of areas and pages. Its count is a few thousand against a bound of 67 million.
