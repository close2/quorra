# 9688 — A draw of the transfer channel answers for every run it can tell apart

Session 3207. Status: **accepted**, built in `pdf-render` (`transfer_channel::choice`). Replaces the walk of one draw per
run that ADR 0570 and ADR 1125 were built on; what a pixel takes is unchanged.
Clause: ISO 32000-2 §11.7.5.2.

§11.7.5.2 gives a point the function of "the topmost elementary object in the entire page stack that has a nonzero
object shape value". What an object covers is known by drawing it, and the shapes were drawn a run at a time, a run
being a stretch of marks under one function. Every draw is a whole target — a surface on the processor, a frame and a
read-back on the device — and the page decides how many runs there are. Two functions alternating over ten thousand
small marks were ten thousand surfaces, and the early stop needs every pixel covered, which no page with a margin gives.

**Now a draw carries as many runs as can be told apart in it.** The target is cut into squares. From the top run down,
each run claims the squares its shapes' bounds reach, if none is claimed; the claimants are drawn together, and a
covered pixel belongs to its square's owner. A pixel keeps the highest number it is given, so the order of the draws does
not matter, and a run that is under the lowest number in all its squares is dropped undrawn. At the fourth draw and at
each doubling after it, all that waits is drawn at once and the pixels it does not touch are closed.

**Declined.** *Writing the run's number as a colour in one pass*: "nonzero" includes a pixel an edge touches at one level
of 255 (ADR 1125), and a blended edge holds no number. *A draw per run over its own bounds*: on the device that is still
a frame and a read-back for each. *Sharing the clip and soft-mask tables behind an `Arc`*: they are copied once a draw,
and the draws no longer follow the runs.

**What a page can still ask for.** One draw for each run of a stack that shows past those above it — marks that overlap
in their squares and are each visible. An empty draw stays cancellable on the processor.

**Cost on an ordinary page.** One to three runs take the draws they took, or fewer; a page of four or more overlapping
runs takes one more.

Tests: `pdf-render::transfer_channel::choice` — five hundred marks and two thousand take the same number of draws, a
stack of two thousand identical marks takes at most eight, and three hundred random squares each pixel of which is read
off the squares themselves.
