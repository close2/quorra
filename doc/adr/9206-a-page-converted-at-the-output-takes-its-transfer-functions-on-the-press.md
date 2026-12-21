# 9206 — A page converted at the output takes its transfer functions on the press

Session 3126. Status: **accepted, built** (`pdf-render`'s `resolve_converted_transfers`;
`render-cpu`'s `CpuRasterizer::rasterize_for_conversion` and `transfer_converted`; `viewer-host`'s
sheet draw, `PrintedSheet::converted`, `SpoolingJob::add_sheet`, and `PressPrint::rendering`, which
the two confined windows hand to `PrintingPage::crossed_onto`). `doc/todo/76` row 9's last item.
Amends ADR 9174's "What is left". Context: ADRs 1279, 3769, 3770, 3806, 3909, 9142, 9174; ISO
32000-2 §10.5, §11.7.5.2, §14.11.5.

## The question

ADR 3909 prints every page the press's ending (ADR 9142) refuses by drawing it as the screen does
and converting the raster through the intent's `B2A`. The screen's draw applies §10.5's functions
to its RGB, the first three of them. On such a print the device is the press, so the functions were
applied before the conversion, in the wrong device and to the wrong components.

## What the standard says

§10.5 gives the order and the device:

> In the sequence of steps for processing colours, the PDF processor shall apply the transfer
> function after performing any needed conversions between colour spaces.

> Transfer functions shall always operate in the native colour space of the output device,
> regardless of the colour space in which colours were originally specified.

It also gives the components: "a CMYK device shall use all four", each subtractive colourant
"converted to additive form by subtracting it from 1.0 before it is passed to the transfer
function". Then: "The output of the function shall always be in additive form". §11.7.5.3's NOTE
puts the functions after all compositing. The conversion at the output is the last colour step
before the device, so the functions come after it. That is the reading, and nothing is left to
choose.

## Decision

1. **The draw leaves the screen's functions off.** `rasterize_for_conversion` is `rasterize` with
   the screen channel's `resolve_transfers` skipped (a private `ScreenTransfers` value, because the
   window and the screen draw keep it). A page drawn as §10.8.3's simulated press keeps that
   device's functions on its planes, unchanged.
2. **The functions go on the converted ink.** `resolve_converted_transfers` takes the converted
   page, CMYK on paper and so opaque. It chooses each pixel's function by the same §11.7.5.2 walk
   `resolve_transfers` uses, and maps each of the four colourants as `255 − table[255 − c]`.
   That is the complement in, the additive answer, and the complement out. A run whose marks
   overprint a component from the backdrop leaves that component to the page's default
   (`OpaqueFor`, ADR 3806). On the screen that run is opaque for nothing (ADR 1279). On the press
   the components are separate, as they are on the planes.
3. **The conversion moves to the sheet's thread only for a page carrying functions.** The sheet's
   thread already draws off the toolkit's thread (ADR 4127), and only there are the display list and
   the coverage at hand. A page whose list carries a screen channel is converted there under the
   job's `Rendering`, mapped, and handed over as `Drawn::Converted`. The spool writes it under the
   press's profile and names the press once, as it does a page it converted itself. Every other
   page is still converted by the spool. That is the same conversion, so the ink is the same.
4. **A press with no `B2A` is no conversion.** The page is drawn as the screen draws it, with its
   functions on RGB, and the spool sends it in RGB and says why (ADR 3909). The device is then
   RGB, so the first three functions are the right ones.

## The DeviceGray special case

`Transfer::grey_alone` (ADR 3770) gives a `DeviceGray` mark the press's black function and none on
cyan, magenta and yellow. The map reaches the converted ink unchanged, so those three take the
default and black takes the gray function. Through a `B2A` a grey is not §10.4.2.3's black alone.
The clause's "normal conversion" is not the one made, and the map's statement holds anyway.

## What it costs

On a page carrying functions only: one coverage pass per run, which the screen's draw already
pays, and the conversion moved from the spool's thread to the sheet's. A page with no functions
pays nothing. It is off every launch and turn path, and the screen is unchanged (`raster_golden`).

## Tests

`render-cpu` `a_converted_page_takes_its_transfer_functions_on_the_presss_four`: under `1 − x`,
the draw for conversion keeps red `(255, 0, 0)` while `rasterize` maps it to cyan. A converted
`(255, 128, 0, 64)` becomes `(0, 127, 255, 191)` under the mark and is kept on paper.
`viewer-host` `tests/press_spool.rs`
`a_converted_page_takes_its_transfer_functions_after_the_conversion`: an RGB-group page under
`/TR` `1 − x` spools the complement of the red page's GRACoL conversion. That is not the conversion
of cyan. The test fails with the route disabled. Sent to a printer without CMYK, it is cyan in RGB.
