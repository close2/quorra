# 8773 — A pattern or shading name nothing defines paints the nothing this reader painted

Status: accepted. Session 3072. Amends ADR 2500's table of refused categories for its last two
rows, as ADR 8733 did for the first. Built in `crates/pdf-archive-convert/src/reader_resources.rs`
(`empty_resource`, `empty_pattern`, `empty_shading`, `Empties::pattern`, `Empties::shading`,
`supply`); the flag ADR 8733 named `colour_spaces_as_drawn` is `defined_as_drawn` in
`reader_resources.rs` and `prepare.rs`, and covers the three categories. Test:
`tests/archive/reader_resources.rs`'s
`a_pattern_or_a_shading_nothing_defines_paints_the_nothing_the_reader_painted`.

## Context

ISO 19005-2 and ISO 19005-4 section 6.2.2 ask every name a content stream uses to be defined in
its resources. ADR 2500 refused a pattern and a shading by name, on the reading that the standard
has no empty value of either. What this reader draws for each:

- **A `scn` or `SCN` naming nothing in a `Pattern` space.** `pdf-model`'s `Interpreter::pattern`
  notes the miss and returns no pattern, so `set_colour` leaves no pattern in force and the paint is
  ISO 32000-2 §8.6.8's initial value for that space, "a pattern object that causes nothing to be
  painted". Every fill, stroke and glyph in that space marks nothing. The archive survey looks the
  name up only where its own record of the space says `Pattern`, so no other space reaches this.
- **An `sh` naming nothing.** `paint_shading` notes the miss and paints nothing (§8.7.4.2's `sh`
  paints the shading over the clip; there is none to paint).

So the standard does name an object of the first kind, and the second needs none: a shading whose
geometry covers no point.

## Decision

- **A pattern name is defined as a tiling pattern whose cell marks nothing**: §8.7.3.1 Table 74's
  required entries, a one-unit `/BBox` and steps of one, empty `/Resources` and an empty content
  stream, `/PaintType 1`. Not a box of no area, which this reader paints as one pixel (§10.7.4),
  and not a zero step, which it refuses (ADR 3451).
- **A shading name is defined as a type 4 mesh with no vertex** (§8.7.4.5.5): no triangle, no
  point painted, whatever the clip. Its space is a `CalGray`, not `DeviceGray`: ISO 19005-2
  section 6.2.4.3 would otherwise owe an output intent to a document that paints no device colour,
  and no colour of this space is ever painted. A `/BBox` of no area was not chosen, for the
  pattern's reason.
- **Both cost `content-as-drawn`**, as ADR 8733's colour space does: the producer stated no
  pattern and no shading, and nothing painted is this reader's reading of a name that reaches no
  entry, which §8.7.3.2 and §8.7.4.2 do not state. One object each per document, written on first
  use, as the empty form is.
- No `/DefaultGray`-style refusal: neither paints a colour, so no default space can change what
  it paints.

## Proof

- On both targets, a page painting a dark square under a fill and a stroke in a `Pattern` space
  naming `/Nope`, and one under `/Nope sh`, convert authorised and conform to `pdf_archive`; the
  dark pixels of source and output are equal; unauthorised, each is `Unauthorised` at
  `content-as-drawn`.
- The test fails with each branch planted out: the `Pattern` definition, the `Shading`
  definition, and the flag for those two categories.
