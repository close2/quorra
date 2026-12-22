# 3198 — The rasterisers, the paint they share and the colour behind it are audited

2026-12-22, worked in the worktree `pdf-viewer-audit3198`, at `d836292e2`. This is a read-only audit of
the software rasteriser, the shared display list and geometry, the device rasteriser outside its scene
encoder, and the colour conversions review 3170 left.

Review: `doc/reviews/3198-the-rasterisers-paint-and-colour-since-december-audit.md`. Findings:
`doc/reviews/3198-the-rasterisers-paint-and-colour-since-december-audit/findings.json` (`3198-R01` to
`R15`: 1 high, 8 medium, 6 low). The ones to take first:

- a tapered Coons or tensor patch is drawn as two flat triangles, and its colour is wrong by up to
  0.38 of the range, on every backend;
- dots thinner than a pixel under a translucent paint are up to 1/w² times too dark in software;
- a translucent fill that holds a zero-height rectangle over its own area shows the crossing twice, on
  both rasterisers;
- a hairline fill with a mesh, a cone or a background disappears in software and not on the device;
- a window that cuts a mark's right side can draw the pixels it keeps differently from the page.

What holds: the exact set, clips, soft masks, groups, the press, strips, caps, joins and dashes, the
order of the device's finish passes, and the scenes and resources kept between frames.

Four numbers were computed in Python and not by the program: the patch's error, the sign of a small
area far from the origin, the smaller stretch of a long matrix, and the page extents at 14
resolutions. No finding was reproduced by running the renderers.

The review lists what was not read. No question was filed and no ledger row moved.

**Gates.** None ran. The brief makes this round read-only with no `cargo` command of any kind, and
it changed no code. No gate ran (0 of 0).
