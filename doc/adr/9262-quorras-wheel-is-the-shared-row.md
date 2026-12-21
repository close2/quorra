# 9262 — quorra's wheel is the shared row

Session 3133. Status: **accepted, built** (`viewer-ui`'s `bin/quorra/sidebar.rs`: `wheel_travel`,
`App::wheel`; `bin/quorra/app.rs`: the zoom carry removed). Context: ADRs 2274, 2856, 1118; review
2394, U07.

## The question

`quorra` scrolled sixteen device pixels a wheel line, passed a touchpad's physical pixels through
unscaled, and under Control counted whole steps through `viewer_host::ZoomWheel`'s carry. The GTK and
Qt windows spend `viewer_host::SCROLL_NOTCH` logical pixels a notch, a touchpad's logical pixels as
they come, and zoom by `ZoomTravel` — a step a click and a proportion of one between (ADR 2274). Which
row does `quorra` keep?

## The decision

- **The shared one.** `wheel_travel` turns winit's `LineDelta` into `WheelTravel::Notches` (winit's
  line is its notch) and its `PixelDelta` into `WheelTravel::Pixels` divided by the window's scale,
  since winit reports a touchpad in physical pixels and the row counts logical ones. The distance is
  `WheelTravel::distance`, spent in logical pixels on the About card and the panel and multiplied by
  the scale for the page's `Command::Scroll`, which takes device pixels.
- **Control zooms by `ZoomTravel::of(travel).commands`**, so a high-resolution wheel's eighth
  magnifies by an eighth of a step at once instead of being held for the click; the carry and its
  four tests go, replaced by three of the shared distance and proportion.
- `viewer_host::ZoomWheel` stays: `quorra-confined` still uses its own wheel, which review 2394's U08
  names and another branch is changing.

## Cost

A notch now moves `quorra` three times as far at scale 1, as far as the other two windows. Nothing
about the standard: a wheel is not a clause.
