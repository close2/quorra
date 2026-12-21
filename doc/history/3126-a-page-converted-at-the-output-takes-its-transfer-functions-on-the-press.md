# 3126 — A page converted at the output takes its transfer functions on the press

2026-12-21, `pdf-viewer-lane3`, branch `round-3126` stacked on `round-3122` (`50063f938`). ADR 9206
(9207 to 9213 unused); no question. Lane 3, `doc/todo/76` row 9's last item, then bottom-up.

- **§10.5 after the conversion** (ADR 9206, built). §10.5: "the PDF processor shall apply the
  transfer function after performing any needed conversions between colour spaces", and "a CMYK
  device shall use all four". A page the press's ending refuses was drawn as the screen draws it,
  its functions on RGB, then converted through the intent's `B2A`. A page whose list carries
  screen-channel functions now takes `render_cpu::CpuRasterizer::rasterize_for_conversion` on the
  print's sheet thread. That is the screen's draw with the three functions left off. The page is
  converted there under the job's `Rendering`, and `transfer_converted` maps the ink:
  `pdf_render::resolve_converted_transfers`, §11.7.5.2's per-pixel choice, all four colourants
  through `255 − table[255 − c]`, overprint per component (ADR 3806). `Drawn::Converted` and
  `PrintedSheet::converted` carry it, and the spool writes it under the press's profile and names
  the press once. `PressPrint::rendering` is what the two confined windows hand
  `PrintingPage::crossed_onto`. A page without functions is converted by the spool as before. A
  press with no `B2A` keeps the RGB route, where RGB is the device. ADR 9174's "What is left" is empty.
- **Tests**: `render-cpu`'s `a_converted_page_takes_its_transfer_functions_on_the_presss_four`
  (under `1 − x`, red is unmapped for the conversion, and `(255, 128, 0, 64)` becomes
  `(0, 127, 255, 191)` under the mark and stays itself on paper). End to end,
  `press_spool.rs`'s `a_converted_page_takes_its_transfer_functions_after_the_conversion`: an
  RGB-group page under `/TR` `1 − x` spools the complement of the plain page's GRACoL conversion
  (cyan in RGB without CMYK); it fails with the route disabled (trap 13).
- **Bottom-up**: 00–39 as 3042 recorded them; 40 (priced, left, ADR 8541); 42–47 (the perf lane's
  measurements); 48 step 4 (a whole-standard extraction sweep, then a reading of every divergence:
  not buildable whole in what was left). **Taken: 52** (`zlib-rs` fixed in the pinned 0.6.9),
  **and left.** All ten `zlib-rs` declinations were removed under Miri, and
  `a_chain_reports_the_damage_the_whole_decode_does` alone ran over twelve minutes. CI's
  `miri (pdf-syntax)` job has 30 minutes over a ~17½-minute healthy run (ADR 6061). Each test owes
  ADR 0463's size argument first. The removal was reverted, and 52 and its README row now say so.
- **Docs**: row 9 and the file's status, `state-of-play`'s print paragraph, ledger §10.5
  (`implemented`, unchanged, gaining the converted press's sentence, code and two tests). **Teaching**:
  re-read whole the page walk's stages 4 and 5 and its whole walk, and the glyph walk's whole walk.
  Stage 5 gained the converted print's sentence and the rest stand. All are stamped.

**Gates.** `final.sh` on the final source (not at `main`; the stack under it has not landed), over the 42 reverse
dependencies of the five edited crates: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (12 913 of 12 913; audit-diff
failed 0, expected 0), rustdoc 0, conformance 0 without `records`, fuzz 0, and under `--profile gates` corpus 0,
raster_golden 0 and drawn_while_read 0 (the screen unchanged). The two stamps are equal. Then `records` alone, on this paragraph: exit 0.
