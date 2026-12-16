# 8121 — The sound helper is tested on devices the test names

Session 2989. Status: **accepted**. Finding 2482-I03. Context: ADR 3317 (the helper program),
`crates/quorra-sound/tests/pipe.rs`.

## What was wrong

The one test that ran the real helper program opened whatever default output the machine had and
passed on either outcome: a format, or a non-empty sentence saying no device opened. A helper whose
open always failed kept it green, and on a desktop it opened the real card.

## Decision

On Linux, the test starts the helper through a stand-in script that sets `ALSA_CONFIG_PATH` to a
configuration the test writes. Two configurations, two judgements:

- `pcm.!default { type null }` — alsa-lib's own null PCM, which opens and discards on every machine
  with the library the helper links. The helper must open it, state a format, and play a pass to
  its end.
- `pcm.!default { type hw card 31 device 31 }` — a card no machine has. The helper must refuse with
  its sentence about the audio output device.

alsa-lib reads the configuration again when a stream opens, so the directory lives as long as the
helper. Other systems' helpers (CoreAudio, WASAPI) have no stand-in a test can name and are not run
by any CI job, so the tests are `cfg`-gated to Linux rather than passing on either outcome there.
