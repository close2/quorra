# 9053 — A number that is not finite and text that is not UTF-8 are refused at the session ABI

Session 3106. Status: **accepted, built** (`viewer-core`'s `viewer/layout.rs`: `scroll`, `set_zoom`;
`viewer.rs`: `Viewer::new`, `Command::Resize`; `viewer-ffi`'s `abi/shared.rs`: `finite`, `utf8`, and
the entry points that call them; `quorra.h`'s status paragraph). Context: review 2501-I10 and I11;
review 2470-V09.

## The question

The `quorra_window_*` entry points refuse a float that is not finite; the session's did not, and
`quorra_scroll`'s NaN reached the scroll. Nine text parameters were read with `to_string_lossy`,
although the ABI's rule is that bad UTF-8 is `QUORRA_NOT_UTF8`. Two error paths left a handle
unconsumed that the header called consumed.

## The decision

- **Both layers.** The core ignores a non-finite scroll, a `Zoom::Scale` that is not a finite
  positive number and a non-finite held point, and takes a non-finite scale as 1.0, so every host is
  covered. The C boundary refuses the same numbers with `QUORRA_NUMBER_OUT_OF_RANGE`, as the window
  ABI does, at scroll, zoom (its scale only for `QUORRA_ZOOM_SCALE`), resize, pointer, the hit tests,
  the form coordinates, markup and free text colours and corners, and attach.
- **Text is refused, never repaired**: trust-anchor names and source, trusted-list names and source,
  reference-file names and source, audience names and language tag, and the revocation `url`.
- **A handle is consumed only on `QUORRA_OK`**, which is what the code already did; the header now
  says so once for every entry point, with the rule that handles are checked for null alone.

## What it costs

A caller that passed NaN and got `QUORRA_OK` now gets a refusal. No caller meant one.
