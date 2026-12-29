# 11123 — The bar of a page being drawn takes no room from the page

Session 3466. Status: **accepted**. Context: ADR 1811 (the bar), ADR 1825 (a page is shown as it is
built); the window drive's step 81.

In `quorra-gtk` a page the processor drew for longer than half a second never arrived. The trace said
the same six lines about twice a second for as long as the window stood: the page shown as it stands,
a resize to a shorter page area, the draw abandoned, a resize to the taller one, that draw abandoned.
A person saw the grey ground.

The bar stood under the status line in the same box. Showing it took seven pixels from the page area,
a page fitted to the window was then asked for at another size, the draw it was about was given up,
the bar had nothing to show and went, and the seven pixels came back.

**The bar lies over the foot of the status line, in an overlay that does not measure it**, so nothing
the bar does changes the page area. Holding the bar's room free at all times would do too, and costs
every page seven pixels for the few that need them. Leaving a small resize unanswered while a page is
drawn was not taken: a window a person makes seven pixels shorter is owed its page.

`quorra-qt` puts its bar inside the status bar's own row and never had the loop; `quorra` and
`quorra-confined` have no such widget.
