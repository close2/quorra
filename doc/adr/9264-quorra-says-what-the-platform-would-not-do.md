# 9264 — quorra says the centring it cannot do, paces its present, and survives its instance thread

Session 3133. Status: **accepted, built** (`viewer-ui`'s `bin/quorra/presentation.rs`: `positions`;
`app.rs`: `uncentred`; `surface/device_frame.rs`; `surface/bring_up.rs`: `joined`,
`INSTANCE_PANICKED`). Context: ADRs 0221, 2308, 8341; review 2394, U06, U10, U11.

## The decision

- **U06.** A Wayland compositor gives no client its position and winit ignores `set_outer_position`
  there without a word. `positions` reads the window's raw handle; on Wayland a §12.2 `/CenterWindow`
  prints `viewer_host::native_window::NOT_CENTRED` and the title carries `NOT_CENTRED_TITLE` while
  that document is in front — the toolkit windows' sentence and title, per document as `presenting`
  is. No test drives a compositor; the drive is `tools/zoom-probe-wayland.py`'s nested KWin, not run.
- **U10.** winit's contract for a window that presents is `pre_present_notify` just before the
  present, so that on Wayland the frame callback goes with the commit. It is called before the device
  path's present. No measurement was taken and no test observes it: the call does nothing off
  Wayland, and the review's measurement of the acquire's wall is left for the perf lane.
- **U11.** The instance thread's panic falls to the processor with a sentence, as every later
  failure of bring-up does and as `quorra-confined` already did; `joined` is the handle's arithmetic,
  tested with a panicking thread.
