# 9872 — An annotation the window draws at rest stays, whatever its flags say of paper

Status: accepted, 2026-12-23. Context: ADRs 1942, 8677, 9848, 9849; `doc/questions/A2551`, `A2683`. Code:
`in_place.rs` (`hidden_on_hover`), `config.rs` (`AnnotationFlagAnswers::for_flags`, `flag_shape`),
`in_place/linked_popups.rs`, `prepare/appended_pages.rs` (`stated_requirements`), `lib.rs` (`unstated`). Tests:
`tests/archive/annotation_flags.rs`, `linked_popups.rs`.

## The question

ISO 19005 section 6.3.2 fixes the values of an annotation's flags and asks nothing of its marks. Three
shapes of `/F` were read as something other than what the screen shows:

- `/F 256`, ToggleNoView alone, is drawn at rest and hidden under the pointer. The shape for that asked for
  Print as well, so `at-least-a-scan` removed the annotation and `as-shown` refused the document;
- `/F 288` and `/F 258`, NoView or Hidden with ToggleNoView, are not drawn at rest, and refused under
  `as-shown` instead of going;
- a value that is no integer refused, though the window reads it as no flags and draws the annotation.

And `state-every-loss` removed an annotation whose only fault was a clear Print, because a shape could not
stand beside a `try` list.

## Decision

- `hidden-on-hover` is ToggleNoView with NoView, Hidden and Invisible clear, whatever Print says.
- NoView or Hidden is hidden at rest, whatever ToggleNoView says.
  A Hidden member of a linked popup pair is hidden for good, ToggleNoView or not, and the pair leaves
  together (`in_place/linked_popups.rs`).
- A value that is no integer is no flags, and the row for a missing `/F` answers it.
- **Shapes may stand beside a site's own row that states its loss.** The appended page then lists what that
  row removed and nothing a shape kept, and there is no page where nothing was removed.
  `state-every-loss` names the three shapes that keep.

A negative number and Invisible on a subtype no reader has a handler for stay outside every shape.
