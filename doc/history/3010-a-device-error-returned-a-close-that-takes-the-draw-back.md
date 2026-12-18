# 3010 — A device's error returned, a close that takes the draw back, and a refused thread said

2026-12-17, `pdf-viewer-lane5`, branch `round-3010` on `main` `c2592056d`. ADRs 8285 to 8288 (8289 to 8292 unused); no Q.
Lane 5, the second audit lane: Q095's open half (2479-K07, K08, K09, K12). Each was re-read on `main` and held.

- **2479-K07** (ADR 8286): `render-gpu` refuses a target past `max_texture_dimension_2d`, and a staging buffer past
  `max_buffer_size`, as `GpuRasterError::PastTheDevice` before the device is asked; every render and readback runs in
  validation, out-of-memory and internal error scopes (`captured`), whose catch is `GpuRasterError::Device`; an
  uncaptured-error handler records rather than panics, and `rasterize` returns what it heard. Nothing waits on the device
  at bring-up. `a_target_past_the_adapter_s_side_is_refused_by_name`,
  `a_validation_error_inside_the_scopes_is_returned_as_the_device_s_words`.
- **2479-K08** (ADR 8287): `Link`'s drop sets `closing`, raises the drawing frame's and the idle draw's interrupts, then
  drops the sender and joins; `thread::leave` raises a flag left after the close; the loop begins no job once closing.
  `a_close_during_a_processor_frame_returns_without_waiting_for_it`: 104 ms, where with the raise off it still waited at
  120 s.
- **2479-K09** (ADR 8288): `spawn` returns the refusal as a sentence; `Window::thread_refused` hands it out once and
  quorra's `put_up` says it and answers `Rendered::Failed`. `a_refused_render_thread_is_said`, through `spawn_with`.
- **2479-K12** (ADR 8285), measured, not changed: a window-sized pair costs 81–84 µs on the RX 580 and 198–265 µs on
  llvmpipe (1280×1600 and 3840×2160; worst 123 µs, 1.9 ms), about 0.03 % of a processor frame at four looks a second.
  `Pair`'s documentation states the exception and the figure.
- **viewer-device's frame path changed** (a close and a refused spawn; a frame drawn is unchanged): its clerk runs
  `turn_path`.
- **Teaching**: the page walk's Stage 7 and the whole walk of the page and glyph walks rest on the edited files; re-read
  whole, true as written, stamped.
- **Ledger**: no row moved (the findings name no clause). No owner audit file was edited.
- **Left**: Q095's E04 (Q2505) and E07's code (ADR 8240); Q094's 2476-C04 (`render-cpu`, lane 3's today), and its
  C07, D04, D06, D07 for a Sonnet round; viewer-ui's processor-only composer has K08's drop.

**Gates.** `final.sh` (`-p` over the edited crates `render-gpu`, `viewer-device` and `viewer-ui` and their reverse
dependencies `render-raster`, `quorra-draw`, `viewer-gtk` and `viewer-qt`), one run, its two stamps equal: fmt 0, clippy 0,
bins 0, Windows lint 0, nextest 0 (820 of 820, 15 skipped; audit-diff failed 0, expected 0), rustdoc 0, fuzz 0,
conformance 100 (this paragraph's placeholder); conformance alone, rerun on this record: 0.
