# 11273 — The turn is part of the stated view of the C interface

Status: accepted, 2026-12-29. Session 3490. Completes ADR [11248](11248-a-turned-view-is-the-viewers-and-never-the-files.md) for `quorra_view` and `quorra_set_view`.
Code: `quorra_viewing.turned` (`abi/layouts.rs`), `abi/queries.rs`. Tests: `a_view_that_is_no_number_is_refused_and_changes_nothing`, `open_a_page.c`'s round trip.

## Context

`quorra_viewing` is what a caller keeps to come back to a view: page, size, scroll. A person can now turn the view, and a view kept and restored lost the turn.

## Decision

1. **`turned` is a field of the view**, in degrees clockwise: 0, 90, 180 or 270. Any other number is refused and the view stays as it is; nothing is rounded to a quarter.
2. **Degrees, not a count of quarters**, since that is how §7.7.3.3 states `/Rotate` and how a caller's own drawing takes an angle.
3. **The ABI's revision is 3.** The structure is longer, and a caller built against 2 is told so by `quorra_abi_check` before it passes a shorter one.

The three commands, the fields on a turned page (ADR [11251](11251-words-that-lie-turned-are-drawn-by-the-page.md)), the marks and the menu needed nothing in the Windows window: each comes from the library in the pixels of the page as it is shown.
