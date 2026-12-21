# 3141 — the confined window reads the shared keys and says what is unsaved

A lane-3 round, stacked on `round-3139`: review 2394's U08, U09 and U10's `quorra-confined` half, which
round 3133 left for this branch. ADR 9326. No question; ledger untouched.

- **Re-checked first, all three held on this branch.** U08: `quorra-confined/input.rs` matched its own
  keys and `WHEEL_NOTCH`, and `device.rs` carried its own `swapchain`. U09: `events.rs` dropped
  `Event::Dirty` in the do-nothing arm. U10: no `pre_present_notify` in `quorra-confined`.
- **U08.** `quorra`'s `press`, `character`, `modifiers_held` and `COMMAND` move into the library as
  `viewer_ui::winit_input` (`stated`, `held`, `COMMAND`) with their four tests, plus `wheel_travel`;
  `quorra/window.rs` calls them. `quorra-confined` asks `viewer_host::meaning` (not `decide`: its viewer
  is in the worker); `q` and unshifted Escape (the abort, ADR 0241) stay its own, ahead of the table;
  `window_act` has no catch-all arm. The wheel is `WheelTravel`; Control zooms by `ZoomWheel`'s carry,
  argued against `ZoomTravel`'s proportion, which needs the worker's magnification. The copied
  `swapchain` and its tests go for `viewer_device::lane::swapchain`.
- **U09.** `Dirty` puts `• ` first in the title (`Host::title`, split out of `retitle`) and is said
  once; a close while it holds is said (`closing_said`, through one `Host::leave`).
- **U10.** `pre_present_notify` before `presenter.present`, only with a frame on hand. **Nothing measured**:
  no Wayland session on this machine, no compositor driven, and no test observes the call.
- **Tests** (`viewer-ui`, new): `shift_and_an_arrow_retrace_as_the_shared_table_says`,
  `control_and_the_wheel_zoom_and_a_notch_scrolls_the_shared_distance`,
  `an_unsaved_edit_marks_the_title_and_is_said_at_the_close`. They could not pass before: the old
  table turned a page on Shift + Left, the wheel ignored Control, and `Dirty` changed nothing.
- **Teaching**: re-read whole the form walk's stage 2 (the confined window asks `meaning`, not
  `decide`; `winit_input.rs` named) and the text walk's stages 3 (held) and 5 (`C` in
  `quorra-confined` is now answered in words, not absent); all three stamped.
- **Todo 48**: its first unstruck entry is 5, the substrate question, which its own text makes a
  round of its own; not started, and it is next. Entry 3b's owed `/SD` order is already in
  `Destination::read_within`.
- **Not brought to `main`**: the stack holds nine commits `main` does not, so `--ff-only` cannot apply
  and a merge would be a commit; the gates ran on `round-3139`'s base.
- **Left**: `quorra`'s `sidebar::wheel_travel` on round 3133's branch is `winit_input::wheel_travel`;
  whichever lands second points `quorra` at the library's.

**Gates.** `final.sh` over `-p viewer-ui` (no crate depends on it), on the final source with the
stamps equal at both ends: fmt=0, clippy=0, bins=0, windows=0, nextest=0 (213 run, 213 passed; failures
against `expected-failures-current.json`: 0 and 0), doc=0, conf=0, fuzz=0. A first run failed nextest
(`the_workers_words_reach_the_terminal_escaped`: the unsaved note went past `say!`) and doc (`press`
linked from `quorra/window.rs`); both fixed and the three stages re-stamped before this run.
`cargo nextest run -p conformance --test records` run alone after this paragraph.
