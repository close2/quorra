# 8398 — The window ABI carries the annotation gesture out

Session 3024. Status: **accepted and built**. Context: ADR 8389 (the gesture, the keys and acts
34, 35, 29, 30), ADR 2104 (marks read on a repaint), ADR 1264 (§12.9's traced path as a mark),
RFC 0010 (the Windows host over `quorra_window`). Clauses: ISO 32000-2 §12.5.2, §12.5.5, Table 167
bit 8. Held by `viewer-ffi` `window::arranging_tests`; the C# compiled by `tools/dotnet-check.sh`.

## What was missing

The Windows host drives a `quorra_window`, and `quorra_window_press` handed `QUORRA_ACT_ARRANGE`
and `QUORRA_ACT_DELETE_HELD` back to it. It could ask `quorra_annotation_at` and
`quorra_annotation_quad` only of a `quorra_viewer` it does not hold, and no entry point sends
`Edit::Move`, `Edit::Resize` or `Edit::Delete` at all: the gesture "then the caller's" had no way
to finish.

## The decision

- **The window carries the two acts out itself**, with the `viewer_host::Annotating` its shared
  state already held: `e` toggles the mode, Delete deletes what is held, Escape lets go first, and
  in the mode `quorra_window_pointer` gives every pointer event to the gesture and none to the page.
  The decisions are the three toolkit windows' own, and a caller cannot get them wrong.
- **The outline is a mark**, as §12.9's traced path is: `quorra_window_held_annotation` answers the
  held object and its outline (where a drag would put it while one lasts), and a change of it owes
  `QUORRA_REPAINT_MARKS`. The Windows host reads it with the other marks and draws the outline
  and a square at each corner in the accent colour.
- **The numbering does not move.** Keys 34 and 35 and acts 29 and 30 keep their numbers; the acts
  stay what `quorra_key_press` hands a caller of the viewer ABI, which keeps its two questions.

## What is unverified

The XAML window itself: this machine compiles the host's C# against the real SDK references, but
neither generates its XAML nor runs it. That a press reaches `quorra_window_pointer` and the
outline is drawn where it is read are the CI `build (Windows)` job's and a person's to see.
