# 9174 — A print onto the press makes the press the page's initial blending space

Session 3122. Status: **accepted, built** (`viewer-core`'s `Printing::OntoPress`; `pdf-model`'s
`view::OutputDevice` and `ViewState::set_output_device`, `output_intent::press_on_page`'s view argument and
`content::transparency::press::page_press`'s device; `render-cpu`'s `CpuRasterizer::rasterize_press`
applying §10.5's functions on the press's planes; `viewer-host`'s `spool::spool_granted`; the five
windows that start a `PressPrint`; the confined wire's `Printing` value). `doc/todo/76` row 9's two
remaining items. Amends ADR 9142's "What is left". Context: ADRs 0262, 1180, 3769, 3909, 9142; ISO
32000-2 §8.6.5.7, §10.5, §11.3.4, §11.4.7, §14.11.5.

## The question

ADR 9142 prints a page whose group names the print's press as that press's own components, and
every other page through ADR 3909's conversion at the output. A page that states no blending space
— no `/Group`, or a `/Group` with no `/CS` — is composited in the screen's RGB and converted. Is
that what §11.4.7 says for a page bound for a press, and if not, who tells the interpretation
which device the page is for? And ADR 9142 refuses a press page that carries §10.5's transfer
functions: where do they go?

## What the standard says

- **§11.4.7**: "The page group's initial blending colour space is inherited from the native
  colour space of the actual, assumed or simulated output device", and "[t]hat initial colour
  space shall serve as the default blending colour space for each page, unless the page explicitly
  specifies an alternative default by means of its page dictionary containing a Group key that
  contains a CS key". The default is the *device's*, not the screen's: on a screen it is RGB, on
  a press it is the press.
- **§14.11.5 and ADR 3909**: the press a print spools into is the one the page's output intent
  describes, and the spool states its colourants in that profile (ADR 3910). That press is the
  print's actual output device.
- **§8.6.5.7**: where the source space is the device's, the components are the output values,
  which is ADR 9142's ending unchanged.
- **§10.5**: "Transfer functions shall always operate in the native colour space of the output
  device", and "a CMYK device shall use all four". Each component goes through its own function,
  in the clause's additive form, and "there shall not be interaction between components".

## The decision

1. **The device is a host's statement, made once a job.** Only the host knows whether a job
   spools in the press's colourants (the printer's `Accepts::press_cmyk`, a press route) or goes
   to a toolkit's RGB printer. So `Printing::OntoPress` says it, after the grant, as
   `Printing::Paper` says the sheet: it asks nothing, does nothing where no operation runs, and
   `Printing::Finish` (or the next `Printing::Start`) takes it back. It sets
   `ViewState::set_output_device` (`OutputDevice::IntentPress`), a view setting like `set_separation_simulation`, and it
   crosses the confined wire as every `Printing` value does, so the worker interprets for the same
   device.
2. **`page_press` answers the intent's press for a page that states no blending space**, under
   that setting and only where the page's intent describes a four-component profile (the only
   case a press route exists). A page whose `/CS` names a space keeps it: an RGB group is still
   composited in RGB and converted at the output, which is §11.4.7's "unless".
   `press_on_page` takes the view, so `drawn_in` asks the same question with the same answer, and
   ADR 9142's ending applies unchanged.
3. **What is redefined does not change.** §11.7.2's redefinition of `DeviceCMYK` needs an
   `ICCBased` space the page *states*; an inherited one states nothing, so a `k` stays the press's
   own components, as on a `/DeviceCMYK` page group.
4. **The screen pays nothing.** The setting is off unless a host sends the command, so the
   screen's interpretations, `raster_golden`, `launch_path` and `turn_path` are untouched. During
   a print onto the press the screen's pages are interpreted for paper as ADR 1180 already makes
   them, now for the press as well, and `Open::stale` drops what was read before.
5. **§10.5 on a press page's planes.** `rasterize_press` no longer refuses a list carrying
   transfer functions: it applies them with `pdf_render::resolve_press_transfers` — the
   §10.8.3 simulation's statement of the same clause (ADR 3769) — to the chromatic plane's cyan,
   magenta and yellow and the black plane's black, before the ink is read, with no spot planes.
   The function per pixel is §11.7.5.2's, by the same walk. The press is a CMYK device, so all
   four apply whatever device the channel was built for.

## What is left

- A page composited in RGB and converted through the intent's `B2A` takes its transfer
  functions on the screen's RGB before the conversion (ADR 3909's path); §10.5 puts them on the
  press's four components after it. Building that needs the functions applied to the converted
  spool, which `print_conversion` does not yet see.

## What it costs

A print onto the press interprets a page that states no blending space twice (ADR 0262's pair),
which a print already pays for a `/DeviceCMYK` group. Off every launch and turn path.

## Tests

`pdf-model`: `page_press` (through `press_on_page`'s `drawn_in`) answers the intent's press for a
page with no group under the setting and nothing without it, and an RGB group keeps RGB.
`render-cpu`: a `0 0 0 1 k` square under the inverting function `1 − x` on every component
prints as `(255, 255, 255, 0)` and paper beside it stays no ink. `viewer-host` end to end
(`tests/press_spool.rs`): a page with no group under the GRACoL intent spools `0 0 0 1 k` as
`(0, 0, 0, 255)` when the job is onto the press, and is converted when it is not.
