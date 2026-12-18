# 8287 — A closing window takes the processor's draw back before it waits

Session 3010. Status: **accepted**. Finding 2479-K08. Context: ADR 1821 (the processor's half can be taken back), ADR
1831 (processor frames of seconds), `crates/viewer-device/src/renderer.rs` (`Link`'s drop), `renderer/thread.rs`.

## What was wrong

Closing a window dropped the `Link`: the job sender went and the render thread was joined. Nothing raised the interrupt of
the frame in flight or of the idle whole-page draw, and the loop took every queued job before it saw the channel close, so
a close during one of ADR 1831's processor frames waited for all of it.

## Decision

`Link` holds the interrupt slot of the frame being drawn (filled by the thread before `draw`, emptied after), the idle
slot it already shared with the window, and a `closing` flag. Its drop sets `closing`, raises what each slot holds, then
drops the sender and joins. The thread leaves each flag through `thread::leave`, under the slot's lock, raising it at once
where `closing` is already set — so a close cannot fall between the flag's arrival and the raise — and the loop begins no
job once `closing` is set. The device's half of a frame is one call raster cannot take back; a close waits for that call.
quorra's processor-only composer (`viewer-ui` `composer.rs`) has the same drop and is left to a round that owns it.

## Tests

`thread::tests::a_close_during_a_processor_frame_returns_without_waiting_for_it`: twenty thousand whole-window fills at
2000×1500 on the processor (6.0 × 10^10 composited pixels, under the one-draw bound of 2^36); the drop returns within 2 s.
Measured 104 ms; with the raise switched off the same test was still waiting at 120 s.
