# 8720 — An assistive technology's click past the viewport is carried out

Session 3065. Status: **accepted**. Context: ADR 8567 ("Not traced here … whether a click outside the
viewport is carried out"), review 2481's A03.

Traced. A client's `DoAction` on an element names it, not a place a person can see, so §12.5.1's
activation is owed whatever the scroll. `Bridge::means` gives the middle of the annotation's place in
viewport device pixels, which can lie outside the viewport; every window sends it unchanged as a press and
a release (`Command::Pointer`). `Viewer::pointer` maps the point by `page_point`, whose
`Open::placed_at` tests the whole raster of each page on screen at the current magnification
(`OnScreen::raster`), not its visible part, so a point below the viewport still falls on its own page and
reaches `interact::link_at` in default user space. A page with nothing on screen has no element in the
tree, so no click can name one.

No change was needed; the trace is pinned so that clipping a pointer to the viewport would fail.

Test: `viewer-core` `headless`'s `an_assistive_technologys_click_below_the_viewport_follows_the_link`
(a tagged `Link` at the foot of a 600 by 600 page under a 600 by 200 viewport at magnification 1, clicked
at its annotation place below the viewport, turns to the page its `/Dest` names).
