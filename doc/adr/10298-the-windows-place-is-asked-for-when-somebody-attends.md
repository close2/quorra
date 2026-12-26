# 10298 — The window's place is asked for when somebody attends

Session 3343. Status: **accepted, built**. Finding 3303-P19. Narrows ADR 0228. Context: ADRs 8568, 1565.
Code: `crates/viewer-ui/src/bin/quorra/access.rs` (`App::attend`, `App::place_window`).

A node's bounds are in the window's pixels and AT-SPI reports them in the screen's, so the bridge is told where the window is. That
is two synchronous round trips to the display server, 1.8 to 3.2 ms by ADR 0228. They were made after the first
present, at every resize and at every step of a drag of the window, whenever the bridge existed. It always exists after the first
present, and on almost every machine nobody reads from it.

## The decision

The place is asked for only once an assistive technology has attended. When `App::attend` first finds one there, it asks at once, because
no move before then was told. After that a move and a resize ask, as before. `Bridge::attended` never turns false again, so
nobody who comes back is missed.

| with nobody attending | round trips before | after |
|---|---|---|
| the frame that brings the bridge up | 2 | 0 |
| each resize, each step of a move | 2 | 0 |

Counted from the code, one call of `outer_position` and one of `inner_position` each. Under Wayland the calls answer an error
at no cost, before and after.

**What it costs**: one more remembered value in the window. The flag stands in `App` because the question is *whether this window has
answered the arrival*, which the bridge cannot say.

`the_window_s_place_is_wanted_only_once_somebody_attends` holds the condition. It does not count the trips on a display.
