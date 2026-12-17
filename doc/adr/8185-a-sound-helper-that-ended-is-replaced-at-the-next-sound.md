# 8185 — A sound helper that ended is replaced at the next sound

Session 2997. Status: **accepted**, built in `crates/viewer-host/src/sound.rs` (`Thread::loaded`, called from
`first_run`). Context: ADR 3317 decision 5. Answers review 2389's S02. Test: `viewer-host`
`played_sounds::a_sound_after_the_helper_ended_starts_a_new_one`.

## Context

ADR 3317 decision 5 says a helper that cannot be started is said "and the window goes on; the next sound tries
again". The player opened a sink only where it held none, so a helper that had opened and then crashed, was killed
or ended on a wire error answered every later sound's `load` with the pipe's error until the window restarted.

## Decision

Each sound tells the sink it comes (`load`) before anything else. Where a sink that served an earlier sound answers
with an error, it is dropped and a new one is opened once, for this sound, and the sentence that says the sound
plays says the helper was replaced and why. A new one that fails is this sound's refusal, and the next sound tries
again.

## Consequences

The sink is now loaded before the sound's length is checked against ADR 8184's bound; a sound refused there stops
what sounded, which the refusal did already.
