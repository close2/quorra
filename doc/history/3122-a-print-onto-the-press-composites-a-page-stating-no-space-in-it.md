# 3122 — A print onto the press composites a page stating no space in it

2026-12-21, `pdf-viewer-lane3`, branch `round-3122` stacked on `round-3118` (`d7e7a6bc5`, on
`round-3114`, `round-3111` and `round-3107`). ADRs 9174 and 9175 (9176 to 9181 unused); no
question. Lane 3, `doc/todo/76` row 9's two remaining items and audit 2473-W05.

- **A page that states no blending space, ADR first** (ADR 9174, accepted, built). §11.4.7: "The
  page group's initial blending colour space is inherited from the native colour space of the
  actual, assumed or simulated output device". Only a host knows the device, so a window starting
  the press's job sends `viewer_core::Printing::OntoPress` (asks nothing, like `Printing::Paper`;
  `Finish` takes it back), which crosses the confined wire (greeting `PDFVCF28`) and sets
  `pdf_model::view::ViewState::set_output_device(OutputDevice::IntentPress)`. `page_press` then
  answers the intent's press for a page with no group or a group with no `/CS`, and
  `press_on_page` takes the view so `drawn_in` agrees; ADR 9142's ending applies unchanged. An RGB
  group keeps RGB (the clause's "unless"). All five windows that start a `PressPrint` send it, and
  `spool::spool_granted` does where the printer takes CMYK. The screen pays nothing: the setting is
  off unless a host sends it.
- **§10.5 on a press page's planes**: `rasterize_press` no longer refuses transfer functions; it
  applies `pdf_render::resolve_press_transfers` to the cyan, magenta, yellow and black planes
  before the ink is read, the press being a CMYK device that "shall use all four".
- **2473-W05** (ADR 9175): `quorra-confined` answers a dropped file. It holds one document, so the
  drop is refused by name (`arguments::dropped`) after ADR 4149's rule, rather than replacing what
  is open on a gesture that asked no question. The queue entry is marked fixed.
- **Left in row 9**: §10.5 on a page converted at the output, whose functions belong on the
  press's four components after the `B2A`, not on the screen's RGB before it.
- **Tests**: `pdf-model`'s `a_page_stating_no_blending_space_is_drawn_in_the_press_it_prints_on`;
  `render-cpu`'s `transfer_functions_go_on_the_presss_planes` (`1 − x` makes `0 0 0 1 k` into
  `(255, 255, 255, 0)`); end to end, a no-group `0 0 0 1 k` page spools `(0, 0, 0, 255)` onto the
  press and RGB without it; the wire round trip; the confined window's drop sentence.
- **Docs**: row 9, `state-of-play`'s print paragraph, `ui-boundary`'s greeting, ledger §11.4.7,
  §10.5 and §14.11.5 (all stay `implemented`, gaining code and tests). **Teaching**: re-read whole
  the page walk's stages 2, 3, 5, 7 and its whole walk, the form walk's 2, 3, 5 and whole walk,
  the glyph walk's 3 and whole walk, the signature walk's 3, 4, 5, the text walk's 4, 5 and whole
  walk; page stage 5 gained the transfer functions, the rest stand; all stamped.
- Not brought to `main`: the stack under it has not landed.

**Gates.** `final.sh` on the final source over the 35 reverse dependencies of the eight edited crates: fmt 0, clippy
0, bins 0, Windows lint 0, nextest 0 (10 228 of 10 228; audit-diff failed 0, expected 0), rustdoc 0, conformance 0
without `records`, fuzz 0, and under `--profile gates` corpus 0, raster_golden 0 and drawn_while_read 0 (the screen
unchanged); the two stamps are equal. Then `records` alone, on this paragraph: exit 0.
