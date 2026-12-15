# 7645 — The compute lane's overflow word stays read inside submit: the overlap it costs, measured

Session 2930. Status: **accepted** (a measured decline). Answers review 2327's H06. Context: ADR 1595
(`Device::submit` and `Device::collect`), ADR 3701 (the window draws a page's passes as `rasterize` does),
ADR 3702 (a four-component page group costs two device frames), raster's ADR 0095 (the persistent capacity
and the re-run on overflow). Code: `raster/crates/raster-gpu/src/device/render.rs` (`submit_encoded`'s
comment); nothing else changes.

## The finding

H06: a compute-lane frame reads its eight-byte overflow word (`ComputeRun::scanned`: `map_async`, then a
wait) inside `submit_encoded`, so `Device::submit` returns a frame the device has already drawn and the
host walks nothing beside it. Proposed: read the word at the collect and re-run there only on an overflow.

## What reading the code adds

- **The overflow read is not the only wait in submit.** `Device::submit` also completes at once every frame
  whose compute chain stamped the device's one set of compute queries (`pending.rs`, ADR 1595 section 1), and
  every compute frame is stamped wherever the adapter has timestamps (`staging.rs`, the RX 580 has them). Moving
  the overflow read alone changes nothing on this machine; the stamps' read has to move with it.
- **A re-run at the collect is not safe as stated.** In `own_space.rs` the black frame is walked and
  *submitted* before the chromatic frame is collected, and `settle_atlas` may reset the atlas allocator right
  after the chromatic submit. A chromatic re-run after the black frame's encode and upload would draw tiles
  from rows the black frame wrote. `Device::release` takes away a resource's device form the same way. A
  correct version has to settle a held frame (wait, read the word and the stamps, grow and re-run) before the
  device's state next moves: at the next frame's entry, at `release`, at the collect. That means the device
  keeps the frame's encode, damage plan, viewport, kept instance streams and target texture.

## Measured (`frame_budget` with a probe, not kept; 1600 × 1000, five rounds, load average 28–35)

- **A page with one compute frame** (ISO 32000-2 page 101, `step`): the in-submit wait read 0.86 to 2.66 ms
  and phase 4's wait after it 0.004 ms. `Device::render` is phase 1–3 and phase 4 back to back, so moving the
  read moves the same wall from one side to the other: **gain zero by construction**.
- **`personwithdog.pdf`'s step**, the finding's own page: its two frames go through `finish::draw_once` and
  `Device::render`, one after the other (ADR 3701), and never through `submit`/`collect`. The probe in
  `own_space.rs`'s pair printed nothing across three runs. **The overlap today is zero, and H06's change
  alone leaves it zero.** What an overlap could ever win there: the device's work after the page frame's
  submit, an overflow wait of 0.72 to 1.65 ms plus the copy-out's device share (inside a 1.7–9.1 ms
  `copy_collect` that is mostly host conversion). That is set against a black walk of 15.9 to 22.0 ms and a step
  of 133 to 155 ms: **at most about 1–2 % of the step**, and only after `finish` itself is restructured into
  submit, walk, collect.
- No `turn_path` or `launch_path` row draws through `Device::submit`. Its one route is `own_space.rs`'s pair:
  a four-component transparency group *inside* a page, and a luminosity mask's pair, both on a moved view.

## Decision

**Not built.** The bound is a millisecond or two on a route no gate row reaches, and principle 2 takes an
optimisation only with a measured benefit. The construction it needs has a cost that is written down above:
re-run state held by the device, a settle point in every entry that moves device state, and an atlas hazard
that a missed settle turns into a wrong picture (raster's principle 6). The comment in `submit_encoded` now
carries these figures and points here.

## What reopens it

A gate row that draws through `Device::submit` (or a `finish` restructured into submit, walk and collect),
with a measured device tail beside a walk worth overlapping. The cheaper construction A1071 leaves open, both
planes in one device frame (ADR 3702), takes away the second frame on `personwithdog.pdf` altogether, and
with it the question this ADR answers for that page.
