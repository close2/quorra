# 9404 — An AAC unit refused before the first decoded one is a unit of silence in front of it

Status: accepted. Answers review 2389's S07; completes ADR 3383's edit-list reading.

## Context

`aac::Session::decode` plays a refused access unit as a unit of silence, so that one damaged block
does not end a sound — but only after the first decoded unit, because before it there is no format to
be silent in. A refused first unit was counted and dropped, so the edit list's priming skip, which
counts decoded samples, cut real sound and the clip, with the pictures on its clock, started a unit
early.

## Decision

Units refused before the first decoded one are counted as `unplaced`, and their silence is put in
front of that unit when it decodes — in its rate, its channels and its length, whichever run it is
in. The configuration's own format is not used: implicit SBR and parametric stereo decide the output
in the stream, not in the `AudioSpecificConfig`.

## Consequences

A run of only refused units still answers no samples and its count, as before; the silence arrives
with the next run's first decoded unit.
