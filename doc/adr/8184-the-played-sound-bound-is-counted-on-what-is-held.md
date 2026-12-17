# 8184 — The played-sound bound is counted on what is held, and holds a song

Session 2997. Status: **accepted**, built in `crates/viewer-host/src/sound/convert.rs` (`MAX_PLAYED_SAMPLES`),
`src/sound.rs` (`first_run`, `fed`, `handed`) and `crates/quorra-sound/src/wire.rs` (`MAX_SAMPLES`). Context: ADR
3457, ADR 3317, ISO 32000-2 §13.3, §13.2.3.3, Table 291. Answers review 2389's S01. Tests: `viewer-host`
`played_sounds::a_four_minute_sound_on_a_stereo_48k_device_is_played`, `a_short_section_of_a_long_clip_is_played`.

## Context

The bound was 2²⁴ samples after conversion to the device, counted over the whole sound before Table 291's section
cut it, and its comment's arithmetic was wrong: 2²⁴ ÷ (48,000 × 2) is 174.8 s, not six minutes. A three-minute
clip, or ten seconds of a long one, was refused before any of it sounded, though §13.3 asks a player to convert
"as necessary to render sound on the target platform" and §13.2.3.3 makes such a clip a viable rendition.

## Decision

What the bound protects is the sound helper's one held copy (ADR 3457), so it is counted on that: before the first
run on the section's length where the sound's length is known, and in `handed` on what has been held, for a sound
whose length is not. Nothing is converted past the section's end. The bound is 2²⁶ samples, 256 MiB of `f32`:
699 s on a 48 kHz stereo device, 349 s at 96 kHz stereo, 174 s on eight channels. The helper's `wire::MAX_SAMPLES`
moves with it (the compile-time assertion in `sound/helper.rs` holds them together), and the media worker's source
bound is the same constant, passed from `sound.rs`.

## Consequences

The cost is memory: a window playing a long sound has up to 256 MiB in its helper, four times what it held, and a
turned sound holds up to 128 MiB in the window too (`MAX_REVERSED_SAMPLES`, half the bound). A sound past it is still said and
not played. Holding the sound as `i16`, or streaming passes without holding, would cut the cost and is not done.
