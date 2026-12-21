# 3118 — A page composited in its press prints as its own ink, and `ipps://`

2026-12-21, `pdf-viewer-lane3`, branch `round-3118` stacked on `round-3114` (`bc5c7383c`, on
`round-3111` `d8430e665`, on `round-3107` `9fb55d040`). ADRs 9142 and 9143 (9144 to 9149 unused); no
question. Lane 3, `doc/todo/76` row 9's two remaining items.

- **The press's space, ADR first** (ADR 9142, accepted, first step built). §11.4.7 converts a page
  group's result only "if the colour spaces are not equivalent"; §8.6.5.7 asks a processor to use
  source values directly where they are the device's. The interpreter already composites a page
  whose group names a four-component press in that press (ADR 0262's pair), so nothing new is
  interpreted: `PrintPress::drawn_in` says the page group's press is the print's own,
  `CpuRasterizer::rasterize_press` composites as `rasterize` does (both through `composite_page`)
  and reads the pair as ink on paper (`α − v`, exact in eight bits), and `Spool::add_inked_page`
  writes it under the profile. It refuses by name (`CpuRasterError::NotInPress`) a list not in four
  components or carrying spot planes or transfer functions, and those pages keep ADR 3909's
  conversion. `drawn_in` crosses the confined wire, so all four printing windows draw it so.
  The screen pays nothing: `rasterize` runs the same calls in the same order.
- **Left in row 9**: a page stating no blending space, whose initial space on a print is the press's
  (the press as an interpretation input), and §10.5's functions on a press page's planes.
- **`ipps://`** (ADR 9143): `Printer::at` admits it after `submit::check_url`, refusing by the check's
  name (`SubmissionError::Unchecked`); `send` speaks `submit::tls_config` (`rustls` over `ring`, now
  shared with the submit-form agent) with this machine's roots, at RFC 7472's `https://host:631`.
- **Tests**: `render-cpu`'s ink and refusal; `pdf-model`'s `drawn_in` for `/DeviceCMYK`, no group
  and an RGB group; the spool's inked page; end to end, `0 0 0 1 k` on a `/DeviceCMYK`-group page
  spools as `(0, 0, 0, 255)`; three `ipps` tests on a loopback TLS endpoint under a test-only
  authority (`crates/viewer-host/tests/fixtures/ipps`), never a printer.
- **Docs**: row 9 and its header, `state-of-play`'s print paragraph, ledger §14.11.5 and §8.6.5.7
  (both stay `implemented`, each gaining code and tests). **Teaching**: re-read whole the page walk's
  stages 2, 3, 5, 7 and its whole walk, the form walk's stage 5, the glyph walk's stage 3 and its
  whole walk; stage 5 gained `rasterize_press` and `press.rs`, the rest stand; all stamped.
- Not brought to `main`: the stack under it has not landed.

**Gates.** `final.sh` on the final source over the 35 crates that depend on `render-cpu`,
`pdf-model`, `viewer-host`, `viewer-confined`, `viewer-gtk` or `viewer-ui`: fmt 0, clippy 0, bins 0,
Windows lint 0, nextest 0 (10 224 of 10 224; audit-diff failed 0, expected 0), rustdoc 0,
conformance 0 without `records`, fuzz 0 (public types changed), and under `--profile gates` corpus
0, raster_golden 0 and drawn_while_read 0 (the screen's pixels unchanged); the two stamps are equal.
Then `records` alone, on this paragraph: exit 0.
