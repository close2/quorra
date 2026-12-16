# 7936 — A press blurs the old widget before the new one's `/D`

Session 2966. Status: **accepted and built** (`Viewer::pointer`'s `Pressed` arm in
`crates/viewer-core/src/viewer/pointer.rs`; test
`a_press_elsewhere_commits_the_field_before_the_new_widget_s_down`). Answers
`doc/reviews/2375-form-interaction-audit` F09.

## Context

A press on a second annotation while a widget had the focus raised `/D` on the new one, then `/Bl`
on the old, then `/Fo` on the new. `raise` commits the old widget's field at its `/Bl` (ADR 1592),
so a `/D` that submits the form or reads the field just left read the uncommitted text and a stale
total.

## What the standard says

ISO 32000-2 §12.6.3 Table 197 defines `/D` as performed "when the mouse button is pressed inside
the annotation's active area", `/Fo` "when the annotation receives the input focus" and `/Bl` "when
the annotation loses the input focus". It orders `/X` before `/E` by its fourth constraint, and it
orders none of `/D`, `/Bl` and `/Fo`. How a press gives the focus is not in the standard at all.

## Decision

A choice, stated as one: the press is the moment the old widget loses the focus, so its `/Bl`, and
the commit carried with it, come first; then the new annotation's `/D`; then its `/Fo`, the press
being what gives the focus. The order is now `/X`, `/Bl`, `/D`, `/Fo`, and `/U` at the release.
Nothing a new annotation does in answer to the press sees a field the press has already left
uncommitted.
