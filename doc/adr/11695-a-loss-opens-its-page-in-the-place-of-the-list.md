# 11695 — A loss opens its page in the place of the list

Status: accepted and built, in the Windows window by ADR 11726. Session 3559. Carries out points 1 to 3 of ADR 11054.
Code: `crates/viewer-host/src/before_and_after.rs`, `crates/viewer-host/src/archiving/steps.rs`, `crates/viewer-host/src/smaller/shown.rs`.

## Decision

**The page stands where the rows stood**, with a row that goes back, the page, a tick, and the next and the last page of the same list. The dialogue has one more kind of
row, a picture, and one that goes somewhere. A second window would have been one more to place, to size and to leave.

**It is shown as it will be.** The space bar held on it, or the pointer, shows it as it is now, on the same spot. A tick does the same for whoever cannot hold a key. The
title says which of the two is in sight, and the sentence where they differ: *at the top*, *in the middle*.

**Escape goes back to the list, on the row one came from,** and only from there out of the dialogue.

**Under the losses stand the pages that look different**, which fills while one reads. One that no loss announced says so. A loss that is a part of the file and names no
page opens the pages that differ; where none does it opens nothing.

**The archive can be saved all the while**, from the page too.

**Through the C interface** a page is `quorra_smaller_picture`, four bytes a dot; `quorra_window_smaller_hold` is the key held and let go, and
`quorra_window_smaller_back` is Escape.

## Not chosen

- *A slider between the two*: two hands on a narrow window, and nothing for the keyboard. The eye finds a change by its flicker.
- *A key alone*: nobody finds it, and not everybody can hold one.
