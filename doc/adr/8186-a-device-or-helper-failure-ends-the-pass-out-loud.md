# 8186 — A device or helper failure during a pass ends the pass, out loud

Session 2997. Status: **accepted**, built in `crates/quorra-sound/src/lib.rs` (`Progress::Failed`), `src/wire.rs`
(`Reply::Broke`, tag 9), `src/helper.rs`, `src/client.rs` (`read_replies`), `src/bin/quorra-sound.rs` (the error
callback), and `crates/viewer-host/src/sound.rs` (`progressed`). Context: ADR 3342, ADR 3343, ADR 3555, Table 212's
`/Synchronous`. Answers review 2389's S03. Tests: `quorra-sound` `pipe::a_helper_that_dies_mid_pass_ends_the_pass`,
`pipe::a_device_that_fails_mid_pass_ends_the_pass_with_its_reason`; `viewer-host`
`played_sounds::a_device_that_fails_mid_pass_ends_the_sound_and_says_why`.

## Context

`cpal`'s error callback printed one note to the helper's standard error, and a helper whose pipe ended left the
waiting pass's report untold. The player held the sound as playing: a `/Synchronous` sound held the reader until
Escape, a repeat never reached its next pass, and a clip's pictures stood still on the sound's clock.

## Decision

A pass has a second terminal word, `Progress::Failed(why)`, called at most once and never after `Ended`. The
helper's error callback reports it, carried by a new reply, `Broke`; the client's reader reports it to the waiting
pass when the pipe ends or a reply cannot be read; and the player ends the sound there with `Heard::Stopped` naming
why, which releases a synchronous sound and a clip's pictures.

## Consequences

`Progress` is no longer `Copy`. The helper's terminal note stays, for a window started from a terminal.
