# 8154 — A sound whose frames pass a run is refused in its own entries

Session 2993. Status: **accepted**. Finding 2484-P03 (left by ADR 8141). Context: ISO 32000-2 §13.3, Table 305,
`crates/pdf-media-worker/src/sound.rs`, `client.rs`.

## What was wrong

The host cuts a sound into runs of at most `MAX_RUN_BYTES` (262,144) on whole frames. Whole frames end on a byte only
every `frame_bits / gcd(frame_bits, 8)` bytes, and for a frame that is not a multiple of eight bits that can be more than a
run: 65,535 channels of 31 bits is 2,031,585 bytes. The run became that one unit, and the worker refused it as "a request
past the 262153 bytes this worker reads" — the wire's size, not the sound's entries.

## Decision: a refusal, not a repair

Table 305 bounds neither `/C` nor `/C × /B`. A repair would carry a frame across requests, a bit offset on the wire and
state between runs, for sounds of thousands of channels of an odd width that no player can present. Instead
`SoundFormat::refusal`, which both the host and the worker ask before any run is cut, refuses such a format as
`SoundError::FrameUnit { channels, bits, unit, limit }`: "65535 channels of 31 bits end a frame on a byte boundary only
every 2031585 bytes, past the 262144 bytes one request carries". Every format it admits has a unit inside a run, so the
run splitting needs no fallback.

## Test

`sound.rs`'s `every_format_the_refusal_admits_has_a_unit_inside_a_run`.
