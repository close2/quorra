# 9326 — the confined window reads the shared keys and wheel, marks what is unsaved, and paces its present

Session 3141. Status: **accepted, built** (`viewer-ui`'s `winit_input.rs`; `bin/quorra-confined/input.rs`:
`meaning`, `window_act`, `wheel_commands`; `window.rs`: `title`, `closing_said`, `Edits`; `events.rs`'s
`Dirty` arm; `device.rs`: `present`). Context: ADRs 0241, 0526, 1118, 2274, 2805, 9262, 9264; review
2394, U08, U09, U10.

## The decision

- **U08, keys.** `quorra`'s translation of a `winit` key into `viewer_host::Key`, and of its modifiers,
  moves into the library as `viewer_ui::winit_input` (`stated`, `held`, `COMMAND`) with its four tests,
  and both `winit` windows read it. `quorra-confined` then asks `viewer_host::meaning` — not `decide`,
  whose push-button question is asked of a `viewer_core::Viewer`, and this window's is in the worker —
  in `Mode::Reading` and `Waiting::Nothing`: it runs no presentation and warns of no draw a key could
  answer. **Two keys stay its own, ahead of the table**: `q`, which the table binds to nothing, and
  Escape unshifted, which is the kill the document cannot decline (ADR 0241) rather than the table's
  clearing of a selection this window does not show. Its `window_act` has no catch-all arm; the acts it
  has no chrome for share one arm and one sentence.
- **U08, wheel.** `viewer_ui::winit_input::wheel_travel` is `WheelTravel` from a `winit` delta (the same
  function `quorra`'s `sidebar::wheel_travel` is on ADR 9262's branch; whichever lands second makes
  `quorra` read the library's). The scroll is `WheelTravel::distance` times the scale. **Control zooms
  by `viewer_host::ZoomWheel`'s carry, not `ZoomTravel`'s proportion**: a proportion is of the
  magnification shown, which `viewer_host::magnification` reads from a viewer; asking the worker for it
  on every event of a touchpad gesture puts a round trip in front of each. A whole notch is one step at
  once either way.
- **U08, swapchain.** The copied `swapchain` and its four tests go; `viewer_device::lane::swapchain`
  decides, and its own tests hold it.
- **U09.** `Event::Dirty` puts `quorra`'s `• ` on the title and says once that the document has unsaved
  changes; a close by the button or by `q` while it holds says the changes were not written.
  Asking before the close, as the toolkit windows can, needs a card this window does not have.
- **U10.** `pre_present_notify` just before the device present, only where a frame is on hand, as ADR
  9264 does for `quorra`. **Nothing was measured**: the call does nothing off Wayland, this machine's
  sessions are X11 and `xvfb`, and no compositor was driven (`tools/zoom-probe-wayland.py`'s nested KWin
  was not run). No test observes it.

## Cost

Shift with an arrow now retraces the history in this window, as elsewhere, where it turned a page; an
arrow down scrolls `SCROLL_STEP` logical pixels rather than 48 device ones. Keys the table binds to a
dialogue or a panel are answered with a sentence instead of nothing. Nothing about the standard: a key
and a wheel are not clauses.
