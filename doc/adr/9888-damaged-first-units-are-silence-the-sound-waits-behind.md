# 9888 — Damaged first units are silence the sound waits behind

Status: accepted, 2026-12-23; the built part is `crates/pdf-media-worker/src/aac.rs`, `wire.rs` (`Pcm::before`) and `client.rs`.
Context: audit finding 3185-K11; ADR 3526 (the worker's sessions).

## The question

An AAC access unit that cannot be decoded is played as silence of its length, so that the sound stays with
the clock. Before the first unit that decodes, nothing has said the rate or the channels, so the silence of
those units is owed until then. It was written out in one reply, in front of that unit, and held to the
reply's bound of 2 097 152 samples: at six channels, a clip whose first eight seconds are damaged was
refused whole, though the rest of it plays.

## Decision

The worker hands the silence on as a count of frames, `Pcm::before`, with the sound of the first unit that
decodes, and the host lays it down. The host holds the count to what the units it has sent could have been,
and lays down no more of it than the clip's own length keeps. The priming skip counts it as decoded sound,
which it stands for.

## Not chosen

A larger reply: the silence has no bound but the clip's length, and the ring has. Spreading it over
replies: each reply answers one run of units, and those units' own replies have been given. Dropping it: the
sound would then run ahead by as much.

## Consequences

`Pcm` gains a field on the wire, whose two ends are built together, and the two fuzz targets of the format
follow. A clip none of whose units decode is refused as before.
