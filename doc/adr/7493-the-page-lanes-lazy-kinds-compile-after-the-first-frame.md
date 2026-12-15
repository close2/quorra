# 7493 — The page lane's lazy kinds compile after the first frame, and no compile holds the store

Session 2911. Status: **accepted and built** in `raster-gpu` (`pipeline/warm.rs`: `AfterFirstFrame`,
`PAGE_KINDS`, `warm_page_kinds`; `pipeline.rs`: `PipelineStore::get`'s `compiling` slots;
`startup.rs`: `Options::warm_page_kinds`) and `render-raster` (`window_options`). Tests:
`raster-gpu`'s `pipeline::tests::the_page_kinds_are_compiled_after_a_frame_only_where_asked`,
`a_compile_in_flight_keeps_waiting_only_those_who_ask_for_it`,
`a_device_going_while_the_page_kinds_compile_stops_them_between_two`. Context: ADR 7462 option 1,
which the owner accepted (`doc/questions/A2408`); ADRs 7461, 0013, 0018, 1929, 2354; `CLAUDE.md`
principle 2. Measured in ADR 7494.

## What compiles when

A device whose host sets `Options::warm_page_kinds` (`render_raster::window_options` does; every
other constructor leaves it off) compiles, on the warm-up thread it already has, after the warm set
has been recorded and **after the device's first frame has been handed back** (the cue
`LaneCue::FrameCompleted` that ADR 2354 made for the compute lane):

| order | kind | format | why it is in the burst |
|---|---|---|---|
| 1 | `ImageOver` | `Rgba8Unorm` | the first image page is the turn the corpus's documents lag on (ADR 7461) |
| 2 | `LineOver` | `Rgba8Unorm` | a rule or a table border: 1.1 s on WARP |
| 3 | `ShadedOver` | `Rgba8Unorm` | a shading or mesh quad: 1.2 s on WARP |
| 4 | `Reduce` | `R8Unorm` | a soft mask's reduction; cheap, and the mask is drawn on the same turn |

then the compute lane where `warm_compute_lane` asks for it. `Rgba8Unorm` is `WARM_FORMAT`: a
window draws its page into a host texture of that format (`render-raster`'s `present.rs`), so these
are the keys a turn asks for. The knockout and blend variants stay on first use: a page needs them
rarely, and each would add its own compile to every session's burst.

## Why `get` had to change first

`PipelineStore::get` compiled under the store's one lock. With a compile on another thread, a frame
asking for `RectOver` — built, a hash lookup — queued behind a 1.2 s `ShadedOver` it did not need:
the burst would have moved the lag from the page with a shading to whichever page was turned while
it ran, which is ADR 7462's "a burst that adds to a turn what it saves". So the store now takes a
slot per pipeline in flight (`compiling`), holds its lock only to look up, take a slot and record,
and compiles with neither held. A second asker of the same pipeline waits on that slot, and names
the wait as its frame's `pipeline compile (first use)`; an asker of anything else waits for nothing.
The layouts and modules are shared (`Arc`) so that a compile can hold them without the lock.

## The device going

`Device`'s drop joins the warm-up thread (ADR 0018). The cue now also records the device going
after a frame, and the burst checks it between two compiles, so a window closed during the burst
waits for the compile in flight and no more (on WARP, up to 1.2 s; on RADV, milliseconds).

## Principle 2

Nothing on the launch path changes: the burst begins after page one's frame is handed back, the
warm set and `Device::startup` answer as before, and the launch walk is the judge (the record says
what it read). A host that draws one page and goes — a gate's or a corpus run's device — keeps
`options()` and compiles nothing extra.
