# 9142 — A page composited in its print's press is printed as its own components

Session 3118. Status: **accepted, built** for the first step (`render-cpu`'s
`CpuRasterizer::rasterize_press`, `PressRaster`, `CpuRasterError::NotInPress`; `pdf-model`'s
`output_intent::PrintPress::drawn_in`; `viewer-host`'s `printing::Drawn::Inked`,
`PrintingPage::start_onto`, `PrintingPage::crossed_onto`, `spool::Spool::add_inked_page`; `viewer-confined`'s press field on the
wire). `doc/todo/76` row 9's first remaining item. Context: ADRs 0262, 0417, 3909, 3910, 9054, 9110;
RFC 0009 sections 2.6 and 2.8; ISO 32000-2 §8.6.5.7, §11.3.4, §11.4.7, §11.7.2, §11.7.3, §14.11.5.

## The question

A print on the press's route draws the page as the screen does, in RGB, and
`pdf_colour::print_conversion` takes the drawing through the intent's `B2A`. ADR 3909 priced the
loss: a `DeviceCMYK` colour in the press's own space reaches the spool as RGB, so a pure-`K` black
comes back as whatever the table answers. What decides the space a page bound for a press is
composited in, where should the press's components enter, and what is the smallest correct step?

## What the standard says

- **§11.4.7 decides the space.** "The page group's initial blending colour space is inherited from
  the native colour space of the actual, assumed or simulated output device", unless the page's
  `/Group` has a `/CS`; "[a]ll page-level compositing shall be done in the default blending colour
  space of the page, and the entire result shall then, if the colour spaces are not equivalent, be
  converted to the native colour space of the output device".
- **§8.6.5.7 says what equivalence buys.** Where "a source colour space accurately represents the
  particular output device being used, a PDF processor should avoid converting the component colour
  values but use the source values directly as output values", which "avoids the conversion from 4
  components to 3 and back to 4, a process that loses critical colour information".
- **§11.7.2** redefines `DeviceCMYK` inside a page or isolated group with an `ICCBased` 'CMYK' space
  "to be the same as the blending colour space", and **§11.7.3** keeps a spot colour out of the
  group's conversion, converting it to its alternate where the device does not hold it.
- **§14.11.5's** "from CIE" table is the output transformation, which is the conversion §11.4.7
  asks for when the two spaces are *not* equivalent.

For a print, the output device is the press the intent describes: the spool states its colourants
in that profile (ADR 3910) and the printer converts from there.

## The decision

1. **What is composited in which space does not change.** The interpreter already composites a page
   whose group names a four-component press in that press, as the pair of rasters ADR 0262 built for
   the screen (`page_press`, `in_planes`). No new interpretation is made for a print.
2. **Where that press is the print's own, the drawn page is the output.** §11.4.7's spaces are then
   equivalent, so nothing is converted: `render-cpu` lays the pair on paper as ink instead of
   resolving it to RGB, and the spool writes those components under the press's profile.
   `PrintPress::drawn_in` says it: the press `page_press` gives the page group is the one whose
   profile `press_on_page` found. Every other page — no group, an RGB group, another press —
   keeps ADR 3909's conversion at the output, which is §11.4.7's conversion for spaces that are not
   equivalent.
3. **What the oracle needs is one more ending, not another rasteriser.**
   `CpuRasterizer::rasterize_press` composites exactly as `rasterize` does (`draw_shown`'s first half
   is now `composite_page`, which both call) and ends differently: the pair's additive values `v`
   at alpha `α` over paper of additive 1.0 leave `1 − (v + 1 − α)`, so each colourant's ink is
   `α − v`, exact in eight bits. Paper is no ink, so the medium's colour does not enter. It refuses
   by name (`CpuRasterError::NotInPress`) a list not composited in four components, one with §10.8.3
   spot planes, one carrying §10.5 transfer functions (which would go on the press's planes, not
   built here), and a window rather than a whole page.
4. **The screen pays nothing.** `rasterize` runs the same calls in the same order; `raster_golden`
   and the render gates are the proof. No setting, no field read on a screen frame.
5. **The confined windows get the same.** `drawn_in` crosses the wire beside the profile. It is the
   worker's claim, as every mark is, and `rasterize_press` still refuses a list that is not four
   components; a lying worker can choose colours, which it already can.
6. **A page that refuses goes the old way, said in no report.** The conversion at the output is
   §11.4.7's own route for those pages, so it is not a loss to report.

## What is left, and its construction

- **A page that states no blending space** inherits the device's: on a print to a press, the press.
  That needs the press as an interpretation input (a host's statement of the device the page is for,
  a view setting like `set_separation_simulation`), carried to the confined worker, so that
  `page_press` answers the print's press for a page with no `/CS`. Then step 2 applies unchanged.
- **§10.5's transfer functions on a press page** go on the planes before the ink is read, as
  `resolve_press_transfers` does for §10.8.3's simulation.

## What it costs

A `press_on_page` call now samples the page group's press once to compare it (cached in
`pdf_colour`'s table, which the page's own interpretation then reuses). Off every launch path.

## Tests

`render-cpu`: a `DeviceCMYK` pure-black fill in a page composited in a press comes out as
`(0, 0, 0, 255)`, a half-opaque cyan as `α − v`, and a list in three components is refused.
`pdf-model`: `drawn_in` is true for a `/DeviceCMYK` page group under a four-component intent and
false with no group or an RGB one. `viewer-host`: an inked page reaches the spool with its bytes
unchanged, and end to end (`tests/press_spool.rs`) a `/DeviceCMYK`-group page under the GRACoL intent
prints `0 0 0 1 k` as `(0, 0, 0, 255)` and `1 0 0 0 k` as `(255, 0, 0, 0)`.
