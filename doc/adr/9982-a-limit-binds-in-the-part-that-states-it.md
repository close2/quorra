# 9982 — A limit binds in the part that states it

Status: accepted, 2026-12-24; built in `preserve.rs` (`limits_bind`, `producer_open_depth`) and `drawn.rs`
(`page_size`). Context: ADRs 1123, 9946; finding 3276-C07. Tests: `tests/archive/marks_kept_as_shown.rs`
(`a_limit_part_two_states_sends_no_marks_away_at_part_four`), `drawn.rs`.

## The question

ISO 19005-2 section 6.1.13 holds a file to 28 nested graphics states and a page to 14 400 units a side.
ISO 19005-4 states neither. The converter held part 4 to both: a page nesting 28 states sent an annotation's
marks to an appended page or into a picture, where at part 4 they fit its own content; and an attachment drawn
as an image of extreme proportions was refused.

## Decision

**A limit is asked of the target, through the table that states which part a requirement binds**, and not of
the converter. At part 4 the pair of operators round a page's content is counted for balance alone, and the
page drawn for an image takes the size the image asks for.

The other limits of section 6.1.13 the converter writes against (names, strings, integers, reals, colourants,
indirect objects) were read for the same fault: each is reached through a row that binds part 2 only.
