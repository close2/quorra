# 2935 — XFA's borders, fills and figures drawn

2026-12-15, `pdf-viewer-lane7`, branch `round-2935` on `main` `eb71c6262`. ADR 7685; ADRs 7686 to 7692 and
Q2436 are unused.

- **Template** (`xfa_form::template::drawing`, new): `Border` (edges and corners in drawing order, fewer
  than four reusing the last, `hand`, `break`, its own `margin`, `presence`, `fill`; pages 38, 629–631),
  `Edge` and `Corner` (thickness, nine strokes, colour, presence, cap, join, radius, inversion; pages
  663–665, 687–689), `Fill` with `solid`, `linear`, `radial`, `pattern`, `stipple` (pages 734–735,
  770–771, 806–807, 820, 836, 839), `Figure` — `line`, `rectangle`, `arc` (pages 37, 604–605, 768–769,
  824) as `Figure::EllipticArc`. `BoxModel::border`, `Draw::figure`. Unlisted values noted (`Noted::AttributeUnusable`).
- **Layout**: `Node::border`, `Node::figure`, and `Node::cut`, set where pagination clipped a piece
  above or below (page 629's `break` needs it).
- **Conversion** (`pdf_model::xfa::generated::drawing`, new): a node's border fill, edges and corners
  under its text, edges trimmed by corner radii, `hand` outside/inside/centred, `break="open"` open at a
  cut; fills as solid colour, axial and radial shadings, clipped hatch strokes, a stipple's blend; a
  line by slope and hand with the edge's cap; an arc counterclockwise by Bézier quarters, its fill
  closed by its chord. `Unconverted::List` carries a clip refusal.
- **Pages in conflict, read**: page 39's white default fill against page 734's none (734 taken); page
  38's inward thickness against `hand`'s `even` default (`hand` taken); `close`/`closed` (both read).
- **Choices** (ADR 7685, the module comment): dash lengths, the 3-D shades, a pattern's interval, a
  stipple as its blend, a radial's extent, a circular arc's radius sentence read as a diameter, an
  arc's fill by its chord, an edgeless rectangle's default edge, type elements' colours black.
- **Captions**: `placement` and `reserve` were already placed; `inline` stays declined by name.
- **Bounded**: a pattern draws at most 4 096 strokes a direction, its interval widened past that.
- **Tests**: six in `template/drawing/tests.rs`, twelve in `generated/drawing/tests.rs`, one end to
  end in `generated/tests.rs`, one cut in `layout/tests/paginated.rs` (Example 8.19's subform D). Each
  names its page or the choice it checks. Ledger: Annex K's rows `implemented` before and after.
- **Docs**: ADR 7685; `doc/todo/78` §4b. **Left**: each `ui` and its widget's border, an `inline`
  caption, images, barcodes.
- **Trap**: a new item named like a standard type is a prefix the names gate then resolves in this
  tree — a variant `Figure::Arc` turned `crates/pdf-model/examples/image_prefix_census.rs`'s doc
  comment `Arc::clone` into an undeclared path (first gate run, conf 100); renamed `EllipticArc`.

**Gates.** `final.sh` (`-p` xfa-form, pdf-model and their 31 reverse dependencies; fuzz, public types changed;
pdf-model's walks under `--profile gates`), second run on the final source, stamps equal at start and end: fmt 0,
clippy 0, bins 0, Windows lint 0, nextest 0 (9493 run, 9493 passed; audit-diff: 0 failed, 0 expected), doc 0,
conf 100 (this paragraph's placeholder alone), fuzz 0, corpus 0, raster_golden 0, drawn_while_read 0. This
paragraph written, conf rerun on the final source: conf 0.
